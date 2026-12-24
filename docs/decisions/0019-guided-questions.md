# 0019 · Gather narrowly requested evidence before synthesis

Implemented. Updates the routing in [0012](0012-model-tools.md) and the projection in [0016](0016-local-context.md).

## Failure

A model inspected memory, described a memory transfer rate as a CPU clock, then requested the processor inventory. Users saw the mistaken draft before the final answer. Separately, a PTY check accepted an echoed question even when inference failed.

## Decision

Use a small [grammar](../../../bd-context/src/skills/inventory.rs) for direct questions about CPU, RAM and GPUs. Weft grants the sources. The [agent](../../../bd-agent/src/grounding.rs) fetches each once before requesting a model answer. Skip unrelated history and tool schemas on this path. Directory basename questions need only the final component. For a simple failed `cat NAME`, `/fix` can attach a fresh metadata check. The shell never parses a complex program a second time for this check.

Other questions can still require exploration. Narrow the [tool list](../../../bd-agent/src/routing.rs) by purpose, retain a general fallback and enforce the advertised names before dispatch. Hold prose from tool-capable requests until the round ends. Discard intermediate hypotheses before display and resubmission. Tool-free requests stream. Raw fragments remain visible in explicit private traces.

Praxis owns per-step evidence. Keep the current focus, prior gaps grouped by status and the latest attempt in a local task question. Submission text stays in the ledger. A later independent confirmation may settle a zero-exit failed check without executing the command again.

## Tradeoffs and checks

A fixed grammar misses paraphrases. Tool scoping can omit a useful action. A tool-capable round can take longer to show its first answer. Compare actual requests using [guided sessions](../debugging.md#run-an-automated-session). Neither a reachable endpoint nor a configured model proves inference.

[Replay](../../scripts/followup-test.py) checks mixed content, argument recovery and fresh follow-ups. [Guided replay](../../scripts/guided_replay.py) exercises fixed file approvals. The reviewer supplies the directory, name, prior state and new contents independently. No generated shell text becomes input. Keep replay fixtures outside production binaries.
