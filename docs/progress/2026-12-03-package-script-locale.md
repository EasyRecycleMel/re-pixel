# 2026-12-03 — Package script under a non-UTF-8 locale

`packaging/macos/package.sh` stopped at its first line of output ("arch…: unbound variable") in a shell whose locale
reads "…" as part of a variable name. The variable is braced (`${arch}…`); the script runs the same in any locale.
