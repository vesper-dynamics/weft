# 0003 · Keep one replicated buffer per command

Implemented · [Decision index](README.md)

## Problem

A string plus two independent undo stacks loses attribution when a person edits around an assistant insertion. Byte offsets alone cannot name a peer's edits after concurrent changes.

## Decision

The [buffer](../../../bd-editor/src/buffer.rs) records immutable events with stable atom identities and a single writer per actor. Merge replicas from the same lineage. Keep cursor, mark and overlays in the local draft and line. Apply an offered replacement against its original base.

## Consequences

Hidden anchors and event history occupy space. Enforce capacity and reject a failed edit atomically. Convergence describes shared text. The person still decides whether that text expresses the intended command.

## Check

Use `python3 scripts/context.py merge`. See `editor/tests/buffer.rs` and `editor/tests/convergence.rs` for regression coverage.
