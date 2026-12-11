# 2026-12-10 — The request log names the model that ran

The shared request log (`jobs.jsonl`) named the wrong model for three tools: Art was logged as the General model
(`realesr-general-x4v3`), and Text and Compression repair as the web-photo model (`4xnomoswebphoto-realplksr`). It
was first seen on Windows and then on the Mac. The pictures were right: each tool ran its own weights.

## Why

A tool's route names a model id, and the shared engine finds the runner by engine and model id. Art uses the General
model's network, and Text and repair use the web-photo model's (RealPLKSR). So their routes borrowed those models' ids
to reach the right runner, and the store (`connections.json`) and the log carried the borrowed id.

## The change

- **Own ids:** `realesr-animevideov3` (Art), `2x-text2hd-v1-realplksr` (Text) and `1xdejpg-realplksr-otf`
  (Compression repair). Each has a runner of its own: the same network's runner under that id and name
  (`SrvggRunner::named`, `SrvggBurnRunner::named`, `PlksrBurnRunner::named`). The runners read the network's size
  and scale from the weights file, as before.
- **Choices follow the route:** installing a route again replaces it under its new id. A choice that named it under
  the old id would then point at a model the route no longer has, and the tool would stop. So when RePixel registers
  a route, a choice of that route under another id (the launcher's or RePixel's own) is moved to the new id.
- **Earlier installs are carried over:** when the app or the CLI starts, `carry_over_model_ids` finds these three
  routes registered under the old ids and registers them again under their own, with the same files, and the choices
  with them. It writes nothing when there is nothing to carry over. If it fails, the old routes still run; only the log
  keeps naming the other model.
- **The names people see** (`ART_LABEL`, `TEXT_LABEL`, `REPAIR_LABEL`) now live with the runners, and the catalogue
  uses them. The words are unchanged.

## Tests

- `every_route_names_its_own_tools_model_and_a_runner_answers_for_it` (inference, unit): no two tools share a model
  id, and a runner answers for every route. It fails on 0.2.1's routes.
- `routes_registered_under_another_models_id_are_carried_over_to_their_own` (inference, integration): a store as 0.2.1
  left it (Text under the web-photo id, Art under the General id, with RePixel's own choice of Art's graphics-card
  route) is carried over; both tools resolve to their own ids and stay ready, and a second pass writes nothing. It
  fails if the choices are not moved.

## Checked on the Mac

- `cargo xtask ci`: all 6 steps, 257 tests.
- End to end in a scratch store (`CRAFT_AI_DIR`):
  - the 0.2.1 CLI installed Text, Art and Compression repair and ran each, and the log named the borrowed ids;
  - this version's CLI, on the same store, carried all three over;
  - the store and the log then named each model's own id, the launcher's choices followed, and the three pictures
    were byte-identical to 0.2.1's.
- Not run: Windows and Linux, which GitHub's checks cover for the tests. The desktop app's start-up calls the same
  carry-over as the CLI; it was not watched.
