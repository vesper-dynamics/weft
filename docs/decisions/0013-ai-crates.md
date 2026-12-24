# 0013 · Isolate provider transport and agent orchestration into optional crates

Package layout superseded by [0018](0018-boundary.md). Extends [0005](0005-optional-assistance.md), [0008](0008-panels.md), [0011](0011-context-hygiene.md) and [0012](0012-model-tools.md).

## Problem

Model HTTP/HTTPS transport, SSE/tool-call decoding, provider profiles, payload tracing and the agent tool loop lived inside `weft-shell` alongside Brush and raw terminal control. Egress rules relied on runtime JSON checks rather than sealed packet types, and users who wanted a pure AI-free shell binary could only disable inference at runtime with `--offline`.

## Decision

Split the live AI runtime out of `weft-shell` into two independent workspace crates enforced by [architecture checks](../../scripts/architecture.py):

- **`bd-provider`** ([provider/](../../../bd-provider/AGENTS.md)): Owns provider profiles, destination validation, loopback HTTP/SSE/tool-call transport, explicit-text HTTPS curl isolation, loopback `/v1/models` discovery and payload tracing. Accepts only cleaned `weft::context::Packet` values for loopback and sealed `weft::context::ExternalPacket` values for external HTTPS. Keeps the in-process replay hook strictly behind `feature = "test-hook"` in `weft-shell`'s dev-dependencies. Cannot import `brush-core`, `bd-editor`, `bd-ui`, `bd-praxis` or host observers.
- **`bd-agent`** ([agent/](../../../bd-agent/AGENTS.md)): Owns `Assistant`, the loopback tool loop, cwd-scoped workspace tools, reviewed `propose_patch` / `/apply`, prompt templates, structured reply validation and the evidence `Worker`. Communicates with the shell exclusively through the narrow `Host` trait and returns typed `Reply` values without ever importing Brush or owning the terminal lease.

Gate both crates in `weft-shell` behind the default `ai` Cargo feature (`default = ["ai"]`, `ai = ["dep:bd-agent", "dep:bd-provider"]`). Building with `cargo build -p weft-shell --no-default-features` produces a standalone Linux shell with zero model transport, zero LLM client code and zero agent runtime linked.

## Tradeoffs and checks

`weft-shell` retains a small `ShellHost` adapter and read-only host observers (which also power local `/inspect`). Standalone builds still link the synchronous `weft` library for `/find`, `/around`, `/skills`, terminal sanitization and manual `/plan local`. [Architecture checks](../../scripts/architecture.py), [development tests](../../scripts/development-test.py) and [the check script](../../scripts/check) guard both default and `--no-default-features` builds.
