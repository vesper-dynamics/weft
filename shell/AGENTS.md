# Interactive host

Read the [workspace guide](../AGENTS.md). Paths below are relative to `shell/src`. Work from the workspace root with `python3 scripts/context.py TOPIC`. For prompt, key or overlay changes also read [editor guidance](../../bd-editor/AGENTS.md).

## Follow the effect

| Topics | Start here | Regression to prevent |
| --- | --- | --- |
| `startup` | `invocation.rs`, `main.rs` | Personal plugin exceptions, model-dependent startup or controls in noninteractive input. Test synthetic rc files and embedded Brush. |
| `terminal`, `viewport` | `terminal.rs`, `keyboard.rs`, `display.rs` | Reading ahead into a foreground program, leaving raw mode enabled or mapping cells differently from the renderer. |
| `inline`, `history-panel` | `display/inline.rs` and `editor/view.rs` | Check shrink and grow, query visibility, parked drafts and cursor restoration in `scripts/ui-test.py`. |
| `modal-host`, `modal-input`, `modal-directory`, `modal-settings` | `editor/workbench.rs` and its children | Lost shell output, applying edits on cancel, executing a filter, bypassing offline mode. Read the [panel guide](../../bd-ui/AGENTS.md) and run `scripts/ui-test.py`. |
| `submit`, `handoff` | `editor.rs`, `editor/submission.rs`, `control/plan.rs` | Consuming a status twice or associating a cancelled step with the next command. Keep the only interactive Brush handoff in the submission adapter. |
| `review`, `instruction` | `control/review.rs`, `editor/request.rs`, `busy.rs` | Sending unselected text or losing the parked draft. Typeahead is literal. Reject proposals invalidated by restored input. |
| `atuin`, `storage` | `editor/recall.rs`, `editor/storage.rs` | Importing or persisting in private mode, unstable snapshots and duplicate history writes. |
| `controls`, `help` | `control.rs`, `help.rs` | Duplicate command directories. Derive routing, completion and diagnostics from one list. Derive shortcut labels from live bindings. Test F1 and slash help. |
| `verify` | `task_ui.rs`, `task_ui/verify.rs` | Implicit shell evaluation in checks, inherited proof or verifying a criterion from exit status alone. Resolve only a named directory variable. |
| `follow-up`, `inspection` | `inquiry.rs`, `assistant/observation.rs` | Stale observations and invented facts. Retain one bounded human subject, re-inspect and distinguish unavailable results from empty results. |
| `inventory`, `devices`, `peripherals`, `overview`, `journal` | `inspect.rs` and the selected observer | Confusing available and installed memory, treating partial inventories as complete or exposing serial numbers. Preserve evidence units and journal scope. |
| `worker`, `files` | `worker.rs`, `research.rs`, `research/around.rs` | Sending search locations, neighbors or an offline search to a model. Require explicit research for file excerpts. Probe with synthetic data. |
| `routing`, `profiles`, `egress` | `control/inference.rs`, `control/providers.rs`, `settings/`, `assistant/send.rs` | Bypassing the launch lock or carrying local context across the external boundary. Update the [privacy matrix](../docs/providers.md) with every egress change. |
| `prompt`, `transport`, `https` | `assistant/prompt.rs`, `assistant/reply.rs`, `provider/` | Divergent previews and calls, accepting partial replies or trusting credentials to an unvalidated destination. |
| `stream`, `trace`, `replay` | `progress.rs`, `panel.rs`, `diagnostics.rs`, `trace.rs`, `replay.rs` | Untrusted terminal escapes, payloads in debug or a test transport in a shipping build. Only explicit trace mode may capture payloads. |

## Exercise the real boundary

Run `cargo test --locked -p weft-shell` and `cargo build --locked`. Use the focused PTY named by the topic. Assertions about a new prompt must distinguish redraws from animation ticks. Run `./scripts/check` for cross-cutting changes. [Testing](../docs/testing.md) describes the opt-in suspend and TLS checks.
