# Terminal response isolation · 0.5.0-dev

The interactive decoder drains unsupported OSC/DCS/SOS/PM/APC control strings through their terminator without admitting payload bytes to the draft or submission path. It retains no payload and yields to shutdown, including incomplete responses. Synthetic controlling-PTY tests passed split OSC, DCS, clean subsequent input and SIGTERM restoration while an incomplete control string is pending. The full debug check passed, including default/standalone Rust suites, 60 Bash comparisons, PTY ownership and isolated tmux. The bounded context index now includes bd-agent's reviewed target-identity module in the separate patch-target topic. No real shell histories were accessed.

# Release archive privacy · 0.5.0-dev

The release build remaps local compiler source paths. The package check rejected the previous binaries and passed for both rebuilt Linux x86_64 archives. `./scripts/check --release` passed, including the standalone and default shell suites.

# Document navigation · 0.5.0-dev

`python3 scripts/context.py document-keys` locates the new bd-editor bindings used by Synweft. Weft shell key handling is unchanged. The index check, both focused bindings tests and the development suite passed in the Baby Dragon aggregate.

# Prompt and settings · 0.5.0-dev

- [Configuration](docs/interfaces.md#edit-and-save-settings) shows the file and session effects before acceptance. Ctrl+S applies all changes without saving. Either save creates one private profile and applies everything. A PTY changed provider reasoning, refused an existing editor path without applying the change, then saved a new editor file, verified its scope and observed the provider change.
- Reproduced a mixed completion list submitting `examples/` on Enter. Every open menu now consumes Enter to choose. A unique inline match keeps normal submission. The [PTY](scripts/editor-test.py) edits a selected path into an explicit `cd`. The first release run caught an old help test submitting on the selection key. The updated test chooses and then submits in all profiles.
- Reproduced a split status in libghostty-vt while shrinking History from 92 to 85 columns. Direct native overlays now park the prompt without the status. [Replay](scripts/graphics-test.py) verifies the styled grid through shrink and grow, one placement, unchanged caret and scrollback count, and the original badge after dismissal.
- [Request progress](shell/src/progress.rs) shares frames with bd-ui. The host waits 150 ms before drawing. `WEFT_SPINNER=static` keeps a stationary marker and updates seconds once per second. `WEFT_SPINNER=ascii` selects strokes. `NO_COLOR` removes the accent. Scripted replay checked a single static update during a 520 ms wait, streaming and cancellation.

The [notice generator](scripts/notices.py) includes bd-ui’s MIT text and spinner credits alongside registry packages. Both release builds passed `./scripts/package --check`, including notice comparison and checksums. The gallery adds styles without changing Weft’s request display.

## Verification

`./scripts/check --release` passed with both optional VT readers and both archive checksums. The extended profile save case also passed separately in debug and release. Standalone passed its offline UI suite. The synthetic recording and offline and standalone bdprocess and bdshowcase handoffs passed. No real model, remote shell, physical Kwi window or independent installation was exercised in this pass.

During a repeat run, `closed_resize_watcher_falls_back_to_stdin` intermittently observed readable input first. A duplicated socket descriptor can delay EOF after close. The fixture now shuts down the socket before polling. The focused test and full release rerun passed. The production wake path is unchanged.

On the workstation, drag the right edge across the label while History or Configuration has focus. Try nested F2, cancel and check the draft and caret. Check the live prompt at a narrow width too. Terminal reflow of the draft itself, concurrent writers and font coverage remain environment dependent.

## Earlier checkpoint · 2026-12-18

**Development only.** See [display policy](docs/decisions/0024-background.md) and [reproduction steps](docs/testing.md#transient-displays). A direct Kwi session keeps the primary screen under one native placement. A verified tmux pane supplies a bounded local snapshot. Other connections retain the DEC 1049 fallback. `WEFT_OVERLAY=text` disables images and pane capture. Only the active page receives input. Job notices wait for dismissal.

## Linux verification

- Before changes the five previously failing signal and stopped-job cases passed along with the other nine PTY cases in both debug and release with `WEFT_TEST_SUSPEND=1`. The environment now permits Unix and loopback sockets. Deleting either a temporary launch directory or a later working directory did not reproduce the reported exit error. Explicit exit preserved status 19 and Ctrl+D returned 0. Keep [the ownership test](scripts/ownership-test.py).
- `./scripts/check --release` with both optional screen readers passed. Default and standalone ran 89 and 61 Rust tests respectively in each build mode. The ignored PTY replay ran separately. Each interactive profile passed 60 Bash comparisons with two known differences, offline editing, mouse focus, stopped job resume after History, child reaping during History, deferred notification, nested Bash and isolated tmux. Release ran all 15 PTY scenarios including stress. Both temporary Linux x86_64 archives passed extraction and SHA-256 checks. The license inventory contains 220 packages and 100 texts.
- libvterm verified primary restoration. libghostty-vt verified one placement, unchanged styled text, cursor and scrollback count through nested display and zero placements on return. Kwi 0.2.0 reported the same cursor at five checkpoints. The Qt software backend alone produced a blank terminal area. With Mesa and a private Xvfb display the actual Kwi window showed output behind History and Configuration. Pixel comparisons found zero changed pixels before versus after dismissal and between the original and restored History. Only synthetic input was used. Separate release and standalone tests confirmed text fallback for explicit opt-out, SSH, stale tmux, Zellij and a combining cluster entered while History was already visible.
- Default release and standalone passed interactive OpenSSH `-tt` to an isolated loopback AsyncSSH server with resize during History, draft restoration and status 14. The offline and standalone foreground handoff to bdprocess and bdshowcase passed. The provider loopback TLS fixture and Weft synthetic record test passed. No live inference or external SSH host was used.

## Foreground shutdown

A separate test found that direct TERM and HUP to Weft could orphan a foreground child in all three profiles. [The cancellation path](docs/decisions/0025-foreground-shutdown.md) now forwards only to a verified foreground child group. The regression exercises raw mode, exact signal receipt, reaping, status, echo and suppression of a trailing command. The grace period is 350 ms. All three profiles passed. In additional release and standalone runs a child ignoring both signals finished on its own after the shell returned in 361 ms. A detached or uncooperative process can outlive the shell.

## Remaining work

Check the physical workstation for compositor timing, font coverage and resize reflow. Use text mode if the terminal suppresses graphics or selectable output is needed. The panel can temporarily overlap a prompt away from the bottom. Arbitrary concurrent tty writers can still disrupt the display. Keep distribution on hold.

## Historical checkpoint · 2026-12-17

## Implemented locally

Transient pages share one alternate display. See decision 0009 and docs/testing.md for libvterm replay. UI, editor and help PTYs passed. Primary content is parked, only the sanitized current draft row is represented on the alternate display. Unsupported terminals and external writers remain limitations.

Final Linux checks · The release driver built both profiles and verified packaging. Debug and release shutdown_prompt, shutdown_panel and shutdown_paste timed out. Release suspend and stopped_guard timed out. These also failed before this work. The socket fixture was unavailable. The standalone history replay and nested F2 return now run in scripts/check --release. With WEFT_VTERM_CHECK enabled, debug, release and standalone preserved primary text, cursor and scrollback push counts across Ctrl+C and Esc. Multiplexer, SSH, physical terminal and signal recovery remain unverified.

## Original acceptance criteria

Make transient tools feel seamless. [Inline](shell/src/display/inline.rs) currently extends downward and allows scrolling. Reproduce with a partially edited wrapped command on the bottom row after synthetic external output. Open Ctrl+R, filter, cancel and compare the prompt row, draft, cursor, visible output and scrollback before, during and after.

1. Read [shell instructions](shell/AGENTS.md). Use `python3 scripts/context.py modal-host`, then the relevant topic only (`viewport`, `history-panel`, `search`, `history` or `modal-settings`). Trace both editor decorations and workbench pages. Inventory previous-command recall, previews and suggestions separately from history search.
2. Use [bd-ui layers](../bd-ui/HANDOFF.md) and [safe terminal presentation](../bd-terminal/HANDOFF.md). Keep the prompt anchored. Prefer history above it with a visible query caret. Apply consistent focus, geometry and dismissal to configuration, previous-command UI, help, completion and pickers. Preserve direct Up/Down recall and typed actions. Opening a tool adds no rows. Accepting a replacement may naturally rewrap the draft.
3. Esc unwinds one layer and returns the exact parked draft, selection, mode and cursor. Accept changes only the intended setting or draft. Never submit via recall, paste, model edits or a dismissing key. Keep Brush foreground ownership and standalone operation. Protect output Weft cannot reconstruct. Document any fallback and resize behavior.

After `cargo build --locked`, run `python3 scripts/ui-test.py` and `python3 scripts/editor-test.py`. Add screen-state assertions for repeated open/close, nested settings, wide text, tiny terminals, resize, background output and child return. Cover both profiles, signals and job control in `./scripts/check`. Compare with the earlier failures below. Do not infer scrollback integrity from matching text alone.

## Prior checkpoint

The [numbered note protocol](docs/decisions/0023-numbered-notes.md) keeps source rows independent of the model. Recheck both diagnostic profiles with the current build.

**Development build.** Work in this independent checkout. The original Weft source at `9ec7747` remains separate. Read [measurement notes](docs/decisions/0023-numbered-notes.md) for the current model boundary or [testing](docs/testing.md) for exact checks.

The framework index includes `documents`, `document-review`, `document-view`, `redraw`, `routing-ui`, `visual-data`, `palette-ui` and `document-find`. The shell still owns inline input, strict draft review and submission. The foreground test covers the monitor and split editor in both profiles.

## Pick one path

- For plan generation start at `planning`, `project-plan` or `operation-limits`. `structured` owns general model checks. `verify` evaluates and repeats declared criteria. `regular-files` compares bytes and permission on one descriptor.
- For direct measurements use `diagnostic-route`, `measure` and `interpretation`. The host returns one projection. Missing sources remain unavailable. For a known missing literal input use `diagnose` and `egress`. Bare `/fix` explains the absence without a proposal. A note retains general investigation.
- Hardware questions use the host-approved inventory grammar, structured CPU fields and a small RAM projection. Start with `python3 scripts/context.py inventory-route --source` and then `grounding`. The CPU observer now returns named fields under `data` in place of a list of `lscpu` lines.
- For premature answers, follow `chat-loop`, `chat-routing` and `stream`. A tool-capable round holds prose until it finishes. Tool-free answers can stream. Direct diagnostics accept only an offered note number. Local readings also work in the standalone shell. The opt-in raw trace may contain discarded drafts.
- For a task question, start at `chat-budget` and `proof`. An execution may be edited, contradicted or still awaiting proof. Verified step numbers and an evidence gap are recomputed independently of execution focus. A later confirmed observation can settle a zero-exit failed check without another command.
- For testing, see [automated sessions](docs/debugging.md#run-an-automated-session). Use `ai` for proposal and cancellation, `worker` for the synthetic probe, `workflow` for two strictly pre-approved demo writes and `guided` for all three. Use `investigate` for six read-only samples and `planning` to separate model timings from PTY activity.

## Verification on this revision

- The default and standalone suites ran 89 and 61 Rust tests respectively in both debug and release. The ignored replay runs separately. All 196 modules fit within 128 source topics, each below 16 KiB. Repeat `CARGO_NET_OFFLINE=true ./scripts/check --release` for the combined result.
- The duplex provider replay used a 546-byte greeting request and a 426-byte retry after a simulated thinking cutoff. Each of six direct diagnostics used one tool-free request per profile, 659–922 bytes across both roles. The absent-file case used 548 bytes. The script and Markdown plan is cancelled in auto-session. A separate replay submits synthetic commands and checks the actual files, no overwrite, permission repair and final plan clearing.
- The runner compares every diagnostic row and unit with the current trace and independently repeats the binary unit conversions. Visible and quiet modes exercise resize handler restoration and rejected file approvals. Payloads stay in the private recording directory. The examples above are request sizes for synthetic fixtures. They do not establish live performance.

## Release status

- The offline and standalone shell contracts passed, including root measurement, startup aliases, foreground exit status, multiline input and history. Both restored the editor after a full-screen bdprocess child.
- Strict Clippy, Rustdoc, the standalone and default archive round trips, and 60 Bash comparisons per profile passed. The release driver exited nonzero for `debug/pty-test` and `release/pty-test`. TERM at the prompt, HUP in a panel and TERM during incomplete paste timed out in both profiles. Release also timed out on suspend and the stopped-job guard. The aggregate check failed in Weft alone.
- The loopback TLS and recording fixtures stopped at socket creation with `EPERM`. Live model behavior on this revision remains unverified. Keep distribution on hold pending [workstation checks](docs/testing.md#workstation-checks).

## Independent host evidence

On the prior live build 58 of 58 displayed rows matched over two investigations. The primary selected three valid notes in six attempts. The worker selected none. The new numeric protocol passes the synthetic replay for both roles. Use the two commands in [automated sessions](docs/debugging.md#run-an-automated-session) to measure the revised build with actual models. Keep private reports on the workstation.
