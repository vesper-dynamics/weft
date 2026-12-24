# 0004 · Separate review, staging and shell submission

Implemented · [Decision index](README.md)

## Problem

Treating a parsed response or a successful merge as permission to run would turn a provider, paste or stale completion into an executor. A plan could then claim the wrong command ran.

## Decision

A [proposal](../../../bd-editor/src/review.rs) is bound to draft identity and revision. Staging is an attributed edit. The [adapter](../../shell/src/editor/submission.rs) handles a separate Enter after overlays and slash controls. It binds the edited line to the next status only for a valid staged program.

## Consequences

A second gesture is deliberate. A person can revise or abandon a staged line. The host must preserve the intended command separately, detach on cancellation and consume the status only once. Script input follows Brush directly.

## Check

Use `python3 scripts/context.py handoff`. See `scripts/pty-test.py` and `scripts/replay-test.py` for regression coverage.
