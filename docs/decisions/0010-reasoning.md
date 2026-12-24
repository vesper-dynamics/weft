# 0010 · Separate provider reasoning from answer content

Implemented. Extends [0005](0005-optional-assistance.md) and [0006](0006-context.md).

## Problem

Some providers charge reasoning against the output limit and stream it in a separate field. Ignoring that field makes an early cutoff look like an empty response. Appending it to the answer could expose sensitive text or turn a discarded proposal into a valid plan. Setting an effort level on every request would break servers that reject the field.

## Decision

The [stream decoder](../../../bd-provider/src/stream.rs) distinguishes answer text from `reasoning` and `reasoning_content`. Only answer content can reach the renderer, evidence selector or proposal parser. A separate reasoning fragment can change the progress indicator to Thinking before the first answer. A length cutoff always fails the operation, even if the partially received content parses.

Debug metadata records byte counts. A [sensitive trace](../debugging.md) can retain a separate UTF-8 prefix of up to 64 KiB per call and marks clipping. The decoder rejects more than 256 KiB of reasoning per call. Weft never replays this field as context.

The [budget](../../../bd-context/src/context.rs) reserves the selected endpoint's output allowance and measures the serialized request including any explicit effort. Unset effort omits the field. The [HTTPS check](../../../bd-provider/src/https.rs) accepts only known effort values and continues to reject unexpected fields. [Generation settings](../providers.md#generation-settings) document precedence and the independent worker limit.

## Tradeoffs and checks

A larger output allowance leaves less space for input. A provider can still hit its limit or omit reasoning entirely. Bytes and timing cannot measure hidden token use. The user decides whether to retry.

Run [scripted replay](../../scripts/replay-test.py) to exercise a reasoning-only cutoff, a malformed retry and a valid plan that remains pending review. The [recording test](../../scripts/record-test.py) checks the visible exchange, trace and metadata separately. The [follow-up test](../../scripts/followup-test.py) checks that a later question gets fresh evidence without prior model prose.
