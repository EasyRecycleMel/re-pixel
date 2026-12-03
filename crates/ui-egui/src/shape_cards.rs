//! The crop panel's shape cards: each crop shape shown as the picture itself cut to that shape, with a plain name and
//! its ratio under it, so a shape is chosen by how it looks rather than by its numbers. Colours, radii and type come
//! from the theme's visuals.

use craft::egui::{
    Align2, Color32, CornerRadius, Id, Pos2, Rect, Role, Sense, Shape, Stroke, StrokeKind, TextStyle, TextureId, Ui, Vec2, WidgetInfo, pos2, vec2,
};

/// What a card's picture shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Look {
    /// Any shape: an outline with corner marks, dashed.
    Free,
    /// The picture cut to this width over height.
    Ratio(f64),
    /// A shape of one's own: the picture cut to it once it is set, else a dashed square.
    Custom(Option<f64>),
}

/// One card.
pub(crate) struct Card {
    pub name: String,
    /// The line under the name: the ratio, or a word.
    pub detail: String,
    /// What the shape is for, in the card's tooltip.
    pub tip: String,
    pub look: Look,
    pub selected: bool,
}

/// Cards in a row.
const COLUMNS: usize = 3;
/// The room between cards.
const GAP: f32 = 8.0;
/// The padding inside a card.
const PAD: f32 = 8.0;
/// The height of a card's picture box.
const PICTURE: f32 = 54.0;
/// The share of the picture box a shape may fill.
const FILL: f32 = 0.9;

/// The cards in rows of three, filling the width; `thumb` is the picture's thumbnail and its size, which each card
/// cuts to its shape. Each card is a radio choice in the accessibility tree, reached by Tab and picked by a click,
/// Space or Enter; `id` names the cards' ids. Returns the card picked this pass.
pub(crate) fn show(ui: &mut Ui, id: &'static str, cards: &[Card], thumb: Option<(TextureId, Vec2)>) -> Option<usize> {
    let style = ui.style().clone();
    let name_font = TextStyle::Body.resolve(&style);
    let detail_font = TextStyle::Small.resolve(&style);
    let (name_line, detail_line) = ui.fonts_mut(|f| (f.row_height(&name_font), f.row_height(&detail_font)));
    let card_height = PAD + PICTURE + 6.0 + name_line + 1.0 + detail_line + PAD;
    let width = ui.available_width();
    let card_width = ((width - GAP * (COLUMNS as f32 - 1.0)) / COLUMNS as f32).max(40.0);
    let rows = cards.len().div_ceil(COLUMNS);
    let height = rows as f32 * card_height + rows.saturating_sub(1) as f32 * GAP;
    let (room, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let visuals = ui.visuals().clone();
    let radius = visuals.widgets.inactive.corner_radius;
    let accent = visuals.selection.stroke.color;
    let mut picked = None;
    for (at, card) in cards.iter().enumerate() {
        let (row, col) = (at / COLUMNS, at % COLUMNS);
        let min = room.min + vec2(col as f32 * (card_width + GAP), row as f32 * (card_height + GAP));
        let rect = Rect::from_min_size(min, vec2(card_width, card_height));
        let response = ui.interact(rect, Id::unique((id, at)), Sense::click());
        let label = format!("{}, {}", card.name, card.detail);
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, card.selected, label.clone()));
        let response = response.on_hover_text(card.tip.clone());
        if response.clicked() {
            picked = Some(at);
        }
        let painter = ui.painter_at(rect.expand(3.0));
        let state = if response.hovered() || response.has_focus() { &visuals.widgets.hovered } else { &visuals.widgets.inactive };
        let fill = if card.selected { mix(state.bg_fill, accent, 0.18) } else { state.bg_fill };
        painter.rect_filled(rect, radius, fill);
        let edge = if card.selected { Stroke::new(2.0, accent) } else { visuals.widgets.noninteractive.bg_stroke };
        painter.rect_stroke(rect, radius, edge, StrokeKind::Inside);
        if response.has_focus() {
            painter.rect_stroke(rect.expand(2.0), CornerRadius::from(radius.nw.saturating_add(2)), Stroke::new(1.5, accent), StrokeKind::Outside);
        }
        let ink = visuals.strong_text_color();
        let picture = Rect::from_min_size(rect.min + vec2(PAD, PAD), vec2(card_width - 2.0 * PAD, PICTURE));
        paint_look(&painter, picture, card.look, thumb, if card.selected { accent } else { ink.gamma_multiply(0.55) });
        let name_at = pos2(rect.center().x, picture.max.y + 6.0);
        let name_ink = if card.selected { ink } else { visuals.text_color() };
        painter.text(name_at, Align2::CENTER_TOP, &card.name, name_font.clone(), name_ink);
        let detail_at = pos2(rect.center().x, name_at.y + name_line + 1.0);
        painter.text(detail_at, Align2::CENTER_TOP, &card.detail, detail_font.clone(), visuals.text_color());
    }
    picked
}

/// Draws `look` centred in `room`: the thumbnail cut to the shape and outlined in `edge`, or a dashed outline.
fn paint_look(painter: &craft::egui::Painter, room: Rect, look: Look, thumb: Option<(TextureId, Vec2)>, edge: Color32) {
    let shape_rect = |ratio: f64| {
        let ratio = ratio as f32;
        let (bw, bh) = (room.width() * FILL, room.height() * FILL);
        let size = if bw / bh > ratio { vec2(bh * ratio, bh) } else { vec2(bw, bw / ratio) };
        Rect::from_center_size(room.center(), size)
    };
    match look {
        Look::Ratio(ratio) | Look::Custom(Some(ratio)) => {
            let shape = shape_rect(ratio);
            match thumb {
                Some((texture, size)) if size.x > 0.0 && size.y > 0.0 => {
                    painter.image(texture, shape, centred_uv(size, ratio as f32), Color32::WHITE);
                }
                _ => {
                    painter.rect_filled(shape, 2.0, edge.gamma_multiply(0.25));
                }
            }
            painter.rect_stroke(shape, 2.0, Stroke::new(1.0, edge), StrokeKind::Inside);
        }
        Look::Custom(None) => dashed(painter, shape_rect(1.0), edge),
        Look::Free => {
            let shape = shape_rect(4.0 / 3.0);
            dashed(painter, shape, edge.gamma_multiply(0.7));
            // Corner marks, as the crop frame has.
            let arm = shape.width().min(shape.height()) * 0.28;
            let stroke = Stroke::new(2.0, edge);
            for (corner, sx, sy) in
                [(shape.left_top(), 1.0, 1.0), (shape.right_top(), -1.0, 1.0), (shape.right_bottom(), -1.0, -1.0), (shape.left_bottom(), 1.0, -1.0)]
            {
                painter.line_segment([corner, pos2(corner.x + sx * arm, corner.y)], stroke);
                painter.line_segment([corner, pos2(corner.x, corner.y + sy * arm)], stroke);
            }
        }
    }
}

/// A dashed outline of `rect`.
fn dashed(painter: &craft::egui::Painter, rect: Rect, ink: Color32) {
    let points: Vec<Pos2> = vec![rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()];
    painter.extend(Shape::dashed_line(&points, Stroke::new(1.0, ink), 4.0, 3.0));
}

/// The part of a `size` thumbnail, as texture coordinates, that a centred cut of width over height `ratio` takes.
fn centred_uv(size: Vec2, ratio: f32) -> Rect {
    let own = size.x / size.y;
    if own > ratio {
        let share = ratio / own;
        Rect::from_min_max(pos2((1.0 - share) / 2.0, 0.0), pos2((1.0 + share) / 2.0, 1.0))
    } else {
        let share = own / ratio;
        Rect::from_min_max(pos2(0.0, (1.0 - share) / 2.0), pos2(1.0, (1.0 + share) / 2.0))
    }
}

/// `a` moved `share` of the way to `b`.
fn mix(a: Color32, b: Color32, share: f32) -> Color32 {
    let ch = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * share).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_keeps_the_shape_asked_for_and_stays_on_the_picture() {
        for (size, ratio) in [(vec2(400.0, 300.0), 16.0 / 9.0), (vec2(400.0, 300.0), 9.0 / 16.0), (vec2(100.0, 400.0), 1.0)] {
            let uv = centred_uv(size, ratio);
            let cut = vec2(uv.width() * size.x, uv.height() * size.y);
            assert!((cut.x / cut.y - ratio).abs() < 1e-3, "{size:?} cut to {ratio}: {cut:?}");
            assert!(uv.min.x >= 0.0 && uv.min.y >= 0.0 && uv.max.x <= 1.0 && uv.max.y <= 1.0);
        }
    }
}
