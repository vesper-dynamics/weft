# Debugging one session

Use a disposable task with synthetic data. All three files are optional. The shell runs without a logger or recorder.

| File | What it answers |
| --- | --- |
| `--debug` | Which guide won, whether Weft included a previous subject, how many bytes it prepared and whether the worker helped |
| `--trace` | What the model request contained, which text came back, where generation stopped and how long it took |
| External asciinema cast | What the terminal displayed, when it redrew and what a foreground program printed |

## Record a test run

With asciinema installed, run the [recording helper](../scripts/record-session) from the repository root. Replace the example profile with your own path. Pass normal Weft startup options. The helper supplies `--debug` and `--trace` and prints the new directory name under the ignored `logs/` tree.

```sh
./scripts/record-session --bashrc --config examples/local.json
```

Type `exit` to finish. The new directory contains `debug.jsonl`, `trace.jsonl` and `terminal.cast`. The cast shows submitted requests and visible streamed answers, including panel interactions. Worker requests, raw replies and hidden model instructions belong in the sensitive trace. The helper leaves asciinema input capture at its configured setting. Keep credentials out of startup arguments and recorded sessions. Review every file before sharing.

For manual control, including a recording with no payload trace, use the following command and remove any unwanted options. Keep arbitrary input out of the command string.

```sh
mkdir -p logs
run=$(mktemp -d logs/session-XXXXXXXX) &&
  asciinema rec -c "./weft --bashrc --editor examples/editor.json --config examples/local.json --debug $run/debug.jsonl --trace $run/trace.jsonl" "$run/terminal.cast"
```

Use `exit` to finish. Review the session locally with `asciinema play "$run/terminal.cast"`. Asciinema is a separate process. Weft never starts or uploads a recording. Omit `--bashrc` for a clean startup. Omit `--trace` to keep model contents out of Weft's logs.

**Treat the trace and recording as sensitive.** Prompts, selected edits, file excerpts, task receipts, journal data and replies can contain secrets. Casts can show commands as you type, paths, startup output and foreground programs. Leave input capture off in the recorder and avoid entering credentials. Review files before sharing. Keep the originals private and share only the material needed to reproduce a problem.

## Run an automated session

Run [auto-session](../scripts/auto-session) from the repository root after building. It drives a real PTY and writes an asciinema v2 cast using Python's standard library. The example below uses the two local endpoints from [the sample profile](../examples/local.json). Use an absolute configuration path because Weft starts in a fresh directory.

```sh
./scripts/auto-session --preset guided --pace 0.02 --ai-timeout 300 \
  --expect-model gemma4:12b --expect-worker qwen3:4b-instruct \
  -- --config "$PWD/examples/local.json"
```

| Preset | What to expect |
| --- | --- |
| `pure` | Shell and editor checks with fixed test writes. Run with `-- --norc --offline` for a model-free session. |
| `ai` | Discover models, request answers, review and cancel proposals, test Ctrl+G and query a plan before cancelling it. No demo file is written. |
| `investigate` | Six local measurements covering package totals, root capacity, CPU and RSS rankings, boot counts and temperatures. No file approvals. |
| `planning` | A two-step plan, a question about its current step and cancellation. No step executes. |
| `worker` | Send a synthetic 12-line selection problem to the worker alone. The answer must select line 5. |
| `workflow` | Request a new file and an edit. Approve only two predetermined byte transitions and read both results back. |
| `guided` | Run `ai`, `worker` and `workflow` in sequence. Ten checks exercise both model roles. |
| `full` | Default. Combines `shell`, `editor` and `ai`. Does not require a worker or approve model patches. |

Use `--list-presets` to see counts. Omit the worker expectation when choosing a primary-only preset. Model IDs describe the requests sent to your server. These tests do not measure model residency or device placement.

To exercise the inspectors using a configured primary, run the following command. Choose `planning` instead to isolate the slower plan operation. Use the same profile and pace across trials.

```sh
./scripts/auto-session --preset investigate --pace 0.02 --ai-timeout 300 \
  --expect-model gemma4:12b -- --config "$PWD/examples/local.json"
```

To compare the local worker, run the same six questions with the [opt-in profile](../examples/local-worker.json). `--measurement-role` tells the grader which endpoint to expect. The profile controls where Weft sends data.

```sh
./scripts/auto-session --preset investigate --pace 0.02 --ai-timeout 300 \
  --measurement-role worker --expect-worker qwen3:4b-instruct \
  -- --config "$PWD/examples/local-worker.json"
```

The trace and terminal can include process names and PIDs. Boot counts request only priorities. Each traced measurement needs an available collector and one tool-free request with just that observation. The host prints each measured row before one local model chooses a note. The grader compares every row against the request in order.

| Measurement | Checked evidence |
| --- | --- |
| Packages | Manager, installed count and any explicit and dependency counts, including their sum |
| Root capacity | Total, used and available GiB recomputed from bytes, plus the percentage from df |
| CPU and resident memory | Every PID, name, rank and measurement. Recompute MiB from KiB with half-up rounding to two decimals. |
| Boot | Sample size, separate severity counts, unreadable entries and older or partial coverage |
| Temperature | All displayed sensor labels, readings, Celsius units and partial coverage |

A missing collector, unexpected row, local fallback, unsupported selection or mismatch between the note and trace fails the traced scenario. `event.interpretation` records `scope`, `next` or `compare` for accepted notes. Other values name the fallback or unavailability reason. This checks consistency with the sample. It cannot determine which supported note a person would find most useful. With `--no-trace` the runner lacks the raw evidence and skips those comparisons.

The `planning` scenario checks both file criteria in the terminal and the script's exact byte count and permission requirement in the next task question. It never stages or submits a plan command. Use `python3 scripts/replay-test.py` for a disposable, synthetic execution test.

### What proves a pass

The [event checker](../scripts/session_evidence.py) reads only new debug and trace records for each action. A prompt echo, model listing, successful local answer or worker fallback cannot satisfy an inference requirement. An AI step needs a successful operation and request bytes for the right role. With tracing enabled, it also needs matching event metadata, consistent wire sizes and a completed call with final content. The hardware check compares the CPU model number where available and the observed capacity with the reply. It rejects MT/s. The missing-file case requires a fresh observation and no proposal. With tracing it checks one call, no tools, the absent entry and a reply naming the missing file. Wording checks are heuristics and can reject unusual but correct phrasing.

Inspect `report.json` under `results[].operations[]` for operation time, input bytes, answer size and review type. Each traced call adds model, port, role, outcome, output token cap, reasoning effort, schema count, request size, first text latency, reasoning bytes and elapsed milliseconds. Compare like profiles, including the same context budget. First text measures server output and can precede display in a tool-capable round. With `--no-trace`, only debug and terminal checks remain. Model ID and reply checks require tracing.

For `/plan` and `/fix`, the summary separates time to first text and time remaining until completion. The report includes UTF-8 response bytes, first reported reasoning time, first text time, the earlier of those two signals and elapsed time. A missing signal stays null. A call that ends before an answer is shown as `no answer text`. Check `plan_route`, `plan_retry` and the per-call outcomes. A recovered plan records `output_limit` followed by `complete`. The debug event totals both request sizes. Only the last attempt can produce a proposal. These measurements start at the provider call and exclude simulated typing. A long wait before visible text cannot distinguish loading, queueing or internal computation. No profile settings are changed.

### File approval

Selecting `workflow` or `guided` approves creating `hello-weft.txt` with exactly `Hello from Weft` and replacing that text with `Hello again from Weft`. Neither version has a trailing newline. These presets require a fresh run directory. The host checks the canonical directory, single filename, complete old and new contents and on-disk freshness. Any mismatch fails the step. No model-generated command is submitted.

Interactive `/apply` remains available after review. For an independently specified transition, use `/apply --exact` with JSON containing `root` (absolute canonical cwd), `path` (basename), `before` (null for a new file, otherwise complete text) and `after` (complete text). Never generate the approval from terminal output.

### Storage, isolation and flags

- **Private recordings.** Each run creates a mode-`0700` directory `logs/session-auto-YYYYMMDD-HHMMSS-XXXXXX/` containing mode-`0600` `debug.jsonl`, `trace.jsonl`, `terminal.cast`, `terminal.log` (ANSI-stripped transcript) and `report.json` (per-step status, elapsed seconds and artifact paths).
- **Run directory.** Built-in scenarios and temporary history/cache state (`XDG_STATE_HOME`, `XDG_CACHE_HOME`, `HISTFILE`, with `ATUIN_SESSION` unset) run inside `<XDG Documents>/weft-auto-session/<run>/` (resolved from `XDG_DOCUMENTS_DIR`, `$XDG_CONFIG_HOME/user-dirs.dirs`, or `~/Documents`). Custom scenarios can access files outside this directory. Treat them as executable code. The setting `$XDG_CONFIG_HOME` remains intact so Weft auto-loads `~/.config/weft/providers.json`.
- **Failure handling.** By default a failed assertion records `FAIL`, continues the rest of the session so you still get a complete `.cast` and trace bundle, and exits `1` at the end. On a step timeout the runner sends `Ctrl+C` to recover the prompt before continuing. Pass `--fail-fast` to stop on the first failure.
- **Prompt synchronization.** Instead of blind sleeps, the runner waits for Weft's real terminal sequences — `\x1b[?2004h` + `\x1b[?25h\x1b[?2026l` after shell commands, `\r\n\x1b[J` → `\x1b[?2026h\x1b[?25l\r\x1b[J` → `\x1b[?25h\x1b[?2026l` after slash controls, and `\x1b[?2026l` after keystrokes and inline panels.

| Flag | Purpose |
| --- | --- |
| `--measurement-role primary` or `worker` | Grade direct measurements against one role. Defaults to primary. |
| `--expect-model ID` · `--expect-worker ID` | Require the chosen role to participate and check its requested model ID in the trace. |
| `--preset NAME` | Select a preset from the scenarios file (default: `full`). |
| `--cases PATH` | Load a custom JSON scenario file (preset bundle or flat list of steps). |
| `--list-presets` | Print available preset names and step counts, then exit. |
| `--binary PATH` | Weft executable to launch (defaults to `./weft`, then `target/debug/weft`). |
| `--arg VALUE` / `-- ...` | Forward extra startup flags to Weft (do not pass `--debug` or `--trace`). |
| `--workdir DIR` | Override the default `<XDG Documents>/weft-auto-session/<run>/` working directory. |
| `--logs-dir DIR` | Override the parent directory for private session logs (default: `./logs`). |
| `--cols N` · `--rows N` | Override PTY dimensions (defaults to the current terminal size or 110×32). |
| `--pace SECONDS` | Optional per-character typing delay (escape sequences remain atomic). |
| `--timeout SECONDS` | Default timeout for shell and editor steps (default: `15.0`). |
| `--ai-timeout SECONDS` | Default timeout for `/ask`, `/plan`, `/fix`, `/adapt` and `/explain` (default: `120.0`). |
| `--quiet` · `--fail-fast` · `--no-trace` | Disable live terminal mirroring, stop on first failure, or omit `--trace`. |

### Writing custom scenarios

A `--cases` JSON file is either a flat array of step objects or an object `{"presets": {"name": [...]}}` where preset arrays can include other preset names by string. Every string field expands `{workdir}` and `{documents}`.

| Step field | Meaning |
| --- | --- |
| `name` | Label shown in the summary and `report.json`. |
| `command` | Shell line submitted with `\r`; waits for Brush execution and the next fresh prompt. |
| `control` | Weft slash command (`/ask`, `/plan`, `/fix`, `/model`, `/editor`, etc.) submitted with `\r`; waits for commit and post-request redraw. |
| `keys` | Raw keystrokes supporting named tokens; `wait` selects `redraw` (default), `prompt`, `control` or `none`. Optional `pace` and `delay`. |
| `sequence` | Ordered list of sub-actions (`command`, `control`, `keys`, `delay`) evaluated as one logical step. |
| `operation` | Require a successful new event for this verb. Required for keystroke-driven inference. |
| `inference` | Require `primary` or a `worker` probe. Apply to individual actions inside a sequence. |
| `review` · `reply_matches` | Require the host to offer a patch, command or plan. Test an array of regular expressions on the final traced answer. |
| `expect` · `reject` | Multiline regex (string or array) checked against the step's ANSI-stripped output. |
| `expect_raw` | Regex (string or array) checked against the step's raw PTY bytes. |
| `expect_file` | Relative path (string or array) verified to exist inside `{workdir}` without escaping it. |
| `timeout` · `delay` | Per-step timeout override or post-action drain pause in seconds. |

Supported key tokens in `keys`: `<CR>`, `<LF>`, `<Tab>`, `<Esc>`, `<BS>`, `<Up>`, `<Down>`, `<Left>`, `<Right>`, `<Home>`, `<End>`, `<F1>`, `<F2>`, `<Ctrl+C>`, `<Ctrl+D>`, `<Ctrl+F>`, `<Ctrl+G>`, `<Ctrl+K>`, `<Ctrl+L>`, `<Ctrl+R>`, `<Ctrl+S>`, `<Ctrl+U>`, `<Ctrl+W>`, `<Ctrl+X>`, `<Ctrl+Y>`, `<Ctrl+Z>`, `<Alt+J>`, `<Alt+K>`, `<Alt+O>`, `<Alt+Q>` and `<Alt+T>`.

```json
[
  {
    "name": "write-and-ask",
    "sequence": [
      { "command": "printf 'hello\\n' > demo.txt" },
      { "control": "/ask Read file demo.txt and summarize it.", "inference": "primary" }
    ],
    "expect_file": "demo.txt",
    "reject": "(?i)panic"
  }
]
```

## Read the trace

The two Weft logs use exclusive creation with mode 0600. Each stops after 4,096 operations. The trace also stops before a complete record would exceed its 64 MiB file budget. A write failure disables the affected log and leaves the shell running. Each record is written when the operation returns. An abrupt process exit may lose the current operation.

Each trace line contains `trace_schema`, the same `event` as the debug line, and `capture`. Join by `event.sequence`. Use `capture.started_unix_ms` and the call offsets to compare with the cast timeline.

- `event.guide` names the method. `event.guide_route` distinguishes an explicit request, a match, a pinned plan goal, a diagnostic projection, a tool or a follow-up. `event.inspection` indicates a local inspection attempt. The `included_subject` flag marks a prior exchange or a refreshed inventory subject. `inventory_sources` counts the automatically selected sources. `review` records the validated offer kind. `answer_bytes` counts final local chat bytes after protocol marker removal.
- `capture.calls` lists attempts in order. A local answer has no calls. A worker attempt can be followed by a primary attempt, including after a fallback.
- `role`, `port`, `external` and `input_limit` identify the role, destination port, external HTTPS path and budget. Older traces omit `external`. Authentication headers are excluded. See [models and privacy](providers.md). `request_body` is the original JSON string prepared for transport. Parse it as JSON to inspect `messages`. An attempt alone cannot prove the provider received the request.
- `response_text` is decoded assistant text before terminal filtering or structured reply validation. It can include escape characters. View it through a JSON-escaping tool. Transport headers and raw SSE frames are excluded.
- `sanitized_chars` and `redacted_tokens` count cleanup across the operation. A repeated excerpt can contribute to both worker and primary counts. They never include removed text.
- `first_reasoning_ms` records the first nonempty provider reasoning fragment. `reasoning_bytes` counts decoded UTF-8 bytes from `delta.reasoning` and `delta.reasoning_content`. `reasoning_text` stores up to 64 KiB of this separate stream with `reasoning_truncated` indicating clipping. The decoder rejects over 256 KiB per call. These fields describe only what the server sends separately. They cannot quantify unreported computation or token counts. The debug event contains only `primary_reasoning_bytes` and `worker_reasoning_bytes` for these fragments. A cast may show Thinking without the reasoning text. Treat reasoning data as sensitive.
- `start_offset_ms` is relative to the operation start. `first_text_ms` and `elapsed_ms` are relative to the individual call. An interrupted future can leave partial text and a null end time.
- `outcome` describes the call. A complete response can still fail validation or yield a fallback. Check `event.ok`, `event.worker_fallback` and the recording too.

Private editor mode suppresses model payloads for operations begun while it is active (`capture` is null). Metadata continues. Later requests can still include an earlier subject or task after private mode ends. Use a fresh session without tracing for sensitive work. Editor privacy cannot stop an external recorder or change your shell's own history policy.

## Diagnostic grades

For traced investigations, `diagnostic_grades` counts separately verified measurements, model selections and any local scope notes following failed attempts. Unverified dimensions stay out of denominators. A failed inference still fails the step. Compare the call durations alongside these grades. The wire response is a [numbered choice](decisions/0023-numbered-notes.md), while `interpretation` uses stable names.
