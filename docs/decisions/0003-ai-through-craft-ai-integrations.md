# 0003 All AI through craft-ai-integrations

Date: 2026-11-24. Status: accepted.

## Context

craft-ai-integrations owns the shared AI client, consent, model storage and engines. Its `craft-ai-core` is a local
copy that differs from both craft-libs copies (consent terms, model folders, XMP limits; `docs/CORE-SYNC.md`), and
it says not to mix them. No upscaling runner exists anywhere upstream yet.

## Decision

`repixel-inference` uses `craft-ai-client` and the craft-ai-integrations `craft-ai-core` only. The `craft` facade's
`ai-core` feature stays off. RePixel declares one role (`upscale-image`, `image.upscale`) and reports the client's
answer as it is. It builds no runtime, downloader or registry of its own; the first runner is proposed upstream
([model-integration.md](../model-integration.md)).

## Consequences

- RePixel cannot upscale until an upstream runner exists; it says so in the UI and the CLI.
- No adapter between `craft-ai-core` copies is needed, since RePixel passes no value between them.
