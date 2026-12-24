# 0001 · Embed Brush for shell execution

Implemented · [Decision index](README.md)

## Problem

A separate process per command would lose shell state. Proxying a persistent shell through another terminal would entangle foreground streams with assistant I/O.

## Decision

The [host](../../shell/src/main.rs) embeds Brush in Bash mode. Brush owns parsing, expansion, execution, prompt hooks, job control and status. Weft provides the interactive input backend. Startup files run as written.

## Consequences

Compatibility follows the embedded version. Compare behavior with Bash under disposable homes and document limitations. A broken third-party startup plugin belongs in a compatibility report. Keep personal workarounds out of startup.

## Check

Use `python3 scripts/context.py startup`. See `scripts/bash-compat.py` and `scripts/startup-test.py` for regression coverage.
