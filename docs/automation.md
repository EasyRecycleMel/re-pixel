# Automation

## CLI (available)

`repixel-cli` runs the desktop app's engine without a window. It never starts the interface.

```bash
repixel-cli commands                 # the command registry
repixel-cli --json commands
repixel-cli models status            # can AI upscaling run, and why not
repixel-cli inspect photo.jpg scan.tif  # size, format, depth, colour model, file size from the headers
repixel-cli --json run '{"command":"file.open_folder","args":{"path":"./photos"}}' '{"command":"image.list"}'
repixel-cli --json run '{"command":"enhance.set_scale","args":{"request":{"kind":"width","width":8192}}}' '{"command":"image.list"}'
repixel-cli models install realesr-general-x4v3.pth   # make a weights file the upscale model
repixel-cli upscale photo.jpg                          # 4×, written as photo-repixel.png beside it
repixel-cli upscale --width 6000 --format jpeg --quality 90 --out ./big *.png
repixel-cli upscale --model web-photo --detail auto photo.jpg   # the web-photo model, at the picture's real detail
repixel-cli models install 4xNomosWebPhoto_RealPLKSR.safetensors  # install the web-photo model (needs a graphics card)
repixel-cli --json run '{"command":"file.open","args":{"paths":["photo.jpg"]}}' '{"command":"enhance.run"}' '{"command":"export.run"}'
repixel-cli --json run '{"command":"file.open_folder","args":{"path":"./photos"}}' \
  '{"command":"enhance.run_all","args":{"save":{"spec":{"format":{"format":"jpeg","quality":90},"suffix":"-4x"},"folder":"./out"}}}'
```

- `run` executes engine commands in their JSON form, in order, in one session, stopping at the first failure. Every
  background job a command causes (`enhance.run`, `enhance.run_all`, `export.run`, and the saves an enhancement
  queues when it finishes) is waited for, with progress on standard error, and reported with its final state
  (`{"result":"jobs",…}`) before the next command runs; any that failed or stopped makes the exit code 1.
- `upscale` opens the files, then enhances and exports each in turn. An export never replaces a file: an existing
  name gets a number. Reports carry file names, never folders.
- `--json` prints one JSON object per command (`{"result": …}`, or `{"result":"error","message":…}`).
- `--ai-store FILE` uses an isolated shared AI store instead of the standard per-OS one.
- Exit codes: 0 success, 1 a command was refused or failed, 2 invalid arguments.

Images open in PNG, JPEG, WebP and TIFF (first page). `file.open` fails as a whole if any file cannot be
opened (exit code 1, the file named, never its path); `file.open_folder` opens the supported images directly in
the folder and lists the others as `skipped`. The `batch`, `devices` and `benchmark` subcommands of the roadmap are
added with the code that runs them.

Engine commands for enhancement settings:
- `enhance.set_model` (`{"model":"general"}` or `{"model":"web_photo"}`): which model enhancements use;
- `enhance.set_detail` (`{"detail":{"mode":"auto"}}`, `{"mode":"full"}`, or `{"mode":"shrink","factor":2}` with a
  factor of 2 to 4): whether the picture is shrunk to its real detail before the model runs. Auto measures it;
  results report `detail` (the shrink used, 1 for none) and `passes` (model passes run);
- `enhance.set_scale`.

`repixel-cli upscale` takes the same as `--model general|web-photo` and `--detail auto|full|2|3|4` (Auto by
default).

Engine commands for enhancement:
- `enhance.run` (`id` optional, the selected image otherwise; `save` optional, `{"spec": …, "folder": …}`, writes
  the result as `export.run` would as soon as it is made);
- `enhance.run_all` (every image without a result, or all with `"again": true`; `save` as above);
- `job.cancel`, `job.cancel_all`, `job.list`;
- `export.run` (`id`, `spec` and `folder` optional; refused with a reason when the result was released);
- `models.install` (a `.pth` is the General model, a RealPLKSR `.safetensors` the web-photo model; the result
  says which), and `models.status`, which reports each model (`upscale`, `web_photo`) and where it runs
  (`"devices": "Metal GPU"`).

Their events are `job_changed`, `result_ready`, `result_released` and `models_changed`.

Background work runs one job at a time, saves before enlargements, so a batch saving each result never holds more
than one unsaved result per image in flight. A session keeps up to 4 GiB of results; past that it releases saved
results, oldest first (never the selected image's, never an unsaved one). A released result keeps its facts
(`result.saved_as`, `result.in_memory: false`); enhance the image again to compare or export it.

## MCP (not available)

`repixel-cli mcp --automation-read-root <dir> --automation-write-root <dir>` is planned for Phase 6 over
craft-mcp-server. It will refuse to start without both roots and refuse any path outside them after
canonicalisation, symlinks included. Registration with the shared `craft-ai-mcp` gateway is the launcher's job,
by the user's consent; RePixel will not write the launcher's app list itself.
