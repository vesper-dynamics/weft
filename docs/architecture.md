# Architecture

Read the [invariant and test map](invariants.md) when investigating a failure. The [decision records](decisions/README.md) explain why a boundary exists. Use the [local topic catalog](development.md#find-a-small-change) to limit the first source read.

## Workspace dependencies

Arrows show direct dependencies between packages. The shell binary is named `weft`. The separate root library preserves the original `weft::buffer` and `weft::praxis` imports.

```mermaid
flowchart TD
    Shell["weft-shell (optional feature: ai)"] --> Agent["bd-agent"]
    Shell --> Provider["bd-provider"]
    Shell --> Core["weft"]
    Shell --> Editor["bd-editor"]
    Shell --> UI["bd-ui"]
    Agent --> Provider
    Agent --> Context
    Provider --> Context
    Shell --> Terminal["bd-terminal"]
    UI --> Theme["bd-theme"]
    UI --> Search["bd-search"]
    Editor --> Search
    Context --> Search
    Context --> Praxis
    Core --> Editor
    Core --> Praxis["bd-praxis"]
    Core --> Context["bd-context"]
```

| Package | Owns | Boundary |
| --- | --- | --- |
| [bd-context](../../bd-context/src/lib.rs) | Retrieval, guides, relevance, masking, structured reduction and request assembly | Operates on supplied values. No filesystem, task mutation or model transport. |
| [bd-search](../../bd-search/AGENTS.md) | Bounded query grammar, ranking, similarity, highlights | Receives borrowed text. The caller owns the source. |
| [bd-ui](../../bd-ui/AGENTS.md) | Filtered lists, palettes, Ratatui buffers and row encoding | Has no terminal backend or input loop. |
| [bd-editor](../../bd-editor/README.md) | CRDT, keys, history and layout | No Brush, tasks, providers, terminal lease or persistence. |
| [bd-praxis](../../bd-praxis/src/lib.rs) | Steps, revisions, receipts and verification | In-memory ledger with Serde. No editor, executor or wire format assembly. |
| [weft](../src/lib.rs) | Stable re-exports of editor, task and context APIs | Synchronous library over the editor, ledger and search. Callers supply data and limits. |
| [bd-provider](../../bd-provider/AGENTS.md) | Loopback HTTP, explicit-text HTTPS, SSE/tool-call decoding, `/v1/models`, profiles and tracing | Accepts only typed packets from `weft::context`. No Brush, editor, UI or host observers. Praxis types are transitive via context. |
| [bd-agent](../../bd-agent/AGENTS.md) | Model orchestration, tool loop, workspace tools, reviewed patches, prompts, reply validation and worker | Talks to the shell strictly through `Host`. No Brush, UI or terminal lease. |
| [weft-shell](../shell/src/main.rs) | Brush, terminal, local observations, Markdown/progress UI and startup | Composition point. Optional `ai` feature (default on); `--no-default-features` builds a standalone AI-free shell. |

[Workspace checks](../scripts/architecture.py) inspect Cargo metadata for direct package dependencies, including target-specific, optional, build and test dependencies. They validate inheritance of the shared policy in each manifest. Cargo’s normal dependency graph must include both AI crates in the default build and neither in standalone. The provider test hook is excluded from both production graphs. Review actual effects separately. The standard library alone can perform I/O.

## Terminal ownership

Brush owns Bash-mode parsing and execution, variables, aliases, functions, completions, process groups, prompt evaluation and exit status. The custom input backend acquires raw terminal mode only between commands. Dropping the terminal lease restores the previous modes before a program runs. The noninteractive paths never dispatch editor controls.

The [resize watcher](../shell/src/terminal/wait.rs) wakes the input loop through a separate descriptor. It never consumes terminal bytes. If the watcher fails, the editor checks dimensions on the 120 ms idle tick and stops polling the failed descriptor. The host updates terminal dimensions and [polls Brush jobs](../shell/src/editor/jobs.rs) at the prompt. The bounded editor queue owns a notice until the live frame can print it. TERM or HUP can drop the interactive future and release its modes.

The native prompt and Tab completion share [bounded Git metadata reads](../shell/src/git.rs). The native job count refreshes when Brush reports completion. Weft redraws an already evaluated shell prompt, measures grapheme cell widths and emits synchronized frames. Model prose passes through a terminal control filter. Only explicit editor input can return a program to Brush. No child output is captured by the assistant. A slash control is an editor operation, never a shell builtin.

When TERM or HUP reaches Weft during a foreground job, the host keeps the interactive future parked while it checks tty ownership, forwards the signal to a verified child group and briefly waits for cleanup. [Decision 0025](decisions/0025-foreground-shutdown.md) defines the boundary with normal Brush job control.

F2 and exact [panel controls](interfaces.md) suspend ordinary editing. The [F2 adapter](../shell/src/editor/palette.rs) applies mode and privacy changes to both parked and active drafts. The [shell bridge](../shell/src/editor/workbench.rs) keeps the original line alive and owns one input loop. Each level keeps its own filter and focus. Ctrl+R uses the same [inline renderer](../shell/src/display/inline.rs) with an [editor-owned snapshot and query](../../bd-editor/src/search.rs). Ratatui builds in-memory cells. The prompt lease presents a native image in direct Kwi, a retained viewport with the foreground panel in a verified tmux pane, or a draft row with the panel on an alternate display. See [decision 0024](decisions/0024-background.md). Model requests consume their own typeahead and never open a panel.

The [submission adapter](../shell/src/editor/submission.rs) owns the private constructor for `SubmittedLine` and the interactive `ReadResult::Input` return. A staged step may be edited. Only submission of a nonblank, syntactically valid line binds that text to a [plan](../shell/src/control/plan.rs) awaiting a status. At the next prompt, the host consumes the association once, before rendering the receipt. Interruption before submission cancels staging. A model proposal can coexist with a staged step and has no way to supply its exit status.

## Interactive startup

[Invocation parsing](../shell/src/invocation.rs) separates shell arguments from [interactive settings](../shell/src/startup.rs). Only a terminal session opens profiles or diagnostics. The [history selector](../shell/src/editor/recall.rs) waits until the first prompt to see the environment left by startup files. [JSONL exchange](../shell/src/editor/storage/jsonl.rs) handles incremental reads, locking and replacement on a blocking worker. The editor receives the validated batch after the file lock is released.

Weft passes the selected startup path to Brush. `--bashrc`, `--rcfile FILE` and `--init-file FILE` use the native `source` and `.` builtins. Startup files execute as written. Plugin selection belongs in user configuration.

## Editor boundaries

The independent [editor crate](../../bd-editor/README.md) accepts physical `Key` events. `Editor` holds session preferences, recall and a local register. `Line` holds the current draft, alternatives, selection and transient search or completion state. During a Ctrl+G revision the host parks the command and directs typing to an isolated instruction line. Cancelling restores the command with its cursor and selection.

F1 returns `Intent::Help` before the controller touches an overlay or the draft. The host opens the shortcut panel and returns to the parked line. Submitted `/help` topics follow the ordinary slash control lifecycle. The command index, menu candidates and diagnostic verb allowlist share a single directory. Help only displays examples and never feeds them back to the editor.

For other input the controller resolves overlays, reserved chords, configured actions and modal keys in that order. Only an explicit Enter outside a consuming overlay yields `Intent::Submit`. The Brush adapter distinguishes instructions, Weft controls, incomplete programs and shell submissions. The adapter also owns validation, clipboard processes, temporary files, terminal modes and optional private history. Nothing in the editor crate opens a file, launches a command or calls a model.

Rendering, pointer mapping and cursor placement share the same grapheme layout. A suffix has to fit completely before Right can accept it. The prompt owner drains a bounded external message queue, sanitizes the text, prints it above the draft and redraws. This queue is for cooperating producers. Weft does not intercept arbitrary background process output.

An active Atuin session can seed a single bounded host snapshot. History stays stable during editing. The host pairs a human command with its original working directory and the next shell status. Optional JSONL and SQLite adapters synchronize at prompt boundaries. See [history policy](editor.md#search-and-history) for limits and failure handling.

## Editable proposals

The per-command replicated growable array stores immutable replacement and visibility events. Each actor has one writer. A Lamport counter and actor identity order concurrent changes. Tombstones remain anchors for descendants. Local splices update the visible text directly. Undo, redo and replica merge replay the event set iteratively. Replica union is for forks of the same draft.

The editor owns the authoritative draft. A response must match the original draft identity and revision before staging. A selection request contains the selected bytes and instruction. The host checks the full reassembled command locally. The immutable preview and the staged replacement share the exact same range and text. This policy is stricter than CRDT convergence. A stale command could be meaningful yet wrong at a new prompt. Neither the model nor the merge algorithm gets to resolve that ambiguity. Ctrl+X inserts an assistant edit, then a human decides whether to submit. The implementation supports local actors only.

One draft admits 8,192 events, 65,536 total inserted scalars and 262,144 deletion references. A single bracketed paste has a separate 64 KiB byte limit. Over-limit operations fail as a unit.

Only a single textual completion can propose changes. The stream decoder requires a normal stop and a completion marker. It rejects competing choices, calls, refusals and late content, while allowing separate usage metadata. Edit and plan envelopes are decoded directly into strict types so duplicate keys cannot overwrite earlier fields. Model responses may propose up to twelve steps. The task ledger has a separate limit for manual and revised workflows.

## Provider boundaries

The invocation owns permission for external requests. The active provider determines which request builder may run. Local questions can gather observations. The [external path](providers.md#what-leaves-the-editor) accepts only the current explicit arguments of four controls. It builds a fresh packet without a task, subject, observations or worker. The HTTPS transport checks the inner request shape again before loading a credential. A cancelled request drops the socket or kills its curl child. Both paths share the byte ceiling, deadline, decoder, terminal filter, Brush validation and manual staging boundary.

## Praxis and context

[Praxis](praxis.md) defines the [operation cycle](praxis.md#3-universal-operation-cycle) and [foundational invariants](praxis.md#8-foundational-invariants). Rust Weft separates the state used in that cycle into three lifetimes.

| Lifetime | Owner | State |
|---|---|---|
| Shell session | Brush and editor | Runtime, draft, up to 50,000 recalled shell commands and one short guided subject and the last /find locations |
| Task | `../bd-praxis/src/lib.rs` | Goal, rules, findings, steps, execution receipts and verification |
| Operation | `../bd-context/src/context.rs` | One question, applicable guide, current observations and bounded task projection |

Plan proposals are validated completely before replacement. Only the focused step can be staged. On the next prompt, Weft associates the shell status with the actual edited submission, retains the intended step separately and automatically evaluates any declarative read-only check (`dir`, `cwd`, `file`, `file_contains`, `env_set`) on exit 0. A non-zero exit or failed check stays focused. A passing check confirms the receipt and advances the cursor; an `exit_zero` step advances while recording `exit-0 only` without pretending to be verified. A skipped step leaves an unresolved criterion. Once every current step finishes, all verified receipts produce `Verified` and mixed/exit-0 receipts produce `Completed`. After showing the verdict, the interactive host releases the active task, receipts and revision history. Reopening a step invalidates following proof without undoing shell effects.

The previous pending suffix and its active failure are retained for one revision. Undo replaces only that suffix. Any plan execution, skip, append or reopen invalidates this option. Ordinary shell effects cannot be undone. Adding a constraint leaves an active failure visible. A failed adaptation never mutates the plan.

The context preview uses the same instructions, guide selection and serialization budget as adaptation. It formats the actual bounded packet for the terminal, without a provider request, discovery or an inspector. It displays user text locally, including submitted commands. A disabled session uses default limits. Preview is informational and recalculates on each invocation.

A local file check reads up to 64 KiB of UTF-8 and allows one final newline. A directory check inspects metadata without listing the directory. Both checks refuse a symlink as the final component. Intermediate components use normal filesystem resolution. An explicit receipt number can select an earlier successful step. Superseded or failed executions remain readable but cannot take new filesystem checks. Only the most recent check outcome on each receipt is retained. A directory variable must be named explicitly and resolve to an absolute path. The check performs no command substitution and records only the comparison outcome. Matching file contents alone cannot validate an entire step. A later failed comparison reopens a confirmation.

[Decision 0011](decisions/0011-context-hygiene.md) covers the shared cleaning boundary. The host can render local answers before creating a request. For transmission the library removes terminal sequences and hidden controls, masks selected credentials only in automatic observations and compacts oversized host inventory objects with coverage metadata.

The packet builder reserves output tokens and 256 framing tokens, then limits JSON bytes to the smaller of the configured byte ceiling and remaining token budget. One input token per byte is a conservative budgeting heuristic. The server's tokenizer and template determine actual usage. Every candidate is measured after serialization including JSON escaping. Mandatory context that cannot fit stops the call. The default primary ceiling is 16,000 bytes.

Revision requests include the task focus, goal, all constraints, last four findings, most recent execution and up to six earlier receipts if they fit. A previous guided subject can be dropped under pressure. The assistant never sends the full conversation or shell history. Task and question state are independent and live only in memory.

### Local questions

[Decision 0016](decisions/0016-local-context.md) covers context budgeting. [Decision 0019](decisions/0019-guided-questions.md) covers preselected evidence and final answer rendering. The [agent](../../bd-agent/src/chat.rs) asks for fresh evidence through the host. A question can influence selection within an existing inspector. It cannot choose arguments to `ps` or `journalctl`. The [selector](../../bd-context/src/select.rs) matches bounded word sets, keeps complete exchange pairs, and chooses original records with explicit loss markers. The [chat builder](../../bd-context/src/context/chat.rs) measures the serialized request on every round. A narrow tool set can shrink to a subset with an inspector or relevant workspace tool, then to a tool-free answer. The fallback cannot add capabilities. Calls to unadvertised tools fail before dispatch.

`/ask @task` requests a fresh projection of the active plan for this exchange only. The projection carries the goal, constraints, current intended step, counts of verified and exit-only steps, earlier unresolved step numbers grouped by status, latest attempt metadata and up to two findings. A failed attempt can be current. A superseded attempt cannot prove the current step. The ledger retains command submissions and full receipt history. Only explicit `/adapt` uses the revision packet described above.

## Host observations

The [guide catalog](skills.md) separates short completion labels from compiled, per-task instructions. The host sends at most one procedure in the primary request. Plan previews and actual revisions share the same selection logic.

Guide text is inert. Whole-term scoring selects a unique guide. Explicit selection with `@ID` or `@skill:ID` wins. Fuzzy discovery is for the user. An inspector is a fixed function with fixed executable paths and arguments. No provider can expand that set.

- Packages use manager totals. On Arch, explicit installation names must form a consistent subset of the inventory. Package names stay local. Installation reasons do not establish orphan status.
- Processes use separate, concurrent top-ten samples of lifetime CPU percentage and resident KiB. Each reads PID and process name without command arguments.
- Hardware reports kernel memory in GiB and SMBIOS capacity, reported speed and configured MT/s separately. PCI identity uses the bus address. A device listing cannot identify which process is using a GPU.
- Bluetooth separates the kernel class, HCI names, radio blocks, service state, BlueZ controller count and default controller connections. BlueZ queries require an observed active service. Missing data is unknown.
- See [inventory answers](skills.md#inventory-answers) for joystick classification, temperature channels, boot timing, mount paths and inference process visibility.
- USB counts visible sysfs devices including root hubs, excluding interfaces. Unreadable devices and clipped listings are reported. Serial numbers are omitted.
- [Direct diagnostics](decisions/0020-local-diagnostics.md) require a complete question match, inspector registration and a separate host projection. The [measurement collector](../shell/src/measure.rs) reads one sample before loopback inference. The process snapshot excludes command arguments. Boot counts query priorities alone. The [note policy](decisions/0022-diagnostic-notes.md) permits one local selection. The same readings are available offline with `/inspect measure`.
- Boot warnings use the latest 40 visible current-boot entries at priority 0–4. A 41st entry flags older results. The inspector groups exact message and severity pairs and shows up to 12 groups. Messages may contain private data.
- Service enablement and observed runtime state come from separate queries. Missing units are unknown.

An inspection has a five-second outer deadline and a 1 MiB limit per utility. Long observations are marked partial. A failed or partial query cannot prove absence. Prefer `/inspect` over `/ask` for private material.

## Retrieval and selection

A scan streams one regular file, checking device, inode, length, modification time and change time before and after. That check cannot detect all concurrent rewrites. The default scan stops at 1 GiB or three seconds. These are cooperative limits checked between reads. Cancellation closes a token checked on buffer refill. Physical records above 64 KiB, invalid UTF-8 and NUL records count as skipped. A page holds at most 16 excerpts.

Literal and regex searches retain the first and last eight matches. Fuzzy search ranks ordered subsequences by start position and gaps with ASCII case folding. [Filter mode](search.md) uses the same compiled expression as panels and recall. Research uses up to twelve objective terms to rank interior matches while preserving boundary samples. Exact objective matches take priority over approximate cues. Repeated complete records can share a retained sample and count. Clipped records stay independent. This can reduce the candidate page enough to bypass worker selection. A total match count covers only the scanned, decodable records from the requested line. A model sees a sample even when the scan was complete.

The last local /find retains the absolute path, a metadata snapshot and up to sixteen source coordinates in memory. It retains no source text or open handle. /around reopens the source with the same final-component restrictions and compares metadata on both sides of a positional read. The largest window is 17 × 65,536 + 1 bytes. Partial records are discarded with a coverage warning. Oversized and binary neighbors receive placeholders. The original match position anchors long lines. Another /find or /forget clears earlier coordinates. Neither /ask nor /research imports those coordinates or neighbors.

The optional evidence worker receives candidates and a question. Explicit file research uses the worker only with more than eight retained candidates. Journal selection requires session permission and more than four groups. Numbered journal rows preserve source boundaries even when a message contains newlines. The most severe and frequent groups remain independently visible. A synthetic probe uses no user data. Only unique line numbers found in the page can be accepted. An invalid, insufficient or unavailable response falls back to local ranking. Independently retained boundary examples prevent the worker from removing all context. The primary can still draw a wrong inference. Check critical observations locally.
