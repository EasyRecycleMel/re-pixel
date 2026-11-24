# 0004 Typed command registry in the engine

Date: 2026-11-24. Status: accepted.

## Context

Desktop, CLI and MCP must behave the same, and the shared rules require panels to change state only through
registered commands and never to present unsupported behaviour as success.

## Decision

`repixel-engine` has one `Command` enum (serde-tagged JSON `{"command", "args"}`) and a static registry
`COMMANDS` describing each command. `Engine::execute` is the only state-changing entry point; `Engine::check`
says why a command cannot run. A command is added to the registry in the same change that implements it, and a
test keeps the enum and the registry one to one. Viewport zoom and pan stay presentation state in the viewport;
the comparison mode is engine state because automation can set it.

## Consequences

- The CLI is a thin parser over the engine; its `commands` output is the registry.
- JSON schemas are hand-written argument shapes for now; generating real JSON Schema is a follow-up for MCP.
