# 0006 · Budget the current operation before adding history

Implemented · [Decision index](README.md)

## Problem

Large files and long plans exceed small model windows. Blind truncation can remove a constraint or substitute old proof for a current failure.

## Decision

[Budget](../../../bd-context/src/context.rs) reserves output and framing, measures the serialized envelope and rejects excess mandatory content. Project only the relevant task state. Try older receipts under both count and byte limits. The retrieval path preserves original references and coverage.

## Consequences

A request may need narrowing. Report omissions and never infer absence from a partial scan. Bytes offer a repeatable ceiling while model tokenization remains an estimate. Contributor source topics have their own independent byte cap.

## Check

Use `python3 scripts/context.py budget`. See `tests/context.rs` and `tests/praxis.rs` for regression coverage.
