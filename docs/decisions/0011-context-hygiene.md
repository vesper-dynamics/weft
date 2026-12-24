# 0011 · Clean model context before measuring it

Implemented. Extends [0006](0006-context.md) and [0010](0010-reasoning.md).

## Problem

Cutting a serialized inventory at a byte limit loses structure. Filtering a single transport misses other endpoints. Treating commands like log text can silently change quoting or shell meaning.

## Decision

The [packet builder](../../../bd-context/src/context.rs) cleans inputs before serialization for the worker, primary, external endpoint and plan preview. All text loses terminal escapes and hidden controls. Only automatic observations receive [credential masking and whitespace cleanup](../../../bd-context/src/clean.rs). [Compaction](../../../bd-context/src/compact.rs) removes array tails before clipping strings and reports coverage. The final wire size includes escaping, optional fields and framing. Mandatory task state must still fit. HTTPS accepts the same explicit-only schema as before.

## Tradeoffs and checks

Formatting controls can carry legitimate meaning in Unicode text. Pattern matching can miss secrets or redact harmless examples. The original draft, receipts and host data remain local and unchanged. [Context tests](../../tests/context.rs) exercise redaction scope, Unicode, structural loss and exact admission limits. Use [scripted replay](../../scripts/replay-test.py) to check the receiving side.
