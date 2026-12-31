# Working on Weft

Weft is a usable Bash-style shell with optional assistance. A person owns every interactive submission. Preserve predictable shell behavior, responsive editing and the ability to inspect why Weft made a suggestion.

Follow the [shared rules](../baby-dragon/AGENTS.md). [HANDOFF.md](HANDOFF.md) says what is true now.

This is the canonical engineering guide for Weft. Apply the relevant local guide as well. Check explicitly which files your tool loaded.

## Start with one behavior

1. Check `git status --short --branch` and `git log -5 --oneline`. Preserve unrelated work. Read the [README](README.md) and the current [checkpoint](HANDOFF.md).
2. Describe the intended behavior and an observable failure. Identify the owner with `python3 scripts/context.py --find receipt` or list all topics without arguments.
3. Read the owning guide and test. For example, `python3 scripts/context.py handoff` gives paths and a check. Add `--source` for up to 16 KiB of current source. Read a second topic only when the change crosses a boundary.
4. For architecture work consult the [dependency graph](docs/architecture.md), [invariants](docs/invariants.md) and relevant [decisions](docs/decisions/README.md). For task work start with the [Praxis invariants](docs/praxis.md#8-foundational-invariants). The [proposal](WEFT-RUST-PLAN.md) includes future work. Verify behavior in current code and tests.
5. Make one coherent change. Exercise rejection and cancellation as well as success. Review the diff and revise the test, topic index and docs alongside the implementation.

## Find the owner

| Package and local instructions | Owns | Useful topics |
| --- | --- | --- |
| [bd-context](../bd-context/src/lib.rs) | Evidence retrieval, selection, task projection, guides and model packets | `attention`, `clean`, `chat-budget` |
| [bd-search](../bd-search/AGENTS.md) | Query grammar, ranking, byte offsets and similarity | `filters`, `ranking` |
| [bd-ui](../bd-ui/AGENTS.md) | Headless Ratatui lists, styling and panel layout | `surfaces`, `colors`, `modal-host` |
| [bd-editor](../bd-editor/AGENTS.md) | CRDT, drafts, key decisions, recall, layout | `merge`, `motion`, `actions`, `search`, `review` |
| [bd-praxis](../bd-praxis/AGENTS.md) | Task, revisions, receipt validity, verification | `ledger`, `revision`, `proof` |
| [weft](src/AGENTS.md) | Compatibility exports for the independent crates | `budget`, `chat-budget`, `evidence`, `skills` |
| [bd-provider](../bd-provider/AGENTS.md) | Loopback HTTP, explicit HTTPS, SSE/tool-calls, profiles, trace | `transport`, `https`, `sse`, `profiles`, `model-list`, `trace` |
| [bd-agent](../bd-agent/AGENTS.md) | Tool loop, workspace tools, reviewed patches, prompts, worker | `questions`, `tools`, `workspace-tools`, `patch`, `worker`, `egress` |
| [weft-shell](shell/AGENTS.md) | Brush, terminal, controls, host facts, Markdown UI (optional `ai` feature) | `startup`, `handoff`, `routing`, `agent-host`, `markdown` |

For shell editing, terminal or help changes read both the shell and editor guides. The shell composes the libraries. Keep Brush, environment discovery, processes, terminal leases and model I/O in the host.

## Preserve these boundaries

- Brush owns language semantics, execution, process groups, foreground I/O, prompt hooks and exit status. Ordinary shell use works without AI. Pass startup files unchanged. Keep plugin selection with the user.
- The host is the only terminal owner. F2 parks the whole line. A panel returns a typed decision, never shell input. Search ranks caller-provided data. Keep access decisions and file reads with the caller.
- A draft is authoritative. Retain identity, revision, attribution and grapheme boundaries. Merge only peers of one command with one writer per actor. A converged buffer still needs human review.
- An assistant response may offer a change. Staging places it in the editor. Only an explicit submission can return the resulting program to Brush. Paste, help, completion, replay, model text and input collected during generation cannot manufacture that event.
- Keep the objective, constraints and receipts in Praxis. Focus each operation on its own task projection. An exit code, a partial observation and confirmation answer different questions. Never reuse superseded proof.
- Check model capacity, reserved output and serialized bytes separately. Refuse an oversized mandatory request. Mark partial coverage and retain provenance. Validate the complete structured reply before mutating anything.
- Keep shell history, foreground output, credentials and unrelated text private. Consult the [provider matrix](docs/providers.md) for every outbound change. Debug metadata and sensitive traces have separate sinks. Never copy user material into fixtures or documentation.
- Give each asynchronous operation an owner, deadline where needed and cancellation path. Bound queues. Release locks before waiting on unrelated work. Keep blocking work off the interactive path. Restore terminal modes on completion, errors, cancellation and unwinding. Retire the spinner before streaming output.

## Implementation discipline

Follow the [coding standard](docs/coding-style.md). Prefer direct control flow, domain names and small modules with `//!` ownership headers. Document public contracts. Isolate effects. Keep the workspace policy, exact compiler pin and lockfile consistent. Review the dependency graph, footprint, license and notices when adding a crate.

- Resolve ownership before introducing shared mutable state. Explain any lock spanning an await.
- Locate the failing invariant before changing tests. Keep regression cases small, synthetic and reproducible. Never weaken a check just to land a patch.
- Reuse existing parsing, validation, layout, history and packet builders. Keep architectural decisions in the [decision log](docs/decisions/README.md). Keep transient progress in the checkpoint.
- Map new Rust modules in `scripts/context_topics.py`. Split oversized topics by behavior. Keep the editor's tighter module limit. Never feed a whole repo, user trace or generated target tree to a model for orientation.

## Verify and finish

Run the focused check first, then `./scripts/check` from the workspace root. It includes the following Cargo gates, public Rustdoc, package and source checks, Bash comparisons, PTYs, scripted providers and notices.

```sh
cargo fmt --all --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

See [development](docs/development.md) for setup and [testing](docs/testing.md) for release, stress, job control, TLS, benchmarks and opt-in live tests. Use disposable homes. Preserve the distinction between a scripted peer, a local transport fixture and a real model.

Keep the adjacent Go checkout independent and reference sources read-only. Never commit private configuration, credentials, recordings, shell history, host observations, logs or build products. Review staged files and `git diff --cached --check`. Commit cohesive work locally with `Agent:` and `Requested-by:` trailers. Do not push, change the login shell or install system software.

Report the behavior changed, important tradeoffs, checks actually run, skipped or failed coverage and remaining risks. Record the verification boundary in [HANDOFF.md](HANDOFF.md).
