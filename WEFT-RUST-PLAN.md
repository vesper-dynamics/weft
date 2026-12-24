# Weft in Rust

Architecture proposal · Linux first · MIT for original code · Go reference c7acdcf

This is the original design and remaining target. See [the implementation](docs/architecture.md) and [verification matrix](docs/testing.md) for current behavior.

Build an interactive shell with an embedded Brush runtime. Weft owns the editing experience and Praxis owns the task. A user can open the shell offline, run a pipeline, start a job, or fix a broken model configuration without waiting for inference. A task can pause during an ordinary shell session and resume with a different model.

Keep the Go program independently runnable. Use its behavior, tests and failure cases as references. Reimplement the contracts in Rust. Keep Go available for people who need their existing zsh or fish runtime. The initial native target is Brush's Bash-compatible language. No automatic login shell changes, startup file rewrites, or silent claims of full Bash compatibility.

## 1. Prove the shell first

Compose brush-core, brush-builtins and the matching parser from one compatible release family. Use brush-interactive as a reference and evaluate its public integration points before building the Weft editor. Keep Brush types inside the shell adapter. The parser that validates a submitted draft must agree with the engine that runs it. Parsing a suggestion must never execute expansions, prompt hooks or completion functions.

One long-lived shell session owns variables, functions, aliases, options, working directory, job table and exit state. One terminal owner changes modes. While editing, the UI draws a single frame from prompt, draft, cursor, menus and asynchronous messages. While a job owns the foreground, the UI stops reading and drawing. Restore terminal modes on interruption, suspension, cancellation and failure. Queue or discard stale model events by request generation and draft revision. Never let a background task hold a shell lock across a provider call.

Start with a clean startup mode and an explicit Weft rc file. Offer documented Bash-compatible startup as an opt-in. Run normal prompt hooks once per real prompt, preserve command status and pipeline metadata before rendering, and measure display cells after styling. Support Starship through normal shell initialization where possible. Keep a plain prompt fallback. AI redraws must never rerun prompt commands.

**Baseline already observed.** Standalone Brush 0.4.0 with Starship 1.28.0 in an isolated PTY rendered a custom prompt after eval of starship init bash. A variable persisted and the next command saw status 1 after false. Repeat in the embedded shell. This observation does not establish embedded integration, job control or compatibility with a personal rc file.

**First release gate.** Compare standalone Brush and Weft under PTY tests for pipelines, redirects, heredocs, aliases, functions, traps, completion, multiline paste, Unicode, resize, Ctrl+C, Ctrl+Z, fg/bg, nested shells, full-screen apps and terminal recovery. Test interactive, script, stdin and -c modes. Disable AI interpretation in noninteractive modes. Record unsupported behavior rather than silently dispatching to another shell.

## 2. Make the code easy to change with small models

Use one Cargo workspace and lockfile. Start with a binary, shell adapter and pure Praxis library. Add the boundaries below as modules, promoting them to crates when independent tests, build features or import restrictions justify it. Keep provider SDKs and terminal dependencies out of pure logic.

| Owner | Public contract | A focused test |
|---|---|---|
| shell | Submit approved source, emit execution receipt, expose narrow state queries | status survives prompt hooks |
| editor | Snapshot, revision, anchored edits, actor undo, review | stale proposal cannot stage |
| terminal | Normalize input and draw frames under a terminal lease | resize during streaming |
| praxis | Reduce task events into state and next permitted decisions | revision preserves constraints |
| context | Project task state within measured limits | mandatory facts survive pressure |
| evidence | Ingest bounded records, aggregate, index, page and cite | late contradiction stays discoverable |
| skills | Match metadata, load relevant sections, validate prerequisites | ambiguous request retains alternatives |
| policy | Decide typed inspections and validate approved operations | data cannot grant authority |
| inspect | Execute fixed read-only requests and return typed observations | partial inventory cannot establish absence |
| providers | Encode, size, stream, cancel and decode model calls | interrupted tool call is discarded |
| config | Validate settings, protect credentials and redact diagnostics | private fields stay out of logs |
| app | Route user events, schedule operations and enforce lifetimes | cancelled task cannot alter the next prompt |

Each owner gets a short module header with purpose, allowed imports, invariants, public entry points and a focused test command. Keep a root AGENTS.md as a routing table by symptom. Put a fixture beside each contract. Aim for 100–300 lines per implementation file, with review above 350. Split by responsibility and avoid layers of trivial forwarding. A routine fix should need one contract, one implementation and one test. Record exceptions that span owners.

Use typed IDs and enums at boundaries. Prefer ordinary functions and explicit state transitions. Keep async I/O at the edges. No global mutable session, giant prelude, hidden code generation or catch-all utilities module. Avoid cloning full observations between layers. CI checks formatting, clippy, focused tests, workspace tests, dependency direction, license coverage and documentation examples. Measure cold build, incremental edit time and how many files a representative fix touches.

## 3. Praxis is the task model

See the [full Praxis specification](docs/praxis.md) for the reusable task model and [Praxis and context](docs/architecture.md#praxis-and-context) for current Rust behavior.

Maintain three separate lifetimes. Shell state lasts for a session. Task state survives operation and model changes. The working context exists for exactly one operation. Keep task state in memory by default. An optional private checkpoint may persist reviewed constraints, findings and receipts with schema versioning and expiry. Never implicitly persist raw host observations, shell transcripts or credentials.

1. Orient from objective, non-negotiable constraints and observable acceptance criteria.
2. Focus on one eligible operation with explicit dependencies and a bounded cost.
3. Project just the evidence, relevant skills and prior decisions required for that operation.
4. Act through a typed inspection, model proposal or human-approved submission.
5. Observe the actual action, exit status, supporting facts, coverage and uncertainty.
6. Consolidate a receipt and source-backed findings. Release temporary context.
7. Reassess acceptance criteria. Continue, revise remaining work, pause, request a missing decision or finish.

Represent operations with stable IDs, revision, dependencies, purpose, expected observations and status. A receipt records proposed and actual commands separately, execution ID, timestamps, status, relevant evidence IDs and verification verdict. Preserve earlier revisions. A manual change invalidates affected assumptions. Pause and resume recheck dependencies. Skipping a required check leaves a criterion unresolved. Exhausting steps never implies success.

Verification consumes a typed criterion and matching evidence from the correct execution or a fresh inspection. Use confirmed, partial, contradicted and inconclusive. Require an evidence reference for each positive claim. Reject references that are expired, unrelated or incomplete for the claim. Keep completed tasks available for final verification. Never classify a verdict by substring. A failed test command may mean the test itself was invalid.

**Example.** Capture a temporary directory as a task artifact through an explicitly scoped operation or a narrow approved variable lookup. Keep its path local until needed. Verify the exact file using an approved bounded read or content comparison. A successful cat, an empty editor buffer and a failed comparison are three different facts. Ordinary foreground output remains private. Never silently tee interactive programs or read arbitrary shell variables into prompts.

## 4. Context and retrieval

All model calls, including retries, specialists, worker extraction and final synthesis, pass through the same budget check. Each request declares provider, model, purpose, input and output limits, byte ceiling, deadline, allowed sources, tool-call budget and required evidence. Reserve output and reasoning allowance before fitting input. Measure the actual serialized provider request including tools, schemas, escaping and envelopes. Track token counts separately using a compatible tokenizer when available and a conservative estimate otherwise. Never equate bytes with tokens.

| Priority | Contents | If it does not fit |
|---|---|---|
| Required | authority, objective, active constraints, focused step, criterion, actual action, relevant failure and uncertainty | split the operation or return a visible budget error |
| Evidence | decisive observations, provenance, contradictory facts and coverage | aggregate, page or perform a narrower inspection |
| Guidance | relevant skill sections and minimum tool schemas | load on demand by stable ID |
| Optional | supporting receipts, older findings, conversation, examples | drop with telemetry |

Rebuild from durable state after every operation. Mark evidence with source, collection time, shell epoch, scope, completeness and retention deadline. Revalidate volatile facts after state changes. A privacy boundary applies before ranking or transport. Cloud opt-in and permission to transmit host context remain separate. Record costs and drop reasons without raw content by default.

**Search path.** Parse structured data first. Count, join, compare, group and normalize locally. For large text, stream bounded chunks with source offsets, sparse line indexes and explicit coverage. Use exact literal or grep-style regex scans for exhaustive questions. Use fuzzy ranking for discovery and spelling variants, then fetch original lines with neighboring context. Expose search, page, refine and aggregate operations with cursors bound to a source revision. Reject changed cursors. Bound regex work, memory, bytes scanned, result count and elapsed time. Report limits reached. Keep compressed repetitions reversible by reference while the source is retained.

For huge logs, inspect a bounded sample to discover patterns, then run targeted streaming scans over an approved source. Preserve late contradictions, time ranges and warnings. An incomplete search can support a positive match but cannot prove absence. Prefer ripgrep library components for searching and evaluate skim's matcher without launching a second terminal UI.

**Worker policy.** Start deterministic. Invoke an optional provider-neutral selector only when semantic filtering has measurable value. A worker may select existing record IDs and line ranges only. Validate membership and freshness. Preserve per-chunk failures and deterministic fallback. Keep concurrency configurable, starting at one on the dedicated CPU worker. Compare accuracy, unsupported assertions, bytes, time to first useful result and total latency with the worker on and off. Never send an inventory to a model to count it.

## 5. Skills and interaction

A skill manifest declares ID, aliases, intent examples, counterexamples, applicable platforms, required capabilities, input and output types, method sections, evidence requirements, freshness rules, verification criteria and failure guidance. Skills are inert guidance. Tool execution passes through policy even when a skill or MCP response recommends it.

Index compact metadata locally. Prefer explicit selection, then exact aliases and task intent, then lexical and fuzzy candidates. Check prerequisites and score separation. On ambiguity retain alternatives and ask only if the choice affects the outcome. Load the smallest relevant section. Record selection and deferral reasons. Re-evaluate after new evidence. Keep local overrides explicit and report shadowing. Evaluate against paraphrases, prior turns, typos and similar shell commands.

Use Reedline as the first editor candidate. Prototype streaming redraw, completion and independent undo before committing. Only one authoritative buffer may exist. Use revisioned edits with stable anchors and per-actor undo. Test concurrent insertions, deletion, cancellation, stale acceptance and bounded history. If the editor cannot safely expose the required operations, keep Brush and replace only the editing adapter. Study Zed's approach independently. Do not import its code without an exact license review.

Shell commands, functions and aliases retain priority. Provide explicit AI entry, slash controls and an unambiguous literal shell path. Never turn pasted text into an executed proposal. Accept stages the visible draft. Enter submits the exact reviewed revision. Preserve the Go features for explanation, guided planning, adaptation, verification, model selection, skills, status, recall and private configuration. Review config diffs separately. Check target identity and content at apply time, use exclusive creation and preserve metadata or refuse unsupported replacements.

## 6. Delivery order and gates

| Stage | Build | Exit evidence |
|---|---|---|
| 0 | Audit toolchain, pin compatible Brush crates, establish MIT files and dependency notices | clean build, license inventory for resolved features and lockfile |
| 1 | Embedded shell, builtins, startup, signals and Starship | offline PTY baseline and documented differences |
| 2 | Reviewable editor, completion, history, cancellation and rendering | one writer, zero unintended executions, no stale edits |
| 3 | Pure Praxis state, receipt validation and context sizing | replay a long task with revisions and model switches under a fixed budget |
| 4 | Evidence store, permission checks, streaming search and skill selection | exact counts and late matches on large synthetic sources with bounded memory |
| 5 | One local provider and one complete investigation | package stats from natural input, no inventory in model traffic |
| 6 | Guided plans, manual intervention, artifact verification and reviewed diffs | temp file and Python workflows verified after user edits |
| 7 | Remaining inspectors and guides, CPU selection, OpenAI-compatible, Anthropic and Gemini protocols, MCP and configured sources | parity matrix, cancellation tests, privacy tests and comparative worker measurements |
| 8 | Daily use alongside Go, config migration preview and release packaging | repeatable install and rollback, measured regressions reviewed before switching |

Keep a behavior matrix keyed to the Go reference. Record intentional replacements such as embedded execution replacing prompt markers and native foreground jobs replacing wrapper passthrough. Defer switching the login shell until ordinary interactive use is reliable. Do not require a provider, database daemon or network connection for normal commands.

## 7. Regression set from the Go session

- Package stats must return exact manager totals with installation reasons where available, no guessed utilities and zero selector calls.
- Enabled versus running services must join unit-file state to current runtime state. A preset is a policy default.
- BIOS queries must use observed DMI fields. Unknown command names require validation before suggestions.
- RAM must distinguish installed capacity, usable memory, rated speed and configured speed. Missing data stays unknown.
- GPU allocation alone does not identify a desktop renderer or a particular inference process.
- Bluetooth must distinguish kernel interface, controller, service and connected device state. Missing hardware evidence cannot establish a BIOS or kernel regression.
- A temporary file must remain locatable after creation. Script success and output correctness require separate criteria.
- Reproduce the network skill with conversation history and a 16,000-byte request cap. Require an actual inspection before a factual answer.
- Run 100-step synthetic tasks at several context limits. Assert every mandatory constraint survives, all requests fit, and prompt size stays bounded as receipts accumulate.
- Test a large log with duplicate messages, a late contradiction, a failed worker chunk, a cancelled search and a changed file. No silent loss of coverage.

## 8. Dependency decisions and first work order

Brush is the engine. Evaluate Reedline at the editing boundary, Tokio for cancellable I/O, nix for Unix operations not already owned by Brush, and ripgrep components for retrieval. Add winnow-args only for an actual argument grammar need. Prefer bounded regular expressions for user-supplied searches. Keep advanced backtracking optional. Audit the exact resolved dependency graph, feature flags, build dependencies and notices. Project MIT licensing does not relicense third-party code.

Upstream starting points — [Brush](https://github.com/reubeno/brush), [brush-core](https://docs.rs/brush-core/), [Reedline](https://github.com/nushell/reedline), [ripgrep](https://github.com/BurntSushi/ripgrep), [skim](https://github.com/skim-rs/skim), [Tokio](https://github.com/tokio-rs/tokio), [nix](https://github.com/nix-rust/nix), [winnow-args](https://github.com/lu-zero/winnow-args), [fancy-regex](https://github.com/fancy-regex/fancy-regex).

First work order — make a clean interactive prompt run two commands in the same embedded shell, preserve status through Starship, handle Ctrl+C and return the terminal intact. No inference in this milestone. Once green, exercise the editor with a scripted asynchronous proposal before introducing a live model.
