//! Compatibility smoke test: the shared Craft AI widgets (craft-ai-egui, reviewed upstream against storytold/egui
//! 6d518fc) build and draw under the egui revision the Craft framework pins (f5025284), in one workspace with
//! the framework. If either side moves to an API the other lacks, this stops compiling or panics here first.

use craft::egui::{CentralPanel, Context, RawInput};
use craft_ai_egui::{StatusView, ai_status};
use repixel_inference::{Inference, RoleStatus};

#[test]
fn the_shared_ai_status_widget_draws_the_clients_real_answer() {
    let dir = tempfile::tempdir().unwrap();
    let inference = Inference::with_store(dir.path().join("connections.json")).unwrap();
    let status = inference.role_status();
    assert!(matches!(status, RoleStatus::Unavailable { .. }), "nothing can upscale yet: {status:?}");

    let ctx = Context::default();
    let mut output = ctx.run_ui(RawInput::default(), |ui| {
        CentralPanel::default().show(ui, |ui| {
            let view = StatusView { label: "Upscale", status: &status, choices: &[], has_override: false, can_add_here: false };
            let _ = ai_status(ui, &view);
        });
    });
    // The widget painted something (its status line), and the frame's font atlas upload is consumed as a
    // renderer would (the fork refuses to drop unapplied texture deltas).
    assert!(!output.shapes.is_empty(), "the status widget drew nothing");
    output.textures_delta.clear();
}
