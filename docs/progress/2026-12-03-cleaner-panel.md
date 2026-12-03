# 2026-12-03 — A cleaner settings panel

The owner found the settings panel hard to read: explanations under every control, "graphics card" after each model's
name, "Runs on Metal GPU", and Fit on Screen leaving small pictures small.

## Changed

- Each section (AI Model, Size, Adjustments, Faces) has an ⓘ button at the end of its header whose tooltip holds what
  the section's controls do; the lines that said it under the controls are gone. Each model choice also says what it
  is for in its own tooltip.
- Under the model choices, "Using" names the model that runs, without where it runs: the shared store's route
  labels end in ", graphics card" or ", processor", and RePixel now reports the name without it (`model_name` in
  repixel-inference). Where it runs stays in the status bar ("Metal GPU" on a Mac, "graphics card" or the
  processor elsewhere). The face model reads "GFPGAN v1.4, by TencentARC", as the other models name their authors.
- Adjustments shows Denoise only while the General model is chosen; a download a control needs is its button alone.
- Size, Adjustments and Faces start closed; AI Model and Image Info start open.
- Fit on Screen (and a newly opened picture) fills the view however small the picture is, up to 6400 %; it stopped
  at 100 % before (the framework's default fit ceiling).

## Checked

- `cargo xtask ci`: all six steps. UI tests open a section before using its controls; new tests: Denoise shows for
  the General model alone, and a small picture opens larger than 100 % (fails with the old ceiling).
- The window, captured with isolated settings and AI folder: the panel as described, the owl at 391 %.
- The ⓘ tooltips were not seen on screen (this session cannot move the pointer); the owner's look is the check.
