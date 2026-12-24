# Earlier Weft checkpoints

These entries describe their original builds. Read [the current checkpoint](HANDOFF.md) for the latest verification and priorities.

## Earlier 0.4.0 verification recorded at `1e709de`

- With Rust 1.100.1 and a primed offline cache, `WEFT_TEST_STRESS=1 WEFT_TEST_SUSPEND=1 ./scripts/check` passed formatting, all-target checking, Clippy (both default features and `weft-shell --no-default-features`), Rustdoc, dependency policy, notices, topic validation and contributor-tool regressions. The lockfile resolves `glob` 0.3.3 for the transitive `wild` package from the available cache. This dependency is outside the Linux build graph.
- Debug and release each passed 173 standard Rust tests including doctests across all 8 crates (including 17 standalone `bd-provider` tests, 9 standalone `bd-agent` tests, 38 `bd-editor` tests and `external_packet_contains_only_explicit_text`), 60 matching Bash comparisons and two exact known-difference checks, all PTY suites (stress and suspend), startup, editor (including `shell_experience` covering `/editor persist`, `Alt+Q`, prefix `Up`, `Alt+J`, `Alt+K` snippets, contextual `git` completion and `/editor prompt native`), Atuin, help, workspace UI, trace, providers (including XDG auto-config and `--clean`), no-model inspection, scripted provider replay, model-first `/ask` tools (`inspect_host`, `read_file`, `/fix`, `propose_command`, `propose_patch` + `/apply`, session memory, `/forget`) and asciinema recording tests. The ignored `./weft` matches `target/release/weft`.
- Standalone AI-free builds (`-p weft-shell --no-default-features`) passed Clippy (`-D warnings`), verified zero `bd-provider` or `bd-agent` normal dependencies in `cargo tree`, passed 44 tests (36 unit + 8 CLI) in both debug and release, and passed Bash compatibility (60 matching + 2 known differences), editor, help, Atuin and a live PTY smoke check (`CMD · offline`, `/status`, `/ask`, `/inspect`, `/plan local` + `Ctrl+X`).
- In the [20,001-line test](../bd-context/src/ranking.rs) research retained both ends and the unique incident on line 12,001 in three samples. The previous 0.4.0 [release benchmark](../bd-search/benches/filter.rs) matched 3,226 of 100,000 synthetic rows in 2.27 ms for `bltth rst` and 19.68 ms for `~80 bluetoth` (not re-run after these changes, which did not modify `bd-search`).
- [Scripted replay](scripts/replay-test.py) checked a multiline command and quoted heredoc, verified exact file content after submission, declarative step verification and auto-retirement, and rejected a reasoning-only plan and malformed retry before accepting a complete proposal without executing it. A synthetic credential was masked in both worker and primary packets. [Follow-up tests](scripts/followup-test.py) verified multi-tool `/ask` (`cpu` + `memory`), bounded session memory, zero-inspection restraint on unrelated questions, `propose_command` staging via Ctrl+X without auto-execution, and `/forget`. The [recording test](scripts/record-test.py) used asciinema with a synthetic worker and primary. Request bodies matched the trace. The cast showed Thinking and the visible exchange without separate reasoning text.
- Automated suites used isolated homes and synthetic fixtures. Separate live-model tool calling (e.g. Ollama / llama.cpp OpenAI `tool_calls` streaming), live Ghostty split OSC 7 inheritance, and live multi-step declarative plan checks still require a workstation run against a real local model server.
- PTYs covered rapid resizing during a multiline draft, job completion while typing, both stopped-job exit paths, and terminal restoration for TERM and HUP at the prompt and in a panel. A missing bracketed-paste terminator no longer blocks TERM cleanup. The noninteractive invocation tests used no personal startup files.
- The 0.3.1 libghostty-vt check covered multiple widths and draft restoration. No physical desktop or multiplexer was exercised for this release. Extreme reflow and independent writers can still displace panel rows.

## Engineering checkpoint after 0.2.4

That executable reported `0.2.4`. This was an internal refactor. For the current workflow start with [development](docs/development.md) and [the invariant map](docs/invariants.md).

- [Four packages](docs/decisions/0007-workspace.md) isolate the task ledger and the editor. Existing `weft::praxis` and `weft::buffer` imports work. All public library APIs require documentation. Dependency direction and shared Cargo policy have offline checks.
- The [submission adapter](shell/src/editor/submission.rs) binds edited text to a staged plan only on submission. The host consumes its status once. Local observations, explicit external requests and packet construction have independent entry points.
- `python3 scripts/context.py --find receipt` locates relevant code. `python3 scripts/context.py handoff --source` prints one bounded topic. The index covers 91 source modules in 52 topics, including 25 editor topics. The largest rendered topic was 15,311 bytes.
- The [new performance probes](docs/testing.md#performance-probes) ran offline. In the 100-receipt fixture the current and six prior attempts occupied a 2,034-byte request under a 2,400-byte limit. This measures one synthetic envelope. Real token usage depends on the provider.

### Verification boundary

- Rust 1.100.1 was available through the matching Rustup stable alias. With a primed offline cache, `WEFT_TEST_STRESS=1 WEFT_TEST_SUSPEND=1 ./scripts/check` passed formatting, all-target type checks, Clippy, Rustdoc, dependency notices, topic validation and contributor-tool regressions.
- Debug and optimized builds each passed 114 standard Rust tests including doctests, 26 Bash comparisons, all standard PTY suites and the separately invoked provider replay and loopback TLS test. Coverage included 768 MiB stress, foreground recovery, job suspension, synthetic Starship startup, disposable Atuin and SQLite history and private-mode checks. The ignored `./weft` matched `target/release/weft` after `./scripts/build --release`.
- The API and package checks ran with Cargo. Rust-analyzer was unavailable here. No personal startup files, live model requests, desktop input devices or hosted accounts were used. A PTY or a test-only peer cannot establish those results.

## 0.2.4 · History, inventory answers and provider privacy

- The [editor](docs/editor.md#search-and-history) shares one recall list across arrows, suggestions and Ctrl+R. Search puts the best match at the bottom, clamps both edges and scrolls only when necessary. An active Atuin session can seed one host snapshot. Private startup, explicit JSONL or SQLite and `"atuin": false` skip import. A disposable startup ran the installed Atuin Bash integration, recalled earlier commands and verified the hook wrote a new command once. No personal history or startup files were used.
- The debug log, model trace and terminal recording exposed two output cutoffs on USB inventory, an ambiguous temperature request, missing routes and a root-only partition observation. [Inventory answers](docs/skills.md#inventory-answers) cover nine recorded requests including the repeat. The PTY test confirms the selected observers and zero primary and worker bytes, including when an observation is unavailable. There are 31 guides. Passive process and listener evidence cannot prove model residency.
- [Providers and privacy](docs/providers.md) covers `/configure`, the `--offline` lock, explicit `--allow-cloud` and the external text-only path. HTTPS supports streaming Chat Completions with an optional launch environment key name. The worker stays local. The profile writer publishes a new private file. See `/help configure` and [the sample](examples/providers.json). Verified plans clear automatically after displaying the verdict. Matching filesystem checks alone still require confirmation.
- Debug and release each passed 109 standard Rust tests including the editor doctest, plus the independently driven provider replay and TLS fixture. The actual curl helper streamed from a disposable HTTPS server on loopback using test-only CA trust and a synthetic token. The provider PTY checked five external packets and blocked implicit context. The 26 Bash comparisons, all standard PTY checks, 768 MiB stress, offline suspension, jobs and foreground recovery passed on both builds. Formatting, Clippy, Rustdoc, 22 bounded editor slices and dependency notices passed. The local executable matches the release build.
- No live model requests were made. The two example ports refused connections here. Netlink access for socket inspection was restricted. Physical terminal keys, personal plugins, actual hardware coverage and hosted model behavior still require workstation evidence. The release is a development build for testing as a child shell.

## 0.2.3 · Investigation diagnostics and task guides

- `--debug` remains metadata only. Separate `--trace` captures model payloads, stream timing and interrupted calls. Both files are exclusive and bounded. See [debugging](docs/debugging.md) before sharing anything.
- A disposable shell recorded with external asciinema 3.2.1 produced a v3 cast with output events and matching JSONL records. Scripted provider replay verified both roles, cancellation, selection privacy, private mode and failed transport. No personal startup, live model or user recording was used.
- [Task guides](docs/skills.md) include 27 independent methods, 21 with local observations. Explicit planning guide selection carries through revisions. Tab completes guide names. Empty `/ask` opens a question. A graphics usage follow-up refreshes the observation. Local RAM, VRAM and journal counts preserve the distinction between observed totals and limited samples.
- Both debug and optimized builds passed 101 Rust tests each, the separately driven provider replay, 26 Bash comparisons and the standard terminal suites with stress enabled. The release copy matched the optimized executable. Physical terminal keys and live hardware results still need workstation coverage.
- Current limits include a guidance-only inference skill, editor recall independent of Atuin, and bounded current-boot journal scope. There is no external skill execution or runtime guide discovery.

## 0.2.2 · Native startup, interactive help and explicit model choice

- Removed the startup override introduced in 0.2.1. All startup files run under the standard Brush builtins. User configuration owns plugin selection.
- Synthetic startup tests passed with nested source calls, positional arguments, status, symlinks, aliases, functions and Starship. No personal startup files were executed.
- Interactive `/help` groups each control once. Use `/help plan`, `/help keys` or `/help undo`. Tab completes topics. F1 prints the current shortcut guide without retiring a draft, menu, search or staged command. The `help`, `help-keys` and `help-topics` source bundles take the editor map to 21 areas.
- Removed the built-in primary model name. Use `/model NAME`, `WEFT_MODEL` or `--config FILE`. The existing `examples/local.json` contains the primary and worker example. The no-model PTY confirmed zero request bytes, a direct system answer and recovery of an edited draft before selecting a model.
- Debug and optimized builds each passed 94 Rust tests, the separately driven replay, 26 Bash comparisons and all standard PTY suites with stress enabled. Help checks cover widths from 16 to 132 columns, live key remapping in the renderer and F1 during editing, selection, search and review. The optimized local executable matched the release build. Physical F1 delivery, suspension, private startup files and live model requests were outside this run.

## 0.2.0 · Weft editor

Start the local release with `./weft --offline --editor examples/editor.json`. Use `/editor` to inspect or change session preferences. The [editor guide](docs/editor.md) covers keys, optional terminal features, history policy and a selection walkthrough. The [editor engineering guide](../bd-editor/AGENTS.md) maps small changes to focused tests. Run `python3 scripts/editor-context.py` for 18 work areas. Request any one with `--source` for at most 16 KiB of current source including the check command.

- The MIT `bd-editor` crate owns the CRDT, grapheme-safe drafts, scoped proposals, saved alternatives, completion menus, recall, keymaps, renderer geometry and a bounded message queue. The shell host owns Brush, inference, storage and terminal I/O. The old public `weft::buffer` import remains valid.
- Ctrl+G sends only the selection and instruction when there is a selection. Brush parses the reassembled program locally. Stage with Ctrl+X, submit with a separate Enter, undo an assistant edit with Ctrl+O. A new prompt or changed revision expires an offer. A scripted provider checked both the request contents and the combined parse.
- Emacs, Vi and Helix are practical shell subsets. Mouse tracking, enhanced keyboard input, OSC 133, transient prompts, auto pairs and persistent history are opt-in. JSONL and SQLite support concurrent sessions. A history failure keeps the shell usable. The SQLite backend uses an optional system CLI.
- Both debug and optimized PTY suites passed with synthetic homes, Starship and the 768 MiB stress case. Tests include selecting a command in a second session, private mode, invalid profiles, rejecting unrelated databases, Kitty key decoding, mouse report cancellation and handing a cooked terminal to a synthetic external editor.
- The separate optimized suspension probe timed out after Ctrl+Z. A clean build of the pre-editor commit `dcbf8f7` reproduced the same timeout here. An independent Unix socket pair send returned EPERM. Keep suspension and foreground recovery on the workstation checklist. Real desktop clipboard helpers, actual mouse and keyboard protocols, the private Bash startup file and live model calls were not verified on this build.

## 0.1.2

- The scripted PTY test exercises actual request framing and response streaming without a listener. The selected synthetic example used fewer primary bytes than local fallback. Its fixtures cannot establish live accuracy or total cost. The sequence also exercises a human-edited receipt through a revision and rejects an invalid later step without replacing the plan.

- An ambiguous response can no longer replace an edit or plan via duplicate JSON fields, multiple choices or text after stop. Usage-only stream metadata remains accepted. Debug checks and the PTY replay passed.

- Explicit /verify #ID dir $WORK and /verify #ID file PATH TEXT can target a current successful receipt after the cursor has advanced. The disposable PTY checks real directory discovery, quoted paths, symlink refusal, stale IDs and late contradictions. No implicit variable scan, automatic attestation or foreground capture.

- /plan context previews an adaptation locally. Scripted PTY diagnostics matched the predicted wire size and showed zero requests for the preview. /plan diff and /plan undo operate on one previous pending suffix. Tests cover restoring an active failure, invalidating undo on any new execution, retaining human decisions and rejecting malformed revisions atomically.

- /around reads neighboring records at a displayed /find hit without rescanning the prefix. The terminal test retrieves line 50,002 after changing directories, rejects a same-size replacement and clears coordinates on /forget or a new search.

## 0.1.1 feedback pass

- Keep Starship in charge of the prompt. A right-aligned mode label shrinks with the remaining cells. The waiting row rotates every 100 ms and retires before the first visible response. A completion frame must never be mistaken for an animation tick in the PTY harness.
- Both missed system questions now route to local facts. The Bluetooth status path distinguishes unknowns from zero. Journal answers show measured severity counts before inference and use a smaller selection. A model output limit is recorded independently of a request budget failure.
- Worker selection originally applied only to explicit file research. The new /worker test exercises a single synthetic selection on the worker alone. Journal groups are eligible only after /worker journal on for the current session. No profile changes or idle warm-up.
- Bare /attest lists outstanding receipt IDs. Numeric and hash-prefixed IDs work. Ambiguous observations never confirm a receipt.

## Workspace verification across releases

- One Cargo workspace and lockfile. Formatting, Clippy with warnings denied, Rustdoc with warnings denied and 89 tests including the editor doctest passed in both debug and optimized test builds. Each build also passed the separately driven scripted terminal test which is ignored by the ordinary Rust test runner. Dependency inventory covers 198 Linux resolution packages. See [notices](THIRD_PARTY_NOTICES.txt).
- The command, script and stdin comparisons matched GNU Bash 5.3.20 in all 26 synthetic cases. No plugin compatibility is implied.
- Debug and local release PTYs passed the embedded shell, alias, prompt status, Starship, interrupts, pipeline, continuation, Unicode-aware editing helpers, completion, history, paste, proposal failure and privacy cases. The sparse-file stress test kept typeahead available for review and recovered after cancellation.
- A five-step manual plan used a disposable directory, reopened a skipped step, edited a command, caught a content mismatch, built a Python venv without pip and checked the output of a script. Every confirmation came from the test driver. The model never ran a command.
- A synthetic 100-operation test switches among three model profiles and checks serialized size, constraints, the latest execution and receipt omissions. Research retained a targeted error on line 12,001 of 20,001 matches without a worker.
- An independent local package count agreed with the natural-language stats route while the model endpoint was unavailable. Real memory, firmware, network, graphics, USB, Bluetooth and current-boot observations were exercised. The Bluetooth class was absent in this environment. Service state was unavailable. Neither observation establishes a cause.
- After the feedback pass, debug and release inspection replays passed with both endpoint budgets deliberately exhausted. The synthetic probe reached the blocked connection path when run with a real profile. Local tests cover reference validation, default journal isolation, small groups, budget failure, partial provider output and terminal cleanup. Live spinner appearance and worker behavior on this build remain workstation checks.

## Reported from the workstation

A workstation run exercised an earlier debug build before the standalone synthetic probe was added. Suspension and foreground recovery, worker reference selection, the primary NX-274 answer and a structured plan without execution all passed. Earlier workspace runs blocked socket sends. The 0.2.4 workspace also passed the suspension case and a local TLS exchange. Neither establishes a live model pass.
