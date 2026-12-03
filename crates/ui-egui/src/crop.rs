//! The crop frame's geometry on the picture: what a drag on it makes of it, in the picture's pixels. Where a press
//! lands and how an edge or corner resizes come from the framework's crop frame (`CropBox`); this keeps the frame
//! upright, inside the picture and on whole pixels.

use craft::behavior::geometry::{AspectHold, BoxPart, Constraint, CropBox};
use craft::behavior::kurbo::{Point, Rect, Vec2};
use repixel_core::{CropRatio, Dimensions, Region};

/// The proportions the crop frame keeps: none, the picture's own, one of the offered ratios, or one of one's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum CropShape {
    #[default]
    Free,
    Original,
    Ratio(CropRatio),
    Custom(CropRatio),
}

impl CropShape {
    /// The ratio it holds on a picture of `picture`, in whole numbers (`None` when free, or when the picture's own
    /// proportions are too fine for one).
    pub(crate) fn ratio(self, picture: Dimensions) -> Option<CropRatio> {
        match self {
            CropShape::Free => None,
            CropShape::Original => CropRatio::of(picture),
            CropShape::Ratio(r) | CropShape::Custom(r) => Some(r),
        }
    }

    /// What a drag holds on a picture of `picture`: the shape's ratio, or with none the frame's own while `shift` is
    /// held.
    pub(crate) fn hold(self, picture: Dimensions, shift: bool) -> AspectHold {
        let own = f64::from(picture.width()) / f64::from(picture.height());
        match self {
            CropShape::Free if shift => AspectHold::Diagonal,
            CropShape::Free => AspectHold::Free,
            CropShape::Original => AspectHold::Ratio(own),
            CropShape::Ratio(r) | CropShape::Custom(r) => AspectHold::Ratio(r.value()),
        }
    }
}

/// A drag on the frame: the part pressed, where, and the frame it started from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Drag {
    pub part: BoxPart,
    pub press: Point,
    pub start: Rect,
}

/// The whole picture as a document rect.
pub(crate) fn whole(picture: Dimensions) -> Rect {
    Rect::new(0.0, 0.0, f64::from(picture.width()), f64::from(picture.height()))
}

/// The frame `crop` draws: the crop, or the whole picture when there is none.
pub(crate) fn frame_of(crop: Option<Region>, picture: Dimensions) -> Rect {
    crop.map_or_else(
        || whole(picture),
        |r| {
            let (x, y) = (f64::from(r.x()), f64::from(r.y()));
            Rect::new(x, y, x + f64::from(r.size().width()), y + f64::from(r.size().height()))
        },
    )
}

/// The part of `frame` a press at `point` lands on, `reach` document units around its edges counting.
pub(crate) fn part_at(frame: Rect, point: Point, reach: f64) -> BoxPart {
    CropBox::upright(frame).part_at(point, reach)
}

/// The frame while `drag` has reached `now`: an edge or corner resizes it (about its centre with `centred`), the
/// inside moves it, and a press outside draws a new one from there, keeping the proportions `hold` asks for. Always
/// inside the picture: a frame with held proportions that would reach past it stays at `last`, the frame so far.
pub(crate) fn dragged(drag: &Drag, now: Point, picture: Dimensions, centred: bool, hold: AspectHold, last: Rect) -> Rect {
    let bounds = whole(picture);
    let by = now - drag.press;
    let next = match drag.part {
        BoxPart::Corner(_) | BoxPart::Edge(_) => CropBox::upright(drag.start).resized(drag.part, by, hold, centred).rect.abs(),
        BoxPart::Inside => return moved_inside(drag.start, by, bounds),
        BoxPart::Outside => {
            let constraint = match hold {
                AspectHold::Ratio(k) => Constraint::Ratio(k, 1.0),
                _ => Constraint::Free,
            };
            let (a, b) = constraint.corners(clamp(drag.press, bounds), clamp(now, bounds), hold == AspectHold::Diagonal, centred);
            Rect::from_points(a, b)
        }
        _ => return drag.start,
    };
    if hold == AspectHold::Free {
        return next.intersect(bounds);
    }
    CropBox::upright(next).within(bounds, true, true).map_or(last, |b| b.rect)
}

/// `frame` moved by `by`, kept inside `bounds` without changing its size.
pub(crate) fn moved_inside(frame: Rect, by: Vec2, bounds: Rect) -> Rect {
    let dx = by.x.clamp(bounds.x0 - frame.x0, (bounds.x1 - frame.x1).max(bounds.x0 - frame.x0));
    let dy = by.y.clamp(bounds.y0 - frame.y0, (bounds.y1 - frame.y1).max(bounds.y0 - frame.y0));
    frame + Vec2::new(dx, dy)
}

fn clamp(p: Point, bounds: Rect) -> Point {
    Point::new(p.x.clamp(bounds.x0, bounds.x1), p.y.clamp(bounds.y0, bounds.y1))
}

/// `frame` on whole pixels, at least one pixel each way and inside the picture; `None` when it is the whole picture.
pub(crate) fn region_of(frame: Rect, picture: Dimensions) -> Option<Region> {
    let (w, h) = (f64::from(picture.width()), f64::from(picture.height()));
    let x0 = frame.x0.round().clamp(0.0, w - 1.0);
    let y0 = frame.y0.round().clamp(0.0, h - 1.0);
    let x1 = frame.x1.round().clamp(x0 + 1.0, w);
    let y1 = frame.y1.round().clamp(y0 + 1.0, h);
    // Every value is a whole number inside the picture's edges (at most 65 535), so the casts are exact.
    let region = Region::new(x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32).ok()?;
    (!region.is_whole(picture)).then_some(region)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture() -> Dimensions {
        Dimensions::new(400, 300).unwrap()
    }

    #[test]
    fn a_frame_dragged_past_the_picture_stays_inside_it() {
        let start = Rect::new(100.0, 100.0, 200.0, 200.0);
        // The bottom-right corner dragged far past the bottom-right of the picture.
        let drag = Drag { part: BoxPart::Corner(2), press: Point::new(200.0, 200.0), start };
        let grown = dragged(&drag, Point::new(900.0, 900.0), picture(), false, AspectHold::Free, start);
        assert!(whole(picture()).contains_rect(grown) && grown.width() > start.width());
        // Moved as a whole past the top-left: its size is kept.
        let drag = Drag { part: BoxPart::Inside, press: Point::new(150.0, 150.0), start };
        let moved = dragged(&drag, Point::new(-500.0, -500.0), picture(), false, AspectHold::Free, start);
        assert!(whole(picture()).contains_rect(moved) && moved.size() == start.size() && moved.x0 < start.x0);
    }

    #[test]
    fn a_press_outside_the_frame_draws_a_new_one() {
        let drag = Drag { part: BoxPart::Outside, press: Point::new(300.0, 50.0), start: Rect::new(0.0, 0.0, 10.0, 10.0) };
        let drawn = dragged(&drag, Point::new(250.0, 120.0), picture(), false, AspectHold::Free, drag.start);
        assert!(drawn.contains(Point::new(275.0, 85.0)) && !drawn.contains(Point::new(5.0, 5.0)));
    }

    #[test]
    fn a_held_ratio_survives_a_drag_and_never_leaves_the_picture() {
        let start = Rect::new(100.0, 100.0, 260.0, 190.0);
        let hold = CropShape::Ratio(CropRatio::new(16, 9).unwrap()).hold(picture(), false);
        let ratio = |r: Rect| r.width() / r.height();
        // A corner dragged a little: bigger, still 16:9.
        let drag = Drag { part: BoxPart::Corner(2), press: Point::new(260.0, 190.0), start };
        let grown = dragged(&drag, Point::new(300.0, 195.0), picture(), false, hold, start);
        assert!(grown.width() > start.width() && (ratio(grown) - 16.0 / 9.0).abs() < 1e-6);
        // Dragged far past the picture: it stays at the last frame that fitted.
        let past = dragged(&drag, Point::new(2000.0, 2000.0), picture(), false, hold, grown);
        assert!(whole(picture()).contains_rect(past) && (ratio(past) - 16.0 / 9.0).abs() < 1e-6);
        // An edge alone keeps the ratio too, and so does a new frame drawn outside.
        let drag = Drag { part: BoxPart::Edge(1), press: Point::new(260.0, 145.0), start };
        assert!((ratio(dragged(&drag, Point::new(230.0, 145.0), picture(), false, hold, start)) - 16.0 / 9.0).abs() < 1e-6);
        let drag = Drag { part: BoxPart::Outside, press: Point::new(10.0, 10.0), start };
        assert!((ratio(dragged(&drag, Point::new(90.0, 200.0), picture(), false, hold, start)) - 16.0 / 9.0).abs() < 1e-6);
    }

    #[test]
    fn a_frame_becomes_whole_pixels_and_the_whole_picture_is_no_crop() {
        let region = region_of(Rect::new(10.4, 20.6, 110.4, 20.7), picture()).unwrap();
        assert!(region.size().height() >= 1 && region.check_within(picture()).is_ok());
        assert_eq!(region_of(whole(picture()), picture()), None);
        assert_eq!(frame_of(Some(region), picture()), frame_of(region_of(frame_of(Some(region), picture()), picture()), picture()));
    }
}
