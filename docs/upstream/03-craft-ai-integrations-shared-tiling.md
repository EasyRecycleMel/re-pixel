### Problem

Image-to-image models run on tiles: whole high-resolution pictures do not fit the memory a convolutional network
needs, and many models are exported at a fixed input size. Every runner that does this writes its own tiling:

- `craft-ai-engine-rten`, `src/matte/plane.rs`: `tiles(w, h, size, overlap)` with feathered `ramp_weight`
  blending; `matte/pipeline.rs` uses 1024-pixel tiles. Crate-private.
- `craft-ai-engine-burn`, InSPyReNet pipeline (`inspyrenet/pipeline/guided.rs`): 256-pixel tiles and its own
  resize.
- LaMa (#211): a context window around the mask, reflected or resampled to 512 × 512.
- LightCraft (storytold/lightcraft#3493, open): `upscale_rgb`, overlapping tiles with a model scale and a result
  scale, pixel-exact across tile edges in its tests, living in LightCraft's crates.

Each copy has to get the same things right: edge tiles, padding, overlap and seam blending, coordinates when the
model changes the scale, a memory bound, cancellation and progress between tiles. An upscaling runner would be
the fifth copy.

### Proposal

A small shared helper in `craft-ai-engine` (no model code) that runners use for overlapped tiling:

- **Plan:** given the picture size, a tile size, an overlap, a model scale (1, 2, 4 …) and the model's alignment
  (input sizes that must be multiples of n), produce the tiles with their input rects, padded rects and output
  rects. Edge tiles are padded by reflection rather than shrunk when the model needs a fixed size.
- **Run:** iterate the plan, calling the runner's per-tile closure, reporting progress per tile through
  `RunContext` and checking cancellation between tiles.
- **Assemble:** write each tile's output into the result with a feathered weight over the overlap (the rten matte
  ramp), cropping the padding, at the model's scale.
- **Bound:** the plan states its peak memory for a given tile size, so a runner can pick the tile size from a
  budget.

The rten matte code is the obvious starting point; LightCraft's maintainers may prefer to contribute theirs. Moving
code and changing behaviour would be separate PRs.

### Done when

- A stand-in model (identity, or nearest-neighbour ×4) run through the helper gives the same picture as running it
  on the whole image, for sizes that are not multiples of the tile and for 1×1 and one-row pictures.
- The output size is exactly the input size times the scale.
- Cancellation stops before the next tile; progress reaches 100 % only when assembly finishes.
- The matte runner uses the helper with its current tests unchanged.

*Filed from RePixel, an independent upscaling app built on the shared Craft libraries.*
