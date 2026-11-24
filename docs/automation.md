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
```

- `run` executes engine commands in their JSON form, in order, in one session, stopping at the first failure.
- `--json` prints one JSON object per command (`{"result": …}`, or `{"result":"error","message":…}`).
- `--ai-store FILE` uses an isolated shared AI store instead of the standard per-OS one.
- Exit codes: 0 success, 1 a command was refused or failed, 2 invalid arguments.

Images open in PNG, JPEG, WebP and TIFF (first page). `file.open` fails as a whole if any file cannot be
opened (exit code 1, the file named, never its path); `file.open_folder` opens the supported images directly in
the folder and lists the others as `skipped`. The `upscale`, `batch`, `devices` and `benchmark` subcommands of the
roadmap are added with the code that runs them.

## MCP (not available)

`repixel-cli mcp --automation-read-root <dir> --automation-write-root <dir>` is planned for Phase 6 over
craft-mcp-server. It will refuse to start without both roots and refuse any path outside them after
canonicalisation, symlinks included. Registration with the shared `craft-ai-mcp` gateway is the launcher's job,
by the user's consent; RePixel will not write the launcher's app list itself.
