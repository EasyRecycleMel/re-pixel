# 2026-12-09 — Windows: the card's memory per tile, and the window closing

On a Windows PC with an NVIDIA RTX 3070 (8 GB), Photo and Web photo stopped partway through a picture with "The
graphics card stopped while upscaling", and the window sometimes closed during them. There were two causes. Each is
fixed, and the fixes are measured below.

## Causes

- **Each tile kept its own memory pool.** The shared engine (craft-ai-integrations) runs each request, a tile, on a new
  thread. Burn's runtime (cubecl) gives each thread a stream of its own, with its own memory pool and staging buffers,
  and keeps them after the thread ends.
  - Web photo grew the process by 0.6–0.8 GB a tile, from 1.6 GB to 6.6 GB, and failed at tile 11.
  - Photo failed at tile 13, with the card at 7.6 of 8 GB.
  - cubecl's error handler panics on the out-of-memory error, and RePixel reports that panic as the card stopping.
  - Not a driver reset: Windows logged none.
- **The window lost its graphics device while a model kept the card busy.** On Windows, wgpu 30's Vulkan swapchain
  waits at most one second for each frame's image. It counts a longer wait as an unexpected error, and wgpu then
  treats the device as lost.
  - A Photo tile keeps the card busy for about 2.4 s.
  - The window closed during tile 5 in one run, and during tile 3 in an earlier session of the installed app.
  - In a diagnostic build, the device was lost during tile 2, with "Unexpected error variant (driver implementation
    is at fault)".
  - egui then panicked on its next upload ("Failed to create staging buffer for index data").
  - Card memory was at 3.2 of 8 GB, and Windows logged no driver reset.
  - The CLI has no window, so it never hit this. Macs draw through Metal, which has no such wait.

## Changed

- **One stream for every thread.** `repixel-upscale-burn` and `repixel-upscale-diffusion` call
  `cubecl_environment::stream::set_policy(StreamPolicy::Single)` at the start of `graphics_card_answers`. Every model
  load goes through that before its first kernel, so it covers the window, the CLI and every model on the card.
  - The setting is process-wide.
  - New dependency: `cubecl-environment` `=0.11.4` (MIT OR Apache-2.0). It was already in the graph through Burn, at
    the version Burn uses, and is now in the dependency inventory.
- **On Windows the window draws through Direct3D 12** (OpenGL where there is no Direct3D 12 card), not Vulkan
  (`ui-egui/src/start.rs`).
  - Direct3D 12 waits for a frame's image the same way, but goes on after a timeout instead of losing the device.
  - The models still compute through Vulkan: cubecl chooses its own interface.
  - `WGPU_BACKEND` still chooses for the window.
  - Macs and Linux are unchanged.
- **Docs:** hardware support (what has now run on Windows, and the window's interface there).

## Choosing one stream over a cleanup after each tile

The other way to fix the memory was to free each thread's pool after every tile (`Device::memory_cleanup`). Both were
measured on the same pictures:
- Web photo: a 3500×2200 crop of a 4510×3627 photo, 20 tiles.
- Photo: `docs/images/repixel-window.png`, 45 tiles.

"Process" is the CLI's own dedicated and shared video memory after each tile.

| | Before (a stream per thread) | One stream | Cleanup after each tile |
|---|---|---|---|
| Web photo, 20 tiles | failed at tile 11 | 20 of 20 | 20 of 20 |
| — process, dedicated | 1592 → 6607 MiB | 751 MiB after every tile | swings 521–1364 MiB |
| — process, shared | 130 → 1383 MiB | 128 MiB after every tile | 128 → 1760 MiB |
| — seconds a tile | 11.1 | 11.2 | 11.3 |
| Photo, 45 tiles | failed at tile 13 (installed app) | 45 of 45 | 45 of 45 |
| — process, dedicated | | 1395 MiB after every tile | swings 310–1311 MiB |
| — process, shared | | 59 MiB after every tile | 63 → 547 MiB |
| — seconds a tile | 2.4 | 2.4 | 2.4 |

One stream was chosen:
- It keeps memory flat on every measure, at the same speed.
- It is one line that covers every route into Burn.

The cleanup leaves each new thread's staging buffers behind. That is about 86 MiB a Web photo tile, enough to run
out again on a larger picture, and every runner would need the call after every job.

## Checked

- **CLI, final build, `nvidia-smi` before and after:**
  - Web photo, 20 tiles: 1711 MiB before, 1703 MiB after. All 20 done at 11.0 s a tile. The process held 751 MiB
    dedicated after every tile, with a peak on the card of 3815 MiB.
  - Photo, 45 tiles: 1703 MiB before, 1557 MiB after. All 45 done at 2.4 s a tile. The process held 1395 MiB after
    every tile, with a peak of 4101 MiB.
- **Window, final release build:** the same picture with Photo, started from the window. All 45 tiles finished, the
  window stayed open, and nothing was written to stderr.
  - The window's dedicated memory was 1624 MiB after every tile.
  - Its shared memory rose from 174 to 197 MiB, about 0.5 MiB a tile. The CLI's stayed flat, so this is the
    window's own. Not looked into.
- **The two window interfaces side by side** (a diagnostic build, not kept): on Vulkan the window lost its device at tile 2
  and closed two tiles later; with `WGPU_BACKEND=dx12` it finished all 45.
- **`cargo xtask ci` on this PC:** all six steps passed: fmt, clippy, test, xtask-test, egui-fork and layers. That is
  247 tests, the new card test among them, running on the card.

## Tests

- `upscale-burn`'s `tiles_on_new_threads_reuse_the_cards_memory` runs tiles on new threads, as the shared engine does,
  and checks that the memory Burn reserves does not grow.
  - With cubecl's default it fails on this PC: 60 MB after 2 tiles, 248 MB after 8. With the fix it holds 29 MB after
    both.
  - It needs a graphics card and returns early without one. CI's runners have none, so in CI it checks nothing.
- The window fix has no test. Catching it needs a window, a card and a computation longer than a second, and what the
  fix sets is a constant.

## Not done

- Not measured on a Mac. One stream applies there too, and the Mac window is unchanged.
- Not run on Linux, or on AMD or Intel cards.
- Only Photo and Web photo were run on this PC.
- Fine detail on an 8 GB card is still to come ([design/fine-detail-on-burn.md](../design/fine-detail-on-burn.md)).
- Upstream, not filed:
  - A thread per job in craft-ai-integrations' shared engine. The issue text was given to the owner.
  - wgpu counting a slow frame as a lost device on Windows' Vulkan.
  - egui-wgpu panicking instead of recovering from a lost device.
