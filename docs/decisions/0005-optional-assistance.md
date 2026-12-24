# 0005 · Make inference optional and outbound context explicit

Implemented · [Decision index](README.md)

## Problem

Provider downtime, a bad configuration or a disconnected machine must leave a working shell. Retrying against an unrelated provider could send local observations to a different destination.

## Decision

Keep ordinary input independent of inference. Distinguish a reversible pause from a launch lock. An authorized external request uses the separate [explicit text path](../../../bd-agent/src/send.rs). Keep the evidence worker local. Preserve the [provider matrix](../providers.md).

## Consequences

Local and external requests deliberately have different capabilities. An unavailable model may leave a local answer or an explicit error. Automatic cloud fallback would require a new decision about disclosure and consent.

## Check

Use `python3 scripts/context.py egress`. See `scripts/providers-test.py` and `scripts/inspection-test.py` for regression coverage.
