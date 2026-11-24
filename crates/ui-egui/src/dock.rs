//! The window's dock: the canvas, the queue under it, and a column of panels at the end edge.
//!
//! The framework's `DockArea` lays the panels out, sizes and resizes them, draws their tabs and frames, and lets
//! people move or hide them, as in the other Craft apps. RePixel supplies the layout it opens with ([`workspace`]),
//! each panel's description ([`Specs`]) and its contents ([`Panels`]).

use crate::app::RePixelApp;
use crate::panels;
use craft::behavior::Axis;
use craft::behavior::dock::{Column, DockEdge, Group, Layout, Node, PanelState, Permissions, SplitSize, Workspace};
use craft::egui::Ui;
use craft::ui::contract::{BodyCx, SizeLimits};
use craft::ui::docking::{DockPanels, GroupAt, PanelSpec, PanelSpecs};
use craft::ui::shell::CanvasPanel;
use std::sync::Arc;

/// The width the end column opens at, in points; people can resize it.
const SIDE_WIDTH: f32 = 300.0;
/// The height the queue opens at, in points; people can resize it.
const QUEUE_HEIGHT: f32 = 132.0;

/// The panels of the dock. Their names are stored in the saved layout, so renaming one resets layouts to the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum DockPanel {
    /// The image on the canvas. Always docked and open.
    Canvas,
    /// The open images.
    Queue,
    /// Model, scale and output size.
    Enhancement,
    /// The selected image's facts.
    Image,
}

impl DockPanel {
    fn name(self) -> &'static str {
        match self {
            DockPanel::Canvas => "Image",
            DockPanel::Queue => "Queue",
            DockPanel::Enhancement => "Enhancement",
            DockPanel::Image => "Image Info",
        }
    }
}

/// The layout the window opens with: the canvas with the queue under it, and the Enhancement and Image Info panels
/// in a column at the end edge.
pub(crate) fn workspace() -> Arc<Workspace<DockPanel>> {
    let side = Column::new(vec![Group::new(vec![DockPanel::Enhancement], 0), Group::new(vec![DockPanel::Image], 0)]).with_width(SIDE_WIDTH);
    let center = Node::split(Axis::Y, SplitSize::FixedSecond(QUEUE_HEIGHT), Node::tabs(vec![DockPanel::Canvas], 0), Node::tabs(vec![DockPanel::Queue], 0));
    let root = Node::split(Axis::X, SplitSize::FixedSecond(SIDE_WIDTH), center, Node::dock(DockEdge::End, vec![side]));
    Arc::new(Workspace::new(Layout::new(Some(root), Vec::new())))
}

/// A layout the dock saved earlier, if it still reads, validates and shows the canvas; otherwise `None`, and the
/// window opens with the default layout.
pub(crate) fn stored_workspace(json: &str) -> Option<Arc<Workspace<DockPanel>>> {
    if json.is_empty() {
        return None;
    }
    let workspace: Workspace<DockPanel> = serde_json::from_str(json).ok()?;
    workspace.validate().ok()?;
    if workspace.layout().panel_state(&DockPanel::Canvas) == PanelState::Hidden {
        return None;
    }
    Some(Arc::new(workspace))
}

/// The layout as the settings store it.
pub(crate) fn layout_json(workspace: &Workspace<DockPanel>) -> Option<String> {
    serde_json::to_string(workspace).ok()
}

/// The panels' descriptions: names, the canvas protected.
#[derive(Clone, Copy, Debug, Default, PartialEq, craft::ui::contract::PlainData)]
pub(crate) struct Specs;

impl PanelSpecs<DockPanel> for Specs {
    fn spec(&self, panel: &DockPanel) -> PanelSpec {
        let spec = PanelSpec::new(panel.name()).limits(SizeLimits::default());
        if *panel == DockPanel::Canvas { spec.canvas() } else { spec }
    }

    fn permissions(&self, panel: &DockPanel) -> Permissions {
        if *panel == DockPanel::Canvas { Permissions::PROTECTED } else { Permissions::ALL }
    }
}

/// The panels' contents over the app.
pub(crate) struct Panels<'a> {
    pub(crate) app: &'a mut RePixelApp,
}

impl DockPanels<DockPanel> for Panels<'_> {
    fn body(&mut self, panel: &DockPanel, ui: &mut Ui, _: &mut BodyCx<'_>) {
        match panel {
            DockPanel::Queue => panels::queue(ui, self.app),
            DockPanel::Enhancement => panels::enhancement(ui, self.app),
            DockPanel::Image => panels::image_info(ui, self.app),
            DockPanel::Canvas => {}
        }
    }

    fn group_view(&mut self, panels: &[DockPanel], _: usize, ui: &mut Ui, at: GroupAt, _: &mut BodyCx<'_>) -> Option<f32> {
        // The canvas fills the rect it is shown in; protected, it never sits in a flyout, which is what measures.
        let GroupAt::Show(rect) = at else { return None };
        if !panels.contains(&DockPanel::Canvas) {
            return None;
        }
        let app = &mut *self.app;
        let _ = CanvasPanel::new().show(ui, |ui, _| panels::canvas(ui, app));
        Some(rect.height())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_layout_survives_a_save_and_load() {
        let json = layout_json(&workspace()).unwrap();
        let back = stored_workspace(&json).unwrap();
        assert_eq!(layout_json(&back).unwrap(), json);
    }

    #[test]
    fn damaged_or_empty_layouts_fall_back_to_the_default() {
        assert!(stored_workspace("").is_none());
        assert!(stored_workspace("{not json").is_none());
        assert!(stored_workspace("{\"version\": 1}").is_none());
    }
}
