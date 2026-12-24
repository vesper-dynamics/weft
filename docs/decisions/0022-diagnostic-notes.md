# 0022 · Measurements and model-selected notes

Implemented 2026-12-16. Supersedes the free-form diagnostic commentary in [0021](0021-guided-planning.md) and the primary-only routing in [0020](0020-local-diagnostics.md).

## Why

Two of six investigations exhausted 2,048 tokens in reasoning before any visible text. All 29 measured rows matched the evidence. A larger allowance would spend more time on a short, optional comment. Suppressing every comparison would also discard legitimate observations such as a temperature spread.

## Decision

An interactive user can request the six projections directly with `/inspect measure`. The [host collector](../../shell/src/measure.rs) owns commands, source limits, unit conversion and visible rows in both builds. No model is involved in this command.

For a matching unpinned local `/ask`, the [agent](../../../bd-agent/src/interpretation.rs) offers a scope caveat, a next check and sometimes a comparison. A comparison must follow from the sampled data. For example, a spread of at least 20 °C is a comparison across displayed channels. It establishes neither an operating limit nor a fault. The model chooses one numbered key. See [0023](0023-numbered-notes.md) for the updated wire contract. Only the corresponding host-controlled wording reaches the screen.

A single tool-free request contains the question, projected sample and available choices. The default recipient is the local primary. An explicitly configured loopback worker can receive it instead. This consent is independent of permission to select journal messages. It sends counts alone for boot measurements. See [provider scope](../providers.md).

The note deadline is at most ten seconds. Failure, clipping or an unrecognized key keeps the measured rows and displays a labeled local caveat. An unavailable source skips inference. There is no retry or cross-model fallback. Replies stay out of dialogue and cannot create proposals. Cancellation remains with the host.

## Tradeoff and proof

The selection can be unhelpful even if the evidence supports it. Use a more specific open question or explicit guide for analysis requiring several sources. A cold model can exceed the note deadline. Check elapsed time and the recorded outcome before tuning budgets.

Run `python3 scripts/shell-independence.py`, `python3 scripts/followup-test.py` and `python3 scripts/auto-session-test.py` after a debug build. The latter two exercise both model roles with synthetic responses. A traced [investigation](../debugging.md#run-an-automated-session) requires the requested role, one accepted choice, matching visible text and independently checked units. Local fallback does not pass it.
