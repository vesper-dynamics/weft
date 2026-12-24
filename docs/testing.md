# Verification and compatibility

Use the Linux x86_64 workspace root. Build output stays under Cargo's target directory. The release script also installs an ignored copy at `./weft` by atomic rename.

## Guided replay

Keep both display modes covered. The pure preset and successful guided replay mirror the terminal by default, which exercises resize handling before the first prompt. The replay checks the visible investigation reply, timing summaries and restoration of the original `SIGWINCH` handler. The rejected patch case uses `--quiet` and checks that the reply stays off stdout.

Run `python3 scripts/auto-session-test.py` after a debug build. A missing model and a successful local answer must both fail an inference assertion. The test-only duplex provider supplies synthetic CPU and memory data, a worker reference and reviewable proposals. Checks cover both exact file transitions, rejected bytes, no command submission, current task focus and a 3,200-byte ceiling for simple questions, the absent-file diagnosis and all six synthetic diagnostics. The checker compares every displayed measurement and unit, redoes binary conversions independently and rejects reordered or missing process rows, extra model figures, swapped boot counts and mislabeled temperatures. Boot tests exclude message text. Each direct measurement uses one tool-free call. The replay repeats the same six questions with the worker profile and checks the selected key, visible note, model identity and output cap. Discovery uses a separate loopback server when available. See [live presets](debugging.md#run-an-automated-session).

### Planning and proof

Run `python3 scripts/replay-test.py`. A private reasoning cutoff may be followed by one clean request if configured. Cover both a successful recovery and a second cutoff, malformed replies, a cutoff during the answer and the original single-attempt profile. The fixture stages and submits fixed synthetic steps in a disposable home. It checks literal quoting, refusal to overwrite, directory creation, exact contents, execute permission and rechecking without resubmission. The live `planning` preset only reviews, asks and cancels.

## Recording check

With asciinema installed and loopback sockets available, run `python3 scripts/record-test.py` after a debug build or `WEFT_TEST_RELEASE=1 python3 scripts/record-test.py` after a release build. This separate test uses a disposable home and a synthetic local server. It checks the actual worker and primary request bodies and separate reasoning fields against the trace, verifies that the cast contains the visible question and streamed reply, checks permissions and confirms that debug metadata excludes the conversation.

The dependency-free automated runner [auto-session](../scripts/auto-session) is exercised by [auto-session-test.py](../scripts/auto-session-test.py) during `./scripts/check` (including standalone builds). It verifies XDG Documents resolution, sandboxed file writes, private `0700`/`0600` recording bundles, failure continuation and (when loopback sockets are available) XDG `providers.json` auto-discovery with a synthetic local provider.

## Repeatable checks

Use Python 3.11 or newer with venv. Run `./scripts/fetch-shell` once if the Cargo cache needs priming. If only a matching Rustup stable alias is available, source `. ./scripts/toolchain.sh` before direct Cargo or Python commands.

| Command | Coverage |
|---|---|
| `./scripts/check` | Formatting, dependency and source checks, contributor tests, Clippy, Rustdoc, locked workspace and standalone tests, debug build, notices, Bash comparisons and integration suites. |
| `./scripts/check --release` | All the above, optimized Rust tests for both variants, standalone Bash, editor, Atuin and help checks, the full default release suite with stress and job control enabled, and an archive round trip. |

A failed build stops the run. Once built, the independent Python suites continue after failures and report them together. A failure still gives a nonzero exit. The release checks refresh `./weft` and `target/release/weft-standalone`. They do not publish anything. Recording, [loopback TLS](#provider-boundaries) and [live workstation tests](#workstation-checks) are separate.

Tests use disposable homes and synthetic startup files. Atuin and Starship integration require the corresponding programs under `/usr/bin`. Atuin uses a disposable database and exercises Bash hooks, arrow keys, private startup and opt-out. The inspection replay exhausts context budgets to verify local answers and worker isolation. Stress coverage creates a 768 MiB sparse file.

Run the terminal checks on Linux with a controlling PTY, working process groups and local socket communication. A restricted host can deliver a signal but deny the local socket write Tokio uses to wake the receiver. Treat timeouts as unresolved until the checks pass. To repeat only those checks after a release build, run

```sh
WEFT_TEST_RELEASE=1 WEFT_TEST_STRESS=1 WEFT_TEST_SUSPEND=1 python3 scripts/pty-test.py
```

The model choice check uses a disposable session with no configured model. It verifies a local answer, recovery of an edited draft and zero model request bytes before a session model is selected. An intentionally unavailable endpoint exercises the configured failure path.

The terminal suite also retrieves line 50,002 after a directory change, checks control filtering and rejects a replacement file of the same size. The library and shell both have the crate name weft. Default Cargo documentation publishes the library. To generate private shell documentation without overwriting it, run the following command.

```sh
RUSTDOCFLAGS="-D warnings" cargo doc -p weft-shell --bin weft --locked --no-deps --document-private-items --target-dir target/shell-docs
```

### Workspace contracts

The [invariant map](invariants.md) links expected behavior to code and negative cases. For a targeted review run

```sh
python3 scripts/architecture.py
python3 scripts/context.py --check
python3 scripts/development-test.py
cargo test --locked --manifest-path ../bd-ui/Cargo.toml
cargo test --locked --manifest-path ../bd-search/Cargo.toml
cargo test --locked --manifest-path ../bd-praxis/Cargo.toml
cargo test --locked --manifest-path ../bd-context/Cargo.toml --all-features
cargo test --locked -p weft --test context --test praxis
cargo test --locked --manifest-path ../bd-editor/Cargo.toml --test buffer --test convergence
```

The graph check inspects declared dependencies and the resolved normal feature graphs for both shell builds offline. The topic check rejects a missing module, a missing ownership header or a source bundle over 16 KiB. The development tests check local contributor links and inject broken edges, oversized multibyte input, unknown files and symlinks. The shared libraries deny missing public API docs. The editor property test runs 32 deterministic schedules of ten rounds with two writers and a passive observer. Use the reported seed and epoch to reproduce divergent text or a changed duplicate-delivery revision.

### Startup checks

`scripts/startup-test.py` uses a disposable HOME to check native sourcing, nested scripts, argument and status handling, the original symlink and `BASH_SOURCE`, functions and aliases. It checks `--init-file`, option precedence, `-weft` login invocation with `--noprofile`, inherited `SHELL` and incremented `SHLVL`, and both settings of `h`, `m`, `B`, `H` and `b`. Starship runs when installed.

### Editor checks

[Panel checks](../scripts/ui-test.py) drive F2, nested navigation, resizing, rejected paste, cancellation, private history, a staged command, profile round trips, launch locks and worker validation. The [headless tests](../../bd-ui/tests/frames.rs) also exercise wide Unicode and hostile labels. A scripted `/research filter` request checks the actual selected excerpts and the small-page worker bypass. Inspect real scrollback and key mappings in each target terminal or multiplexer separately.

`scripts/help-test.py` runs the offline shell at 80 and 42 columns. It checks the command index, Tab completion, action and key lookup, and F1 during editing, selection, search and staged review. The staged command writes a disposable file only after Enter. Rust tests check topic coverage, column alignment, remapped keys and page widths from 16 to 132 columns. These tests send terminal escape sequences directly. A terminal emulator can intercept F1 before Weft receives it.

Run `cargo test --locked --manifest-path ../bd-editor/Cargo.toml` without the shell to check replication, undo, selection, Unicode movement, keys, menu state, recall and the bounded message queue. `python3 scripts/editor-context.py --check` verifies ownership headers and source budgets. See the [contributor guide](../../bd-editor/AGENTS.md) for per-topic checks.

[Prompt tests](../scripts/pty-test.py) drive window-size changes through a multiline draft, verify `COLUMNS` and `LINES`, check a job notification during editing and send TERM and HUP during prompt input, panel input and an unterminated paste. They check terminal cleanup and exit status. With `WEFT_TEST_SUSPEND=1`, they stop a foreground job, exercise `fg` and test both direct exit guards.

The editor PTY driver runs offline. It uses isolated profiles, a synthetic external editor and two simultaneous terminals for shared history. It checks permissions and cleanup, bad settings, stale cursor reports, multiline clicks, terminal mode restoration, search-before-execution and history exclusions. SQLite tests require `/usr/bin/sqlite3`. Raw CSI-u, SGR and OSC sequences are simulated. The clipboard unit test exercises bounded pipes with local fixtures. Physical mouse, desktop clipboard, job-control and startup plugin behavior still need workstation coverage.

### Bash comparisons

When a reference Bash is available in /usr/bin or /bin, [scripts/bash-compat.py](../scripts/bash-compat.py) runs 62 deterministic cases under both interpreters. Each invocation gets a fresh HOME, a fixed locale and synthetic fixtures. The driver compares exit status, standard output, standard error and the redirection fixture. The cases exercise positional arguments, arrays, patterns, substitutions, scope, pipelines, redirections, traps, script files and stdin. A missing reference is reported as a skip. This sample does not establish complete Bash compatibility or interactive plugin support.

With the pinned Brush versions, 60 cases match and two have known differences. Both sides of each difference are pinned, including stderr and status. A changed result fails the test so the record can be reviewed. Use `python3 scripts/bash-compat.py --strict` to require parity for every case.

| Operation | Bash | Embedded Brush |
| --- | --- | --- |
| A function installs a `RETURN` trap and then returns | Prints the body and the trap message | Only prints the body |
| `(exit 9) & pid=$!; wait "$pid"` | Returns 9 | Reports that PID waits are unimplemented and returns 99 |

The separate `wait %1` case does return 9 for the first job. Bare `wait` also matches in the two-job fixture. A job number and a process ID have different meanings. Choose a job spec only when it identifies the intended job. Startup flags select Brush options. The flag tests do not establish expansion or notification parity across every script.

### Provider boundaries

The provider PTY uses a deliberately absent key to examine exact packets without making any HTTPS requests. It checks the offline lock, private saves, switching, Tab completion, pause and blocked local context. The additional command `cargo test --locked --release --manifest-path ../bd-provider/Cargo.toml loopback_tls -- --ignored` runs the actual curl helper with a synthetic bearer value against a disposable Python TLS server on IPv4 loopback. It requires OpenSSL, curl, Python and local listeners. Only this test command receives the disposable CA. No hosted account is involved.

### Scripted provider replay

The replay driver runs the otherwise ignored Rust test named replay::terminal under a controlling PTY. It substitutes paired memory streams for TCP inside the test executable. Production builds have no replay mode. The driver checks the outgoing HTTP request, selected original evidence, independent boundary samples and omissions, then returns fragmented SSE. Cases cover fallback, cancelled and cut-off requests, missing completion markers, proposal staleness, typeahead during generation, selected-range privacy, invalid fragment reassembly, per-actor undo and a partially invalid plan revision. A canary from an ordinary command must stay out of both model requests and diagnostics.

Another replay offers an invalid control character and incomplete syntax before a multiline `printf` and quoted heredoc. The driver verifies exact output only after a separate Enter.

A separate plan recovery case returns a complete proposal in a reasoning field, then malformed answer content, then a valid answer. Only the third request produces a reviewable plan. No command runs. The [follow-up driver](../scripts/followup-test.py) checks fresh system and graphics evidence, subject changes, a failed turn and `/forget` against the outgoing packets.

The replay checks for a synthetic credential in both worker and primary packets, verifies its replacement and counts redactions in metadata. It enables both JSONL streams. It checks operation alignment, worker and primary packet sizes, partial replies, selected text, terminal escape filtering, private mode and metadata isolation. `scripts/trace-test.py` checks standalone creation, permissions, existing files, symlinks and shell recovery without a model. See [debugging](debugging.md) for manual recording.

Run the replay through scripts/check or directly with Python. The release switch selects an optimized test executable. These tests cover transport framing, context and editor behavior. They cannot establish model accuracy, hardware placement or live service availability.

## Performance probes

Use the same machine, profile and load for comparisons. Warm the build first. Repeat runs and retain the raw JSON lines with your experiment. No timing threshold is part of the ordinary test gate.

```sh
cargo bench --locked -p weft --bench context
cargo bench --locked --manifest-path ../bd-search/Cargo.toml --bench filter
./scripts/build --release
WEFT_TEST_RELEASE=1 python3 scripts/bench.py
```

The filter benchmark scores 100,000 prebuilt synthetic rows for four expressions, checks 3,226 qualifying rows for each, and keeps sixteen results. Timing excludes corpus construction, query compilation, disk I/O and painting.

The context benchmark constructs tasks of 0, 8 and 100 receipts outside the timed loop. It measures 1,000 packet builds per case under a 2,400-byte cap, including serialization, and reports mean nanoseconds, wire bytes and omissions.

The `numbered_file` scenario moves one diagnostic line through all 100 positions in a synthetic log under a 3,200-byte ceiling. It checks whether the numbered incident survives, reports maximum wire bytes and p95/p99 assembly time, and fails on evidence loss. It measures selection and encoding without model inference. `python3 scripts/followup-test.py` also checks the actual tool request, IDs, partial result and task isolation in a PTY with a scripted model.

The Python benchmark reports JSON Lines with median, p95 and p99. Each percentile uses the nearest rank. It runs 100 sessions per history size in disposable homes on a 92-column PTY. Timings in microseconds include scheduling and terminal I/O through the end of a synchronized frame. They exclude desktop painting. First-frame resident memory comes from Linux VmRSS in KiB. Compare the same binary profile, sample count, hardware and load.

With empty history the harness measures startup, 32 short and 32 wrapped edits per session, and one unambiguous filename completion. With 50,000 generated JSONL entries it measures startup, a matching and missing suggestion, Ctrl+R and filtering. It checks that the newest entry appears. This is a warm filesystem workload. Use `--rows 0` to omit it, `--shell-only` to omit scripted questions or `--samples 3` for a smoke test. Below 100 samples p99 is the maximum. A separate test binary runs 100 scripted questions, including fixture and trace costs, without inference or a model server.

## Workstation checks

```sh
WEFT_TEST_RELEASE=1 python3 scripts/host-test.py
WEFT_TEST_RELEASE=1 python3 scripts/compare-worker.py
```

Use these with the trusted services in [the example](../examples/local.json) and a terminal environment supporting process groups and local sockets. The first script checks suspension, jobs, foreground recovery, a synthetic worker handoff and structured planning without running any model proposal. It reports five PASS lines for two scenarios and their subchecks, including an independent worker-only probe. Omit WEFT_TEST_RELEASE to use the debug binary.

The second script alternates matched trials with and without the selector. It checks an interior error, a late correction and a repeated distractor. Each pair uses the same source and question. The columns report correctness, primary and worker serialized request bytes, and total elapsed milliseconds. Fallback and unavailable requests are reported separately. A nonzero result needs inspection. Never count fallback as worker success. Compare primary bytes and total bytes separately. Three synthetic questions do not demonstrate a general accuracy gain.

## Local release archives

On a native `x86_64-unknown-linux-gnu` host, use `./scripts/package` to build both executables and create local tarballs in `target/dist/weft-<version>-x86_64-unknown-linux-gnu/`. Use the default target triple. The script respects `CARGO_TARGET_DIR` and requires GNU tar, gzip and coreutils. Move an existing directory aside to retain an earlier build.

Each archive contains one `weft` executable, the [quick start](quickstart.md), MIT license and dependency notices. Release builds remap local source paths to stable prefixes. The package check rejects binaries containing paths from the checkout group, Cargo home or builder's home directory. The script compares the unpacked files, checks version and build-specific help, runs a command and verifies both SHA-256 digests. Run `sha256sum -c SHA256SUMS` from the output directory after copying. The release gate uses `./scripts/package --check` with freshly built binaries and discards its temporary archives.

Before distribution, check the full release results, exercise the target system and repeat the optional local transport tests. Check installation and rollback on a separate host. Archive checksums alone do not establish provenance.

## Go reference and release gates

| Area | Rust implementation | Open work |
|---|---|---|
| Command execution | Embedded Brush, direct foreground I/O, shell hooks, pipelines, Ctrl+C and explicit startup flags | RETURN traps, PID waits, more terminal emulators |
| Editing | Standalone editor, bounded CRDT, scoped review, four menu styles, shared history, typeahead, Unicode, bracketed paste, modal subsets and optional terminal protocols | Broader Readline, Vi and Helix coverage, live desktop checks and more resize cases |
| Assistance | Explicit Ctrl+G and slash commands, loopback and opt-in HTTPS streaming, review and separate submission | Broader provider transports, model discovery and richer display |
| Skills | Compiled task guides, explicit planning methods, scoped follow-ups, RAM and GPU units, package arithmetic, USB and journal coverage | Extensible skill manifests, more distributions and negative routing examples |
| Praxis | Focused steps, preview, revision comparison and undo, constraints, retries, receipt-specific checks and attestation | Persistent private checkpoints and reviewed file diffs |
| Evidence | Bounded scanning, version-checked lookaround, selected excerpts, validated optional worker and deterministic fallback | Resumable scans, multi-source investigations and comparative live measurements |
| Configuration | Named Chat Completions providers and session controls, exclusive metadata logs and separate opt-in model traces | Migration preview, additional protocols, MCP and configured remote sources |
| Distribution | Two Linux tarballs, checksums, MIT license and dependency notices | Independent review, installation and rollback testing |

Keep the Go executable available and test Rust as a child shell. Exit returns to the invoking shell. There is no automated login-shell switch or automatic configuration migration.

## Independent interactive shell

Run `python3 scripts/shell-independence.py` after `cargo build --locked`. The PTY uses a disposable home, an intentionally broken provider file and `--offline`. It loads an rc alias, changes directory, exports a variable, defines a function, checks a pipeline and redirection, reuses history, completes a filename, runs a multiline loop and cancels a draft. It checks the local root projection, invalid measurement usage, a foreground status and the shell's exit code.

After `./scripts/build --release --standalone` use `WEFT_TEST_STANDALONE=1 python3 scripts/shell-independence.py`. This variant omits `--offline`. The production graph check independently verifies exclusion of the provider and agent. For the optional two-application check, build both Weft release binaries and release bdprocess, then run `python3 ../baby-dragon/scripts/handoff-test.py`. No provider is needed.

To compare actual primary text, cursor position and scrollback pushes under libvterm after two history cancellations on a wrapped bottom-row draft, run from the checkout after building.

```sh
cc scripts/overlay-check.c -lvterm -o target/overlay-check
WEFT_VTERM_CHECK="$PWD/target/overlay-check" python3 scripts/ui-test.py
```

## Transient displays

Use the two optional VT libraries to run both screen comparisons in all
three interactive profiles. The check executables are local test tools.

```sh
cargo build --locked
cc scripts/overlay-check.c -lvterm -o target/overlay-check
cc scripts/graphics-check.c -lghostty-vt -o target/graphics-check
WEFT_VTERM_CHECK="$PWD/target/overlay-check" \
WEFT_GRAPHICS_CHECK="$PWD/target/graphics-check" \
CARGO_NET_OFFLINE=true ./scripts/check --release
```

[Graphics replay](../scripts/graphics-test.py) uses a Kwi environment hint
and libghostty-vt. It checks the styled text, cursor, scrollback count and
number of placements through nested changes and dismissal. A second replay
shrinks History from 92 to 85 columns and grows it again. The parked grid
must stay identical without the badge and the restored prompt must match
the original styled cells. It also checks
selection, resize and hangup. [tmux](../scripts/tmux-test.py) uses a private
server if `/usr/bin/tmux` is installed. [Ownership](../scripts/ownership-test.py)
covers a removed working directory, foreground groups, a stopped child,
History, resume, reaping, a deferred job notification, interactive Bash and
[shutdown while a child owns the tty](decisions/0025-foreground-shutdown.md).
All three use disposable homes and offline execution.

On the desktop, launch `./weft --clean --offline` directly in Kwi. Run
`seq 1 100`. Type `echo ac` without Enter, press Left, Ctrl+R, F2, Ctrl+C
and Esc. Look for stationary output, a single panel and the same insertion
point. Type `b` and Enter. Expect `abc`. Open `/configure`, shrink and enlarge
the window, then cancel with Ctrl+C. Check font clarity, flicker, scrollback
and residual drawing. Repeat inside tmux and compare `WEFT_OVERLAY=text`.
See [display policy](decisions/0024-background.md) for the fallback limits.
