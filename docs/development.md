# Developing Weft

Start in the directory containing the root [Cargo manifest](../Cargo.toml). Read [AGENTS.md](../AGENTS.md). Keep one behavior and its check in view. The [architecture](architecture.md) explains ownership, the [invariants](invariants.md) connect behavior to tests, and the [decision records](decisions/README.md) explain the tradeoffs.

## Build a child shell

Use Linux x86_64, a linker, the Rust compiler pinned in [rust-toolchain.toml](../rust-toolchain.toml), Rustfmt and Clippy. The development scripts use Python 3.11 or newer with `tomllib` and `venv`. See [testing](testing.md) for optional installed programs. Ordinary execution needs no configured provider.

```sh
git status --short --branch
git log -5 --oneline
. ./scripts/toolchain.sh
cargo build --workspace --locked
./target/debug/weft --offline --norc
```

Use `exit` to return to the parent shell. Try `/help plan` and `/plan local pwd`. Review the step, press Ctrl+X, edit it if desired and submit with Enter. Inspect `/verify #1`. A staged step alone has no execution receipt.

Rustup can select the exact compiler from the pin. If an offline machine already has the same version under `stable`, sourcing the helper selects that matching alias for this process. Build, check and fetch scripts source it automatically. Explicit `RUSTUP_TOOLCHAIN` settings take precedence. Compare `rustc -V` with the pin before reporting toolchain-specific results.

Use `./scripts/fetch-shell` once to populate a connected machine's Cargo cache if needed. A primed cache supports `CARGO_NET_OFFLINE=true ./scripts/check`. Keep `Cargo.lock` under review. Add a dependency in the workspace table and inherit it in its owning package. Recheck the graph and regenerate notices with `python3 scripts/notices.py` after resolution changes.

## Find a small change

```sh
python3 scripts/context.py
python3 scripts/context.py --find receipt
python3 scripts/context.py handoff
python3 scripts/context.py handoff --source
python3 scripts/context.py --find history --json
```

A topic names a behavior, its source files and a focused check. The manifest reports the exact UTF-8 size of each Markdown bundle, including headers and the check command. `--source` prints one bundle. The tool never runs the check or calls a provider. Search matches a literal case-insensitive substring in names, descriptions and module paths. For deeper exploration use local source search and the relevant test. Tests, compiled skill Markdown and documentation are read separately.

### Example investigation of a missing plan receipt

1. Start with `handoff`. Identify the transition from a staged step through `SubmittedLine` to the next Brush status.
2. Read `workflow` in [pty-test.py](../scripts/pty-test.py). Reproduce with a synthetic command in the disposable HOME. Assert both the actual text and the absence of a receipt after cancellation.
3. Consult `ledger` only for recording or validity changes. Run `cargo test --locked --manifest-path ../bd-praxis/Cargo.toml` to isolate task behavior.
4. Rebuild the host before a direct PTY run. Run `cargo build --locked && python3 scripts/pty-test.py` and then the whole suite. Record the evidence and any gaps in the [handoff](../HANDOFF.md).

For a new module, edit [context_topics.py](../scripts/context_topics.py). Plain names map to `../bd-editor/src`, `@` to `shell/src` and `core:` to the local `src`. Other prefixes select sibling libraries. See `ROOTS` in [context.py](../scripts/context.py). The editor-only entry point `python3 scripts/editor-context.py` uses the same catalog. The checks require a header, full coverage of Rust modules under all registered source roots, a 16 KiB cap per topic and a 300-line cap for editor topics. Search arguments never select arbitrary files.

## Read or navigate the code

Open the root manifest with a Cargo-aware editor. Rust-analyzer can use Cargo metadata directly. Use the same compiler environment as the terminal. Start with Go to Definition on `Editor::handle`, `Task::record` or `Budget::build` and Find References on the corresponding return type. A language server is optional. To check project discovery and build local public API documentation, run

```sh
cargo metadata --no-deps --format-version 1 --locked --offline
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --no-deps
```

Open `target/doc/weft/index.html` for the library. The shell binary shares its name, so [private shell docs](testing.md#repeatable-checks) use a separate output directory. The [style guide](coding-style.md) defines the terms used in code reviews.

## Finish a change

Use `./scripts/check` for normal work and `./scripts/build --release` to atomically refresh the ignored local executable. Run `./scripts/check --release` to exercise the default and standalone builds together. See [testing](testing.md) for the full matrix, local archives and performance probes. A passing replay covers the interaction contract. Live provider quality and physical terminal behavior require their own evidence. Keep private captures out of the repository. Turn a useful observation into a minimal synthetic regression.
