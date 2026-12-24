# 0016 · Focus local questions on relevant evidence and current work

Implemented. Local routing and task projection updated by [0019](0019-guided-questions.md). Extends [context hygiene](0011-context-hygiene.md) and [model tools](0012-model-tools.md).

## Problem

The local chat path forwarded recent exchanges until they overflowed. A tool result had already become a JSON string when clipping occurred. This could split a record, exclude a late diagnostic or obscure what was missing. Ordinary questions also had no way to refer to the current Praxis step.

## Decision

Use `bd-context` as a deterministic library over supplied data. Keep the conversion from Praxis, final wire encoding and the sealed external packet in `weft`. Keep source grants and command execution with the shell. Only the agent chooses model tools for a round.

- Ordinary questions select up to two complete exchange pairs by shared terms and recent references. Previous answers can be stale. Current evidence takes priority. Tool payloads are scoped to the current operation.
- `/ask @task` explicitly requests a local view of the active ledger. Keep it out of general session memory. Always include the goal and constraints. Select the newest finding and the most relevant earlier one. Preserve the distinction between execution, verified outcomes and superseded work. The model cannot change a verdict.
- Group journal events within the existing 40-entry scope before selection. Protect severe and frequent groups. Preserve headers and leading processes in separate CPU and memory samples. Select numbered file lines before clipping, retain coordinates, mark partial views, and never infer absence from a sample.
- Bound the escaped envelope after reserving output and framing. Remove unrelated history and downsize evidence by source. Keep call/result IDs paired. Reduce offered tools when necessary, then fail closed if the mandatory request cannot fit. Report tools and packet sizes through `/status`.

## Alternatives and limits

Attaching every plan to every question risks unrelated disclosure and consumes space. Storing model-generated summaries as verified findings would give the model authority over the ledger. Lexical selection needs no second model or network service, but it can miss synonyms and implicit references. The budget uses a conservative byte estimate. Exact token use depends on the provider and its chat template.

## Checks

Run `cargo test --locked --manifest-path ../bd-context/Cargo.toml`, `cargo test --locked -p weft --test context` and `cargo bench --locked -p weft --bench context`. The [local replay](../../scripts/followup-test.py) checks a failed step, an unrelated question and a late file incident. The [provider suite](../../scripts/providers-test.py) checks the HTTPS rejection.
