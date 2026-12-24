# Models and privacy

Start with `./weft --offline --bashrc` to run a shell with inference disabled for the entire process. Weft skips provider settings, including `WEFT_MODEL` and `WEFT_PORT`. Editing, completion, shell commands, history, `/help`, `/inspect`, `/find`, `/around` and manual plans still work. Ctrl+G leaves the draft alone. Startup scripts, history tools and programs you run keep their normal network access.

A plain `./weft` starts without a selected model unless the launch environment names one. It can answer some inventory questions locally. No startup mode polls a model server or loads a model. Unknown programs get normal shell errors. Mistyped slash controls stay editable under the [path rules](editor.md#slash-controls-and-paths). A typo never triggers an automatic model request.

## Configure a session

Start with the [local worker example](../examples/local.json) or choose models at the prompt. The example below assumes a shell launched with `./weft --allow-cloud` in a private directory. Replace the sample model names and reserved example domain. Supply any credential through the launch environment before starting Weft. Enter only its **variable name** in Weft.

```text
/model local-model
/configure add remote https://provider.example/api/v1 remote-model WEFT_REMOTE_KEY
/configure list
/configure save providers.json
/configure use remote
/ask Explain how a Bash pipeline reports its exit status.
/configure use local
```

The save happens while `local` is active. This keeps the next launch local by default. Use a new filename. `./weft --config providers.json` loads the file with external entries locked. `./weft --allow-cloud --config providers.json` permits selecting them. The [two-provider template](../examples/providers.json) shows the file format. There is no automatic fallback to another provider.

| Control | Effect |
| --- | --- |
| `/configure` | Open [draft settings](interfaces.md#edit-and-save-settings). Ctrl+S applies the draft. Ctrl+C discards it. |
| `/model pick` | Filter configured provider and model pairs locally. Enter chooses a pair for the draft. |
| `/configure list` | Show names, models, base URLs, the active star and external permission. No request. |
| `/configure add NAME URL MODEL [KEY_ENV]` | Register a distinct session entry. Choose it separately. |
| `/configure use NAME` | Switch and forget the last guided subject. Reset worker state and journal permission. The active plan stays in memory. |
| `/model NAME` · `/model list` | Change the active provider's model, or query a loopback server (`GET /v1/models`) on demand. `/model` and `/status` show the current destination, latency and budget information. |
| `/configure remove NAME` | Remove an inactive session entry. |
| `/configure save NEW_FILE` | Write a new 0600 JSON file relative to the shell directory or at an absolute path. The parent must exist. Paths are literal, including spaces. Existing files are protected. |
| `/configure off` and `/configure on` | Pause and resume inference. Clear the guided subject and worker permission. Neither overrides `--offline` or an invalid startup profile. |

Press Tab after `/configure ` for actions or after `/configure use ` for names. `/help configure` is available offline. Saving includes configured models, limits, timeouts, any local worker and key variable names. It omits an empty initial model slot, arbitrary source fields, session permissions, tasks and history.

## Generation settings

The default primary output budget is 4,096 tokens. Set `limits.generation_tokens` for all named providers in a profile. An individual `output_tokens` overrides it. The worker defaults to 1,024 independently. The accepted range is 64–32,768. Leave room in `context_tokens` for the prompt and 256 framing tokens. A request that cannot fit fails before transmission.

Under `/configure` → Models or Worker, edit **Output tokens** and **Reasoning effort**. Press Ctrl+U to clear a field. A blank effort omits `reasoning_effort` entirely. The explicit values `none`, `minimal`, `low`, `medium` and `high` require server and model support. Weft never guesses effort support or switches providers on failure. Ctrl+S applies the draft until exit without saving. Save providers creates a new provider profile and [applies the entire draft](interfaces.md#edit-and-save-settings). `/status` and `/status ui` show the current endpoint limits, session memory count and worker state. The last primary packet includes its original wire limit, system, request, observation, task and framing costs, cleanup counts and separate reasoning byte counts. A local answer costs zero wire bytes and can leave a prior packet visible. Use `/forget` to clear session memory. Local HTTP failures select fixed hints from a bounded response prefix. Weft never displays the raw error body.

The [opt-in worker example](../examples/local-worker.json) enables `"diagnostics": true` inside `evidence_worker`. This switch applies only to the six [direct measurements](decisions/0022-diagnostic-notes.md). It can expose process names and PIDs to this second server. It grants no access to journal messages. Check `/worker` for the active setting. Editing the worker's model or destination clears this consent. The example sets the worker's own output ceiling to 512 tokens for all its operations. Note selection uses at most ten seconds and never retries on another endpoint.

The evidence worker has its own effort setting. For a compatible reasoning model, try `"reasoning_effort": "none"` or `"low"` in `evidence_worker` and compare `/worker test` latency and selection accuracy. Leave the field blank for servers that reject it.

A provider may charge reasoning against the output budget. When it streams a separate reasoning field, the spinner can show **Thinking** before the first answer text. A cutoff before an answer suggests increasing output space or reducing effort. A cutoff always rejects a proposed edit or plan.

### Local operation limits

The [local example](../examples/local.json) keeps a 4,096-token primary ceiling. Set `operations` under a loopback primary in the JSON profile. Each entry requires `output_tokens` and optionally accepts `reasoning_effort`. An omitted effort inherits the endpoint setting. The example leaves effort unspecified for provider compatibility. The settings editor preserves these overrides when saving.

| Entry | Example cap | Applies to |
| --- | ---: | --- |
| `plan` | 3,072 | A new general or project plan |
| `file_plan` | 1,024 | A greeting script with optional Markdown instructions |
| `plan_retry` | 1,024 | One fresh planning attempt after a thinking cutoff |
| `diagnostic` | 768 | One note selection on the local primary |

A cap can only lower the endpoint allowance. Without `plan_retry` there is no second planning request. A retry requires a separate reasoning stream, a length cutoff before answer text, time remaining and at least 64 tokens left after charging the first cap in full. Both attempts share the primary deadline and output ceiling. The second input is charged separately. The model sees the original goal and a shorter instruction, with no partial answer or reasoning. Cancellation, malformed output, an answer cut short, `/adapt`, workers and HTTPS never use this path. Remove `operations` to restore the original limits.

## What leaves the editor

These rules describe **Weft's own model requests**. A loopback service can itself forward data elsewhere. Use a trusted server and profile. External mode displays CLOUD when space permits and prints the destination when a request starts.

| Action | Loopback provider | External HTTPS provider |
| --- | --- | --- |
| Ordinary shell input, errors, F2 and all workspace panels, completion, history browsing, `/help`, `/inspect`, `/find`, `/around`, `/verify`, manual plans, `/plan context` | No model request | No model request |
| `/ask QUESTION` or Ctrl+G on an empty prompt followed by submission | Question, fresh matching hardware sources, one [diagnostic projection](decisions/0020-local-diagnostics.md) or just the requested directory basename. Direct diagnostic questions send package totals, root capacity in bytes and GiB, at most twelve temperatures, boot counts without message text or up to ten process names with PIDs and one metric (RSS in KiB and MiB or CPU percentage). The measurement and available notes go to one loopback endpoint. The primary is the default. With `evidence_worker.diagnostics` enabled the worker receives the question, data and notes alone. These measurements omit tools and previous dialogue, and their replies stay out of session memory. Other questions may include up to two relevant pairs from the last four exchanges and loopback tool outputs (`inspect_host`, `read_guide`, `shell_context`, `read_file`, `search_files`, `git_status`, `git_diff`, `propose_patch`, `propose_command`) requested by the model. | Explicit question only. No tools, automatic inspection or session memory. |
| `/ask @task [@GUIDE] QUESTION` | Active goal, constraints, current intended command, verification text and check kind (including byte count and owner execute requirement for exact files), status counts, verified step numbers, unresolved prior step numbers by status, priority gap and execution number, latest attempt summary including whether the command was edited, up to two findings and requested tool results. Isolated from ordinary chat memory. | Blocked |
| `/fix [NOTE]` | Last shell command, exit status, optional note and loopback workspace/host tools. For a literal `cat NAME`, the host checks current entry metadata in cwd without following a symlink or opening the file. If that entry is absent, bare `/fix` sends just the command, status and fresh metadata result for one explanation, isolated from dialogue and review tools. A note retains the broader investigation path. Leading-space commands and private-mode commands are excluded. Foreground output is never attached. | Blocked |
| `/edit INTENT`, `/plan GOAL` or `/explain COMMAND` | Explicit text. A configured local planning retry can send the goal twice. | Explicit text |
| Ctrl+G on an existing draft | Instruction and selection, or the whole draft if nothing is selected | Blocked |
| `/explain` without arguments | Pending proposal or focused command | Blocked |
| `/adapt` | Request, bounded goal, constraints, findings, focused step and execution receipts. Preview locally with `/plan context`. | Blocked |
| `/research` | Bounded file excerpts and question. Large result sets may go to the configured worker first. | Blocked |
| `/worker test` or journal selection | Synthetic probe, or grouped boot messages and question after `/worker journal on`. The primary can receive a journal sample even with worker selection off. | Worker paused |

The intended step, findings and verdict text can contain private data. Inspect the plan before using `@task`. Masking is best effort. The optional journal worker receives a question and candidate observations, without the Praxis packet. A sensitive model trace can still record the primary exchange. `/forget` clears ordinary recall and leaves the task ledger intact.

Requests also contain the model name, generation settings, Weft's system instructions and at most one compiled task guide. A bearer token, when configured, goes to the selected HTTPS endpoint as an HTTP header. Text you include yourself can contain secrets. Explicit text and task receipts retain credential-like strings and meaningful whitespace. A selection recalled from history is still text you can explicitly send. Foreground output, the history database, the environment and the terminal screen are never automatically attached. A local inspection can include mount paths, process names, journal content or device metadata. Use `/inspect ID` for local-only inspection.

All model requests pass through the [context boundary](decisions/0011-context-hygiene.md) before measurement. It removes terminal sequences and invisible formatting controls and normalizes line endings. Automatic observations, including worker excerpts, also lose trailing whitespace and excess blank lines. Weft masks common API token formats, bearer headers, PEM private keys and password or token query parameters. This is defense in depth. A secret can span excerpts or use an unknown format. Inspect sensitive sources before sharing. Compacted host observations retain JSON structure and mark partial coverage.

`/editor private on` clears editor recall, pauses its collection and suppresses model payload tracing. It does not disable inference or prevent external recording. `--debug` stores metadata. `--trace` stores actual request bodies, decoded replies and a bounded prefix of any separate provider reasoning locally. HTTP headers are excluded. See [debugging](debugging.md) before sharing a trace or cast.

## Compatibility and credentials

- Loopback uses `http://127.0.0.1:PORT/v1`. Only this destination is accepted for the optional evidence worker. HTTPS uses a DNS name or IPv4 host, optional port and a path ending in `/v1`. Weft appends `/chat/completions`. Both paths expect OpenAI-compatible streaming text, a normal stop and a completion marker.
- The HTTPS transport needs `/usr/bin/curl` and system CA trust. It ignores curl startup files, proxies and redirects. The request and optional bearer header travel through a private stdin pipe. The helper receives a cleared environment. The original launch environment can still be inherited by other programs run in your shell.
- Use only trusted configuration with `--allow-cloud`. A profile chooses which named launch variable is sent to which host. Use an uppercase variable name. Changing a Brush variable after launch does not update the parent process environment. Never type a raw token into the prompt, URL or profile.
- Profiles up to 64 KiB support up to 32 providers. Each entry can set `context_bytes`, `context_tokens`, `output_tokens` and `timeout_seconds`. The top-level timeout overrides the default provider. See [generation settings](#generation-settings) for output and effort precedence. The importer validates every provider. An invalid profile or a locked external default disables inference while keeping the shell usable.
- Go profiles share the named-provider structure. Native Anthropic protocol, OAuth, credential references, inline keys, authenticated HTTP loopback and remote workers are unsupported. There is no automatic migration.
