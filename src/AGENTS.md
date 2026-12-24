# Shell-independent library

Read the [workspace guide](../AGENTS.md). This is the root `weft` compatibility library. The modules below live in `../bd-context/src` relative to the Weft repository. Keep the `weft::buffer` and `weft::praxis` public paths stable. Work against caller-supplied streams, task snapshots and limits.

| Topic | Start here | Keep true |
| --- | --- | --- |
| `budget` | `context.rs` | Measure the complete encoded envelope. Keep the current attempt, its validity, the goal and all constraints. Try older receipts independently. |
| `evidence` | `evidence.rs` and `ranking.rs` | A prefix consumes budget. Preserve physical line numbers, match anchors, skipped rows, EOF and independent samples. |
| `worker` | `selection.rs` | Accept only distinct known references. Project original excerpts. Preserve coverage on fallback. File coordinates stay local. |
| `skills` | `skills.rs` and `skills/guides/` | Match whole terms. Defer ties. Only the chosen method enters context. Host inspection is separately allowlisted. Follow the [guide procedure](../docs/skills.md). |

Use `cargo test --locked --manifest-path ../bd-context/Cargo.toml --all-features` and `cargo test --locked -p weft`, including the integration tests under `tests/`. A change to the envelope also needs `python3 scripts/replay-test.py` and the provider privacy tests. See [invariants](../docs/invariants.md).
