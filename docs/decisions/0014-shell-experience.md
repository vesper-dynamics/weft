# 0014. World-class pure shell and line editor experience

**Status:** Implemented

## Problem

Even with Brush execution, the CRDT draft buffer, `bd-search`, and inline Ratatui panels already in place, everyday daily-driver shell ergonomics had clear gaps:

- Recall defaulted to a 512-entry in-memory window, re-read full JSONL files on each prompt, and stopped collecting at 8 MiB instead of compacting.
- `Up`/`Down` walked history without filtering by the already-typed prefix, and the local register held only one kill entry.
- Lexical syntax highlighting used fixed colors (ignoring `/theme`), dropped styling completely while typing unclosed quotes, and did not highlight matching brackets or auto-indent multiline shell blocks.
- Vi/Helix modal subsets lacked counts, character-find (`f`/`F`/`t`/`T`), operator+motion, text objects, and `DECSCUSR` cursor shape feedback.
- Clipboard lookup hardcoded `/usr/bin/*` with no remote OSC 52 fallback, and Kitty/OSC 133 protocols stayed off even on modern terminals.
- Tab completion relied solely on strict prefix matches from Brush with generic labels and no interactive filter mode.
- Common shell workflows — jumping to frequent directories, recalling parameterized command snippets, decoding POSIX signal exits, getting notified after long jobs, and using a zero-fork prompt — required external plugins.

## Decision

Upgrade the standalone pure shell (`bd-editor` + `weft-shell`, with zero AI dependency) while preserving every existing ownership, privacy, and explicit-submission boundary:

1. **High-capacity recall, prefix navigation, kill ring and incremental storage:** Raise `History` to 50,000 entries / 16 MiB, add prefix-filtered `Up`/`Down` recall, add a 16-entry kill ring (`Alt+O` `YankPop`), compute frecency-ranked directories directly from recorded history (`History::directories`), add O(delta) incremental JSONL reads with atomic compaction, and provide `/editor persist on|off` (which creates `$XDG_STATE_HOME/weft/history.jsonl` with `0700`/`0600` permissions and auto-attaches on future interactive launches unless `--clean`, explicit `--editor`, `private`, or `ATUIN_SESSION` applies).
2. **Theme-aware resilient syntax highlighting & structural editing:** Match lexical colors to `bd_ui::Theme` (respecting `NO_COLOR`), fall back to a read-only lexical scan on unclosed quotes so typing never flashes unstyled, highlight matching bracket pairs, auto-indent multiline shell block continuations outside quotes, expand `Alt+T` progressively (`word -> pipeline -> whole draft`), and add `Alt+Q` literal quote cycling.
3. **Rich Vi/Helix modal editing, cursor shapes, portable clipboard and terminal detection:** Support numeric counts, `f`/`F`/`t`/`T`/`;`/`,`, operator+motion, inner/around text objects, `r`/`~`/`D`/`C`/`S`/`s`/`o`/`O`/`gg`/`G`, and `DECSCUSR` cursor shapes (reset before submission and on lease drop). Resolve `wl-copy`/`wl-paste`/`xclip`/`xsel` via `PATH` with write-only OSC 52 fallback for SSH/minimal terminals. Auto-detect Kitty keyboard and OSC 133 support on modern terminals (`ghostty`, `kitty`, `WezTerm`, `foot` outside multiplexers) when unset in `editor.json`.
4. **Contextual fuzzy Tab completion & `Ctrl+F` live menu filter:** Add read-only, non-evaluating completion providers for Git subcommands/refs, `/proc` processes (`kill`/`pkill`), `~/.ssh/config` hosts, redacted `$ENV` variables, file size/type metadata, and fuzzy filename fallback, plus case-insensitive fuzzy ranking and `Ctrl+F` interactive filtering inside any multi-candidate `Menu`.
5. **Inline frecency directory jumper, parameterized snippets, telemetry and optional native prompt:** Add `Alt+J` (frecency directory picker staging `cd -- <quoted-path>` into the draft for explicit Enter), `Alt+K` (private `$XDG_CONFIG_HOME/weft/snippets.json` library with `Ctrl+S` save, `Ctrl+D` delete, and `{{placeholder}}` auto-selection), POSIX signal decoding and opt-in OSC 9 long-job notifications (`/editor notify <secs|off>`), and an optional zero-fork built-in prompt (`/editor prompt native`) reading `.git/HEAD` directly.

## Tradeoffs

- Auto-persistence stays opt-in via `/editor persist on` (or an existing private XDG history file) rather than writing to disk unconditionally on first launch, keeping disposable homes and explicit `--editor` profiles private by default.
- `Alt+J` stages `cd -- <path>` into the editable draft instead of mutating Brush's working directory directly from a panel, preserving the invariant that only physical Enter submits shell commands.
- Contextual completion providers stay strictly read-only (no `git` or shell subprocesses) and redact values of secret-looking environment variables.

## Observable checks

- `cargo test --locked --manifest-path ../bd-editor/Cargo.toml` verifies prefix recall, kill-ring cycling, frecency ranking, Vi counts/find/text objects/cursor shapes, and `Ctrl+F` live menu filtering.
- `cargo test --locked -p weft-shell --no-default-features` verifies partial syntax highlighting, bracket matching, quote toggling, continuation indentation, OSC 52 encoding, SSH/env completion privacy, snippet placeholder selection, signal telemetry, and native prompt rendering.
- `scripts/editor-test.py` (`shell_experience`) verifies `/editor persist on` across sessions, `Alt+Q`, prefix `Up`, `Alt+J` directory staging, `Alt+K` snippet save/recall with `{{placeholder}}`, `git` completion, and `/editor prompt native` inside a real controlling PTY.
