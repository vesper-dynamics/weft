# Task guides

Weft ships 32 small procedures. Use `/skills` to browse their purposes. The upper group can inspect a local source. The other guides supply a method without reading your machine.

| Try | What happens |
| --- | --- |
| `/skills graphics` | Read the method and see how to get local evidence. |
| `/inspect graphics` | Read a fresh inventory without model inference. |
| `/ask @graphics What adapters are present?` | Select the graphics guide and inspect the local devices. |
| `/ask Are they both being used?` | Refresh graphics activity after a graphics question. A single sample may miss bursts. |
| `/ask How many errors are in my system logs?` | Count errors and warnings separately in the latest 40 visible entries at priorities 0–4 from this boot. |
| `/plan @project Make a new folder with three notes` | Use the project procedure for a plan you can review. |
| `/adapt @python Use a virtual environment` | Choose a different procedure for one revision. |
| `/edit @workspace Create a temporary directory` | Propose a command using the workspace procedure. |

Type `@` after `/ask `, `/plan `, `/edit ` or `/adapt ` and press Tab to complete a name. `/skills bltth` suggests similar names. Reading a guide or browsing matches cannot launch an inspection.

## Local file plans

Try `/plan Create a greeting script welcome.sh` or `/plan Create a minimal demo with welcome.sh and Guide.md`. Weft takes one short greeting from the local model and quotes it as data. For `/plan @project Create a folder here with three notes` the model may describe the directory and each file as literal lines. Rust creates the commands and their checks. Extra constraints, other parents and larger projects can use the general plan format. Review the entire proposed command before submitting each step.

## Inventory answers

With a configured local model, an explicit local inventory question can combine CPU, memory and graphics. Weft gathers them before asking the model for one answer. The `hardware` guide explains how to interpret the fields. A missing observer yields a gap. Ordinary questions can still call tools as needed. See [guided questions](decisions/0019-guided-questions.md).

With a local model, try `/ask Show my top 3 processes by memory` or `/ask Show my root filesystem usage`. These [direct measurements](decisions/0022-diagnostic-notes.md) collect one scoped sample and omit old dialogue and tool schemas. The host displays the numbers and units. A local model selects one supported note. The primary handles selection unless the profile explicitly routes direct measurements to the worker. Use `/inspect measure memory 3` or `/inspect measure root` for the same readings with no inference. The reply stays out of later chat. For current boot counts only priority fields are requested. A pinned `@boot` investigation can include actual journal messages.

Without a selected model, recognized inventory questions use local summaries. Explicit `--offline` disables inference controls. In either case `/inspect ID` reads a current local source.

| Question | Observer and scope |
| --- | --- |
| How much RAM and what CPU does this machine have? | `memory` supplies observed module capacity, coverage and kernel total. `cpu` supplies model, logical CPUs and topology. DIMM transfer rates are omitted. |
| What is my system information? | `system` shows CPU, distribution, kernel, observed module and kernel memory, swap and root space. A distro identity lookup reads only os-release. |
| Tell me about the RAM in this computer. | `memory` keeps observed modules, kernel total, available memory and swap separate. |
| What GPUs do I have? | `graphics` reports visible DRM cards, PCI identity, driver and VRAM. A family name can cover several products. |
| Which 5 processes use the most CPU? | `processes` shows PID, process name and lifetime CPU percentage. Use a numeral to request a count, e.g. `top 5 processes by CPU`. For RAM, RSS is shown in MiB. |
| What USB devices are connected? | `usb` enumerates sysfs devices including root hubs. Names are optional, with at most 32 entries displayed. |
| Is a game controller plugged in? | `gamepad` checks Linux joystick nodes and udev joystick tags. Virtual interfaces can appear and unidentified hardware may be present. No input events are read. |
| What is the temperature of my CPU and GPU? | `thermal` shows labeled hwmon temperature channels in °C, up to 48 readings. Missing channels cannot establish that a device is cool. |
| What local inference servers are running? | `servers` lists recognized process names, counts and TCP listening ports when ownership is visible. No API requests, arguments or addresses. |
| How long did my system take to boot? | `boot_time` uses systemd startup phases. This differs from uptime and desktop readiness. |
| What kernel am I running? | `kernel` reads the running release. |
| Show my partition layout and mount points. | `layout` reads a bounded lsblk tree including mount paths. The separate `filesystem` observer reads root usage. |
| Enough available memory for a 32B quantized model? | `memory` shows the estimated host RAM margin or shortfall for 4-bit and 8-bit weights alone. Cache and runtime overhead depend on the workload. |

CPU and resident memory are separate `ps` samples, each capped at ten rows. The CPU percentage averages CPU time over process lifetime and may exceed 100%. It cannot show instantaneous load. Shared pages can appear in multiple RSS totals. No process arguments are requested. Analytical questions can send the two bounded snapshots to a configured local provider.

## What enters a request

The catalog has a short label, match phrases and one procedure per topic. A whole-phrase match can choose a guide automatically. Outside the explicit inventory grammar, tied leaders in local guide matching require a choice. An explicit guide takes precedence. A plan retains its explicit guide in the original goal. A specific revision can override it for that request. `/plan context` shows the bounded revision packet.

At most one pinned guide enters a planning, revision or edit prompt. For `/ask` with a configured local model, Weft provides a bounded loopback tool loop (`inspect_host`, `read_guide`, `shell_context`, `propose_command`) so the model chooses which observers or guides to consult without running arbitrary commands. Any command suggested via `propose_command` is Brush-validated and queued for explicit `Ctrl+X` staging. `/ask` retains up to four recent `/ask` exchanges in bounded session memory (oldest pairs dropped first to fit the packet budget) and clears it on `/forget`, provider switches or pausing inference. Explicit `@guide` pins still pre-load that guide and its inspector up front. Earlier foreground output and shell history stay out.

When no model is configured, “What shell am I running?” and recognized local inventory questions are answered directly from local measurements. An external HTTPS request always includes only the explicit question and static guidance with its selected model name—never tools or session memory.

The inference guide explains how to distinguish configured and resident models. No live model inventory is collected. In particular, a worker profile or a successful worker probe cannot establish which accelerator currently holds a model.

## Changing one guide

1. Locate the ID and matching phrases in [the catalog](../../bd-context/src/skills.rs). Edit the corresponding file under [guides](../../bd-context/src/skills/guides/). Keep summaries within 72 bytes and each procedure within 512 bytes. The files are compiled into Weft. A release rebuild picks up changes.
2. Explain what to observe, how to interpret it and where the evidence ends. Add a matching question and a near miss. Confirm ambiguous wording still defers to the user.
3. For new data collection, review the fixed [host observer](../shell/src/inspect.rs) separately. A guide cannot authorize an executable, add arguments or grant access to data. Verify scope, omissions, units, failure behavior and privacy with synthetic observations.
4. Run `cargo test --locked --manifest-path ../bd-context/Cargo.toml --features guides` followed by `cargo test --workspace --locked`. Use `python3 scripts/replay-test.py` to check which guide actually reached the provider. For cross-module changes run `./scripts/check`.

See [debugging](debugging.md) for the difference between a selected guide, an attempted inspection and a model request.
