# Weft

<img align="right" src="assets/icons/hicolor/scalable/apps/org.babydragon.weft.svg" alt="Weft application icon" width="96" height="96">

**Your normal shell, with an editable workspace and optional AI assistance.** Run familiar Bash-compatible commands, keep a draft while browsing tools, and review proposals before anything executes. Weft runs entirely without a model server; Brush owns the persistent shell and Weft keeps the editor, task receipts and context available.

[Build & run](#build-and-start) · [Checks](scripts/check) · [Development checkpoint](HANDOFF.md) · [Baby Dragon](https://github.com/vesper-dynamics/baby-dragon)

**0.5.0-dev · development build · Linux x86_64.** Try it inside your usual terminal. The [compatibility matrix](docs/testing.md) records what has been exercised and what remains open.

![Weft shell running Git commands and showing local plan help](assets/screenshots/main.png)

*Actual Weft terminal in offline mode with command output from a disposable example Git repository. The next command is editable at the prompt. No model was contacted.*

<details>
<summary>See the F2 workspace picker</summary>

![Weft F2 workspace picker over a command draft](assets/screenshots/workspace.png)

*The same terminal session with F2 open; the draft remains editable after closing the picker. The screenshot is cropped to the active workspace.*

</details>

[Family mark](assets/repo-mark.svg) · [Documentation](docs/architecture.md)

For local diagnostics the host measures and formats the rows. A model can choose a [supported note](docs/decisions/0023-numbered-notes.md). The [automated report](docs/debugging.md#diagnostic-grades) grades the measurement, selection and local fallback independently.

## Local checkout

This checkout uses sibling Baby Dragon repositories. From the parent directory run `./baby-dragon/scripts/guide --deps weft` for the complete set, including optional packages needed for Cargo resolution. The standalone binary excludes the agent and provider. See [repository boundaries](docs/boundaries.md) and the [current checkpoint](HANDOFF.md).

## Build and start

Use the Rust toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml), Cargo, a system linker and Python 3.11 or newer for the development checks. If the same compiler is already installed as stable, the build and check scripts reuse it offline. From the repository root run the following commands.

```sh
./scripts/build --release
./weft --offline
```

The default build atomically replaces `./weft`. With `--offline`, inference is disabled for the session. To omit the provider and agent crates entirely, build the **standalone shell**. It keeps the editor, F2, history, completion, local inspection and manual plans.

```sh
./scripts/build --release --standalone
./target/release/weft-standalone --clean
```

The standalone build leaves `./weft` alone. If you set `CARGO_TARGET_DIR`, use that directory in place of `target`. Both executables run as child shells. Use `exit` to return to the parent. See the [binary quick start](docs/quickstart.md) for an unpacked release.

For assistance, start the default build with `./weft` and choose a model with `/model NAME`. Press F2 for the [workspace](docs/interfaces.md). Use `/configure` to edit settings, `/configure list` for a summary or `/help configure` for setup. Read [models and privacy](docs/providers.md) before enabling an external model. For development use `cargo run --locked`. To prime Cargo's cache for offline use, run `./scripts/fetch-shell` once with network access.

| Invocation | Behavior |
|---|---|
| `./weft --clean` | Skip default `~/.config/weft/{providers,editor}.json` profiles and startup rc files. |
| `./weft --offline` | Skip model configuration and disable inference. Inspectors, search and manual plans remain available. Shell commands keep their normal network access. |
| `./weft --editor examples/editor.json` | Try the sample key bindings and abbreviation. Works together with `--offline`, `--bashrc` or a model profile. |
| `./weft --rcfile PATH` | Load a trusted interactive startup file as written. `--init-file PATH` is equivalent. |
| `./weft --bashrc` | Load your Bash rc in an interactive shell. Choose compatible startup plugins in your own configuration. |
| `./weft --config examples/local.json` | Enable the example primary endpoint and optional evidence worker. |
| `./weft -c 'command' name arg` | Run a command with positional arguments. Scripts and piped stdin also work. |
| `./weft -s -- arg` | Read commands from stdin and preserve arguments. |
| `./weft --noprofile -lc 'command'` | Set login mode and skip profiles. Without `--noprofile`, login mode may execute system and user startup code. |

Common options include `-euo pipefail`, `-x` and `-n`. See `./weft --help`. Startup files can enable history persistence or invoke other programs. Weft editor history defaults to memory and starts with a host snapshot if Atuin is active. Use `/editor persist on` for private JSONL history across sessions. An editor profile can select a dedicated JSONL or SQLite file. See [history storage](docs/editor.md#search-and-history) for precedence and exclusions.

An invocation name beginning with `-` selects a login shell. Use `--noprofile` to suppress login profiles. The short options `-h`, `-m`, `-B`, `-H` and `-b` select Brush’s hashall, monitor, braceexpand, histexpand and notify settings. Use `+` to turn them off. See [tested Bash differences](docs/testing.md#bash-comparisons).

## Work at the prompt

The [editor guide](docs/editor.md) covers the keymaps, shared history, profile format and optional terminal features. Type `/editor` to inspect your settings. Try `/editor menu ide` for a token-aligned picker or `/editor mode vi` and `/editor mode helix` for modal editing. Return with `/editor mode emacs`.

The right edge shows CMD, AI, EDIT, WEFT or CLOUD and the model when space permits. The label shrinks and disappears before it can overlap the command. While a model is working, Weft shows the phase and elapsed time after 150 ms. The indicator clears on the first visible token, completion or cancellation. Launch with `WEFT_SPINNER=static ./weft` for a stationary marker with seconds, or `WEFT_SPINNER=ascii ./weft` if your font lacks braille. `NO_COLOR` removes the indicator’s accent color.

Ordinary commands go directly to Brush. Recognized slash controls are reserved at column one in the interactive editor only. A leading space forces shell interpretation. A missing single name such as `/confg` stays editable with a suggestion. Existing paths and paths such as `/usr/bin/env` pass through.

Press **Ctrl+R** and type to filter history above the prompt. Enter recalls a match for editing. Esc restores your draft. Start with `./weft --editor examples/matrix.json` or try `/theme`, type `matrix` and press Ctrl+S for green panels. In `/configure`, **Apply session** uses the whole draft until exit without saving. **Save editor** and **Save providers** also apply the whole draft. Each writes only the named profile to a new private file. See [how to load both profiles](docs/interfaces.md#edit-and-save-settings).

Use `/help` for a short command index. Type `/help` followed by a space and press Tab to browse topics. Try `/help plan` for an offline example or `/help keys` for everyday shortcuts. Look up a task with `/help copy` or a key with `/help Ctrl+R`. Press **F1** while editing to read the shortcut guide and keep your draft in place. All help works offline.

| Keys | Action |
|---|---|
| F2 | Browse commands, keys, skills, settings, plan receipts or context. Ctrl+C returns to your draft. |
| Enter · Ctrl+J · Alt+Enter | Submit complete input or insert a newline. Incomplete syntax continues automatically. Bracketed paste stays editable. |
| Tab · Shift+Tab | Extend a prefix or cycle matches. In a menu, Enter chooses and a separate Enter submits. Ctrl+C restores the original draft. |
| Arrows · Ctrl+A/E · Alt+B/F | Navigate, recall, move to the ends or by word. Ctrl+Left/Right also move by word. |
| Alt+. · Ctrl+T · Ctrl+Delete | Insert the last argument, transpose characters or cut the next word. |
| Ctrl+U/K · Ctrl+W · Ctrl+R | Delete to an end, delete a word or open filtered fuzzy search. Enter recalls a match for editing. |
| Ctrl+Z or Ctrl+_ · Ctrl+Y · Ctrl+O | Undo a human edit, redo it or undo an assistant edit. Foreground applications retain their own signal handling. |
| Ctrl+G | Start `/ask` from an empty line. On a draft with a local provider, open a separate instruction. Enter sends the selection and instruction, or the full draft if nothing is selected. Ctrl+C restores the draft. |
| Shift+arrows · Alt+T/L | Select a range, shell token or pipeline stage. |
| Alt+S/N · Alt+E | Save or switch a draft, or edit in `VISUAL` or `EDITOR`. |
| Alt+C/V · Alt+Space | Copy a selection, paste from the clipboard or expand an abbreviation. |
| Ctrl+X | Stage a proposal or the focused plan step for review. Press Enter separately to run it. |
| Ctrl+C · Ctrl+D | Cancel input or inference. Ctrl+D deletes forward or exits an empty prompt. |

While a request is running, Weft can keep one line of typeahead for review. Submission and staging shortcuts are ignored during the request. An in-place Ctrl+G edit keeps the original draft. A model replacement expires on any revision change, including an edit undone back to the same text.

## Investigate

The examples below use the default local mode. External providers receive explicit text only. See [what leaves the editor](docs/providers.md#what-leaves-the-editor).

Use [task guides](docs/skills.md) to see what Weft checks and how it interprets evidence. Try `/ask` by itself to start typing a question. Select a method with `/ask @graphics`, `/plan @project`, `/edit @workspace` or `/adapt @python` followed by your request. Tab completes guide names. Only the chosen procedure enters the model prompt.

- `/skills` lists guides by local inspection support. Try `/skills bltth` for fuzzy discovery and `/skills bluetooth` to read the method and see whether an inspector is available. Fuzzy matches never launch inspections.
- `/inspect packages`, `/inspect memory` and `/inspect network` are local observations. See [inspection scope](docs/architecture.md#host-observations) for coverage and limitations.
- `/ask How much RAM and what CPU does this machine have?` gathers both sources and asks the local model to interpret them in one request. Try `/ask Which GPUs do I have?` followed by `/ask Are they both being used?` for a fresh sample.
- General explanations can stream immediately. A question needing tools may pause while Weft collects evidence. Only final prose appears. Run `/status` for the last packet size, tools and timing. File changes require review and `/apply`. Ctrl+X stages a proposed command for editing.
- `/fix [NOTE]` sends the last failed shell command and exit status (never foreground output) to the local model. When a simple `cat NAME` fails and the entry is absent, bare `/fix` asks for one explanation without tools or history. Add a note to request further investigation and a reviewed proposal.
- `/model list` queries the active loopback server (`GET /v1/models`) on demand so you can see installed local models without memorizing tags.
- Regular non-symlink `providers.json` and `editor.json` under `$XDG_CONFIG_HOME/weft/` or `~/.config/weft/` load automatically on interactive startup unless `--clean`, `--offline`, or explicit `--config`/`--editor`/`WEFT_MODEL` overrides are passed.
- Try `/ask Show my top 3 processes by CPU` or `/ask Show my boot error and warning counts`. [Direct measurements](docs/decisions/0022-diagnostic-notes.md) display one sample before the local model selects an evidence-backed note.
- Use `/inspect measure root`, `packages`, `boot`, `temperatures`, `cpu 3` or `memory 3` to see just the readings. Each name follows `/inspect measure`. These work in the standalone shell and offline.
- Pin a specific guide with `/ask @graphics ...` to pre-load its procedure and observation up front. When no model is configured, recognized local inventory questions still fall back to bounded local summaries, and `/inspect ID` always runs locally without a model.
- `/ask` keeps up to four exchanges in session memory and selects up to two relevant pairs per request. A short follow-up can refer back to the last exchange. `/forget` clears session memory and the last search locations. Switching providers or pausing inference also clears session memory. Foreground output and shell history stay out of model requests.
- `/find filter ./events.log bltth rst !debug` combines fuzzy terms with an exclusion. Try `~80 bluetoth` in `/skills browse` for word similarity. The same [filter syntax](docs/search.md) works in Ctrl+R, transient panels and `/research filter`.
- `/find regex ./build.log error|warning` runs locally. Refocus with `/find literal --from=200 "long log" ERROR`. The source must be a regular file. The final component cannot be a symlink. Numbering starts at one. The byte and time budgets include the prefix.
- If the match was on line 12001, `/around 12001 3` shows up to three lines on either side. Choose a displayed line from the most recent `/find`. The radius defaults to three and ranges from zero to eight. This reads a bounded local window even if you changed directories. Repeat the search if the file changed.
- `/research literal ./build.log warning -- Which warnings recur?` explicitly sends bounded excerpts to the configured local models. The first space-delimited `--` separates the question. Use only material suitable for both endpoints. Weft masks some credential patterns in observations. Treat excerpts as sensitive. Use `/status` to inspect packet costs and the current follow-up topic.

## Propose, act and verify

With a local model selected and an active plan, try `/ask @task What do we still need to verify?`. Add a guide to request fresh evidence, for example `/ask @task @boot Do recent warnings explain this step’s failure?`. This sends the current intended command, goal, rules, relevant findings and latest attempt summary to the local model. It leaves the plan unchanged. The answer stays out of ordinary chat memory. Use `/status` to inspect packet sizes and the number of tools offered.

[Praxis](docs/praxis.md) is Weft’s task model. It keeps the goal and constraints available across steps while each operation gets a focused working context.

Use `/edit INTENT` for a reviewable command. Use `/explain` on a pending suggestion or focused step, or `/explain COMMAND` for a specific command. `/cancel` clears a proposal. Parser checks and review hints cannot establish safety.

Try `/plan Create a minimal demo with hello.sh and README.md`. The local model chooses a greeting. Weft builds the reviewable script and instructions, checks the exact bytes and requires owner execute permission for the script. `/plan @project Create a folder here with three notes` can use the same file builder. Existing files block these generated writes. See [guided planning](docs/decisions/0021-guided-planning.md).

For a guided plan, enter `/plan GOAL`. For a manual example, enter these two controls on separate lines.

```text
/plan local WORK=$(mktemp -d) && printf '%s\n' "$WORK"
/plan add printf '%s\n' 'Hello Weft' > "$WORK/hello.txt"
```

Stage the first step with Ctrl+X. Review it and press Enter. When a step includes a declarative read-only check (`dir`, `cwd`, `file`, `file_contains`, `file_exact`, `executable`, `env_set`), Weft evaluates it automatically on exit 0, advances on pass and holds focus on failure. Manual steps without a declarative check advance on exit 0 and record `exit-0 only` without pretending to be machine-checked. You can still run `/verify #1 dir $WORK` or `/verify #2 file $WORK/hello.txt Hello Weft` to verify a receipt on demand; a passing `/verify` confirms that receipt automatically. Once every step completes, Weft prints the final verdict (`Verified` when all steps passed declarative checks, or `Completed` with verified vs exit-0 counts) and clears the plan. The directory remains until you remove it.

| Control | Effect |
|---|---|
| `/plan show` · `/verify [#ID]` | Display task state and recent receipts or inspect one execution. The default is the latest. |
| `/verify #1 check` | Repeat the declared condition without running the command. A narrower manual check also requires that condition to pass. |
| `/verify #1 dir $WORK` | Check a directory by path or a named absolute directory variable and confirm the receipt on pass. |
| `/verify #2 file "$WORK/hello world.txt" Hello Weft` | Compare UTF-8 text locally and confirm the receipt on pass. Quotes group path spaces. A single final newline is optional. |
| `/plan pause` · `/plan resume` · `/skip` | Pause staging, resume or leave an unresolved step. |
| `/plan retry N` | Reopen step N and later work. Earlier receipts remain visible. Previous shell effects remain. |
| `/plan constraint RULE` · `/plan finding NOTE` | Preserve a rule or record a human observation. |
| `/plan context [INSTRUCTION]` | Preview the next adaptation locally. Shows the selected guide text, budget, request contents and omitted receipt count. Submitted commands may appear in scrollback. |
| `/adapt INSTRUCTION` | Send the current goal, constraints, focus, recent findings and bounded execution receipts to the primary model for a revision. Receipts include submitted commands. Keep secrets out. |
| `/plan diff` · `/plan undo` | Compare the latest revision by position or restore the previous remaining steps. A new execution, skip, retry or added step expires undo. Rules, findings and confirmations survive. |
| `/plan cancel` | Discard the in-memory plan. |

## Models and diagnostics

Weft starts without a model selected unless you supply `WEFT_MODEL` or an explicit [JSON profile](examples/local.json). Use `/model NAME` to select a model for this session. The default endpoint is `http://127.0.0.1:11434/v1/chat/completions`. Set `WEFT_PORT` at launch to override its port. A request that needs a model explains how to select one. Direct local answers, help and ordinary commands still work.

`--config FILE` selects a profile in place of the environment settings. Use `/configure add`, `/configure use` and `/configure save NEW_FILE` for named providers. HTTPS Chat Completions requires `--allow-cloud` and uses a separate text-only request path. A profile cannot grant permission. See the [configuration and privacy guide](docs/providers.md) and [example](examples/providers.json). A malformed profile disables inference and leaves commands usable. There is no remote fallback.

### Evidence worker

A configured worker is idle until a selection is needed. Weft never warms a model at shell startup. Basic questions, manual plans, `/inspect` and `/find` do not wake it. Routing to a port cannot prove CPU placement or current residency.

| Control | Worker behavior |
|---|---|
| `/worker` or `/status` | Show the configured endpoint, most recent selection outcome and journal setting without a request. |
| `/worker test` | Ask only the worker to identify one synthetic error among 12 lines. Success requires the exact reference. No shell history or host logs are sent. |
| `/research` | Select from more than eight file candidates. Smaller pages use local ranking. |
| `/worker journal on` | Allow the worker to see the question and grouped journal messages for boot-related `/ask` requests with more than four groups. This permission lasts for the current session. |
| `/worker journal off` | Restore the default. Boot questions may still send a compact sample to the primary. Use `/inspect boot` to stay entirely local. |

The selector may name up to six original references. Weft keeps independent file boundary samples or the most severe and most frequent journal groups. A failed selection falls back visibly to local ranking. Boot questions show the local counts first, even if the primary answer is interrupted. An output cutoff leaves any proposed edit or plan unaccepted.

### Diagnostics

For opt-in diagnostics use `--debug NEW_FILE.jsonl`. The file is created exclusively with mode 0600 and stops after 4,096 control events. It records control names, guide IDs, elapsed time, success, coverage, prepared request sizes, receipt omissions and worker results. Ordinary commands, prompts, paths, model output, error text and model names are excluded. Metadata can reveal activity. Review it before sharing.

Run `./scripts/record-session --config examples/local.json` to record a [private test session](docs/debugging.md) with external asciinema, metadata and sensitive model traces in one new directory. To drive a repeatable shell, editor and live-AI session automatically (writing files under XDG Documents and saving `debug.jsonl`, `trace.jsonl`, `terminal.cast` and `report.json` under `logs/`), run `./scripts/auto-session` — see [automated sessions](docs/debugging.md#run-an-automated-session). Review all files before sharing.

The primary reserves 4,096 output tokens by default. Check `/status` for your active limit. Set [reasoning effort and generation limits](docs/providers.md#generation-settings) per provider in `/configure`. The spinner shows Thinking when the server sends separate reasoning.

For a controlled investigation, add `--trace NEW_FILE.jsonl` to record sensitive primary and worker request bodies, streamed text, a bounded prefix of provider reasoning, outcomes and timing. Use a different filename for each log. See [debugging a session](docs/debugging.md) for an external asciinema example, trace fields and privacy boundaries.

### Exercise both local models

To check six measurements, use `--preset investigate` with a primary expectation. The [worker profile](examples/local-worker.json) explicitly routes the same questions and measurements to the local worker. See [the paired commands](docs/debugging.md#run-an-automated-session). To time plan creation, the task question and cancellation, use `--preset planning`. Both presets leave the demo file untouched.

Run the [guided session](docs/debugging.md#run-an-automated-session) with the example profile if those two models and ports match your installation. This records sensitive traces and approves only two predefined changes to a demo file in a fresh run directory.

```sh
./scripts/auto-session --preset guided --ai-timeout 300 \
  --expect-model gemma4:12b --expect-worker qwen3:4b-instruct \
  -- --config "$PWD/examples/local.json"
```

## Development

Start with [the development guide](docs/development.md) and [AGENTS.md](AGENTS.md). Find a behavior across Weft and its sibling libraries with `python3 scripts/context.py --find receipt`. Use `python3 scripts/context.py handoff --source` to read the submission path and its focused check in at most 16 KiB. The [editor-only guide](https://github.com/vesper-dynamics/bd-editor/blob/main/AGENTS.md) and `scripts/editor-context.py` remain available.

Review the [architecture](docs/architecture.md), [invariants and tests](docs/invariants.md), [decision records](docs/decisions/README.md) and [coding style](docs/coding-style.md). Run `./scripts/check` before committing and `./scripts/check --release` for both release variants. See [testing](docs/testing.md) for performance probes and [packaging](docs/testing.md#local-release-archives), [the current checkpoint](HANDOFF.md) for verified scope and [the proposal](WEFT-RUST-PLAN.md) for longer-term ideas.

Original code is [MIT licensed](LICENSE). Upstream packages retain their licenses. Refresh [Linux x86_64 third-party notices](THIRD_PARTY_NOTICES.txt) with `python3 scripts/notices.py` after dependency changes.

The theme picker enumerates the shared Baby Dragon palettes, including Ocean, Forest, Rose, Solar, Arctic and Midnight. Choose a light palette with a light terminal background for readable inline prompt colors.

## Desktop entry and packaging

Weft is an interactive shell, not a graphical terminal emulator.
`bd-terminal` is the library it uses to own and restore terminal input.
The application entry therefore runs the real `weft` executable with
`Terminal=true`, through the desktop's configured terminal. It does not
change your login shell or start a background service.

```sh
cargo build --release --locked -p weft-shell
./scripts/install-desktop /tmp/weft-package release
# Optional, only when desired:
# ./scripts/install-desktop "$HOME/.local" release
```

This stages `bin/weft` and
`share/applications/org.babydragon.weft.desktop` in the selected prefix.
The binary must be on PATH and the share directory in the desktop's XDG
data roots. In Baby Dragon's launcher, terminal entries require an
explicitly configured terminal program.

The entry uses an interim original repository mark as a scalable XDG icon.
It is not the Concept B terminal artwork. When the approved art is supplied,
replace the scalable mark or remove it and supply its PNG sizes under
`assets/icons/hicolor/<size>/apps/org.babydragon.weft.png`.
The desktop ID and Icon stay unchanged.
