# The Weft editor

Start with `./weft --offline --editor examples/editor.json`. Add `--bashrc` for your usual prompt and startup functions. The editor also works with no profile. Type `/editor` to inspect session settings or `/editor ` and Tab to explore them. Nothing in the editing loop needs a provider.

## Prompt events

The prompt and panels wake on terminal resize. Weft updates writable `COLUMNS` and `LINES` on entry and after size changes. Brush owns the job table. When the prompt is idle, completions and stopped jobs appear above the current draft. A direct `exit`, `exit N` or empty Ctrl+D warns once about stopped jobs. Check `jobs` or `fg` before repeating the exit. Compound commands stay under Brush control.

Weft emits OSC 7 with an encoded working directory and the local hostname at each interactive prompt so terminals inherit the current directory in new tabs and splits. With `markers` enabled, Weft also emits OSC 133 prompt, input, command and exit markers. Leave `markers` disabled if OSC 133 markers interfere with your terminal or recording.

## Looking up a command or a key

Press **F2** for the [workspace](interfaces.md) or use `/help browse` to search the command and key guides. Escape backs out and Ctrl+C closes the workspace. Both the editor and the reference work offline.

Type `/help` at a fresh prompt. Each command appears once in the index. Follow it with a topic, as in `/help plan` or `/help editor`. Both `/help plan` and `/help /plan` work. Type `/help ` and press Tab to browse, or narrow the list first with `/help pl`.

| What you want to do | Where to look |
| --- | --- |
| Learn everyday shortcuts | `/help keys` |
| Find the shortcut for an action | `/help undo`, `/help copy` or `/help paste` |
| Understand a particular key | `/help Ctrl+R` or `/help Alt+E` |
| Move, select text or manage drafts | `/help move`, `/help select` or `/help drafts` |
| Recall a command or accept a suggestion | `/help history` or `/help completion` |
| Learn normal mode keys | `/help vi` or `/help helix` |

Press **F1** while editing to print the shortcut guide above the same draft. You can keep typing immediately. Your selection, history search, completion menu and pending proposal stay in place. Submitting a slash command opens a new prompt and expires a pending proposal. If your terminal intercepts F1, use `/help keys` at a fresh prompt.

The guides use your current bindings. For Ctrl+G, hold Ctrl, tap the lowercase g key, then release Ctrl. A comma separates alternatives. Help works offline, honors `NO_COLOR` and adjusts to the terminal width each time you open it.

## A command stays editable until Enter

1. Type `printf '%s\n' one | sort`. Press Alt+L to select the last pipeline stage, then type `sort -u`. Alt+T selects a single shell token, including quotes. Both use Brush's tokenizer.
2. Press Alt+S to save an alternative. Edit, then Alt+N to rotate between it and your current draft. Up to eight snapshots live for this prompt. Cycling is an undoable human edit.
3. With a configured provider, select a token and press Ctrl+G. Your draft stays parked while you type an instruction. Enter sends the selection and the instruction. With no selection it sends the entire draft. Ctrl+C restores the original without sending. Ctrl+G on an empty line starts `/ask`.
4. Inspect the removed and proposed text, the assembled command and any review hints. Brush checks the reassembled command locally. Ctrl+X applies an offer only to its original draft and revision. A new slash control retires the previous offer. Typeahead during `/edit` also invalidates it. Ctrl+O undoes the assistant's change while preserving later human additions. Only a fresh Enter can submit.

The full assembled command is displayed on your terminal. Selection limits what goes into the model request. Syntax checks cannot establish that a command is appropriate. Review expansions, redirects and side effects yourself. Commands run through the normal Brush session.

## Default keys

| Keys | Effect |
| --- | --- |
| F1 | Show the shortcut guide without submitting or replacing your draft. |
| Left, Right · Ctrl+B/F | Move by grapheme. Right at the end accepts a visible suggestion. |
| Alt+B/F · Ctrl+Left/Right | Move by whitespace-delimited word. Forward at the end accepts a word of the suggestion. |
| Ctrl+A/E · Home/End | Start or end of the draft. |
| Up/Down · Ctrl+P/N | Navigate logical lines, then recall history (prefix-filtered when text is typed). Down past the newest entry restores the prior text and cursor. |
| Ctrl+J, Alt+Enter, Shift+Enter | Insert a newline. Enter on unfinished shell input splits at the caret and auto-indents block openers outside quotes. |
| Ctrl+Delete, Ctrl+Backspace, Alt+Backspace | Cut a word forward or backward. Ctrl+W also cuts backward. Some terminals send ordinary Backspace for Ctrl+Backspace. |
| Ctrl+T | Transpose adjacent graphemes. |
| Alt+. | Insert the last word from recall with its original quoting. Repeat to cycle backward through older commands. |
| PageUp, PageDown | Move ten draft lines, a visible history page or eight workspace rows. |
| Tab, Shift+Tab | Extend a shared prefix, then cycle Brush or contextual completions (Git, processes, SSH, env, fuzzy files). Press Ctrl+F inside a multi-item menu to live-filter. Escape or Ctrl+C restores the initial text. |
| Shift+arrows · Ctrl+Space · Alt+A | Extend selection, toggle the mark, select all. Escape clears the mark. |
| Alt+T · Alt+L · Alt+Q | Select token (repeat to expand to pipeline stage and full draft), select pipeline stage, or cycle bare/single/double quotes on the token. |
| Alt+Y/D/P/O | Copy, cut, paste and cycle earlier kill-ring entries (Alt+O after Alt+P) via the 16-slot session ring. Ctrl+U/K/W kill to start, end or previous word. |
| Alt+C/V | Copy a selection or paste via the system clipboard (with write-only OSC 52 fallback for copy). |
| Ctrl+Z or Ctrl+_ · Ctrl+Y | Undo or redo a human edit. |
| Ctrl+R | Search history. Up, Down or repeated Ctrl+R moves the highlight. Enter recalls the highlighted text for editing. Escape or Ctrl+C cancels. |
| Alt+J | Jump to a frequent visited directory (fuzzy picker stages `cd -- <path>` for Enter). |
| Alt+K | Open saved command snippets (Enter inserts and selects `{{placeholder}}`, Ctrl+S saves current draft, Ctrl+D deletes). |
| Alt+Space | Expand a configured abbreviation before the cursor, such as `ll` in the example. |
| Alt+E | Open the draft in `VISUAL` or `EDITOR`. A successful edit returns to the prompt. |
| Ctrl+L · Ctrl+C · Ctrl+D | Clear screen, interrupt, delete forward or signal EOF on an empty line. |

Use Alt with a lowercase letter. Legacy terminals usually encode Alt as Escape followed by a key. A standalone Escape waits up to 40 ms for that second byte. Overrides in your terminal may take priority.

## Slash controls and paths

Control completion works at the cursor. Try `/ask @gr` with a question already typed after the guide, or complete a subcommand of `/plan`, `/worker`, `/verify`, `/find` or `/research`. Path positions use Brush filename suggestions. The inspection itself still reads literal paths. History insertion is unavailable in the assistant instruction editor.

Type `/the` and press Tab to complete `/theme`. Use `/help theme` for the keys. A mistyped single name such as `/confg` at column one stays in the draft with a local suggestion. Edit it or press Ctrl+C. Weft never submits the suggestion, starts inference or adds the typo to command recall.

The check applies only to simple names with letters, digits, underscores or hyphens. A leading space forces shell input. Existing paths, inaccessible paths, nested paths and shell expansions keep their usual shell behavior. Recognized controls at column one are reserved.

## Preferences

Open `/configure` → Editor for session changes, including individual key bindings and abbreviations. Save editor creates a new file for `--editor` and [applies the whole draft](interfaces.md#edit-and-save-settings). Choose `/theme` or `/editor theme` for a live panel preview. The top-level `theme` property accepts `vesper`, `aurora`, `ember`, `matrix` and `mono`. The [Matrix profile](../examples/matrix.json) sets only the panel theme. This setting leaves the shell prompt under the control of your configuration.

`/editor mode emacs` is the default. `/editor mode vi` and `/editor mode helix` provide shell-oriented modal keymaps with `DECSCUSR` cursor shapes (beam in insert, block in normal, underline in visual/select). Both begin in insert mode on each prompt; Escape enters normal mode. Both support numeric counts, `h j k l`, `b w e`, `0 ^ $`, `gg G`, `f F t T ; ,`, `i a I A o O`, `r ~`, `v`, `y d c p`, `u U`, and `/`. In Vi, operators compose with motions (`dw`, `cw`, `d$`, `df/`, `dd`, `cc`, `yy`, `D`, `C`, `S`, `s`) and inner/around text objects (`ci"`, `di'`, `diw`, `da(`). In Helix, `x` selects the current logical line and `w` selects to word end. Bracketed paste always inserts literal data.

Choose `/editor menu columns`, `list`, `description` or `ide`. Whenever a completion menu is open, Enter accepts the highlighted item into the draft. Press Enter again to submit. A single match inserts inline, leaving Enter ready to submit. The IDE layout also supports Up and Down.

A directory completion inserts a path ending in `/`. Keep typing to extend it or use `cd examples/` to change directory. Submitting `examples/` alone asks Brush to execute that path.

Press `Ctrl+F` in any multi-item completion menu to fuzzy-filter live. Use `/editor pairs on` to insert matched quotes and brackets while typing, `/editor suggest off` to hide inline history ghost text, `/editor transient on` to shorten the prompt on submission, `/editor persist on` to create and attach `$XDG_STATE_HOME/weft/history.jsonl` (`0700`/`0600`), `/editor prompt native` for the zero-fork built-in Weft prompt (reading `.git/HEAD` directly), and `/editor notify 10` for OSC 9 alerts after commands taking at least 10 seconds.

The optional JSON [profile](../examples/editor.json) is separate from model configuration. Unknown fields, invalid actions or reserved bindings fall back to defaults with a warning. Profiles are regular files of at most 64 KiB. Use up to 64 lowercase `ctrl-` or `alt-` letter bindings and 128 explicit abbreviations. The [action enum](../../bd-editor/src/keys.rs) gives the names in snake_case. Ctrl+C/D/G/M/X and Alt+C/E/V are reserved. No binding action submits text, invokes a model or launches a program.

`markers` (OSC 133 prompt/command/exit markers) and `kitty` (Kitty keyboard disambiguation including Shift+Enter) auto-enable on supported modern terminals (`ghostty`, `kitty`, `WezTerm`, `foot` outside multiplexers) when omitted from `editor.json`, or can be forced `true`/`false` explicitly. Weft uses the prompt supplied by Brush by default, including startup hooks, or its built-in theme-coordinated prompt when `"prompt": "native"` is selected. If you use another line editor in Bash, leave it out of the configuration you load in Weft so that only one editor controls the terminal.

## Terminal integrations

External editing runs a trusted executable with simple whitespace-separated arguments. Quotes and shell expansion are unsupported in the editor setting. Use a wrapper program for complex options. Weft returns the terminal to cooked mode for the child. A private temporary directory holds the draft. The editor reads at most 64 KiB of UTF-8 on success, strips one final newline and removes the temporary directory on return. An external editor may keep its own swap files or backups.

Clipboard access is explicit. Weft resolves `wl-copy`/`wl-paste` under Wayland, or `xclip`/`xsel` via `PATH` (with `/usr/bin` fallback), and falls back to write-only OSC 52 for copying over SSH or minimal terminals (never querying the terminal clipboard). Transfer times out after two seconds. Pasted data is bounded at 64 KiB and never becomes a sequence of key events. Session kill-ring operations require no desktop service.

## Search and history

Up recalls older commands and Down brings you back to the draft. Ctrl+R opens a themed panel while retaining your draft, cursor and selection. [Display support](interfaces.md) determines what stays visible behind it. Type in Search to filter up to ten visible rows. The strongest match sits closest to the query. A long query shows its most recent characters. Ctrl+U clears it. Up or another Ctrl+R moves toward older or lower-ranked matches. Down moves back toward the best match. Neither arrow wraps. When you reverse direction in a long list the highlight moves before the list scrolls again. Up on an empty history shows a hint. Enter recalls the highlighted command for editing.

If startup sets `ATUIN_SESSION`, Weft seeds its editor once from the host's most recent Atuin search results. Check `/editor` for the snapshot indicator. Weft runs `/usr/bin/atuin search` in host mode with an empty query, a 512-result limit, a 4 MiB read cap and a 750 ms deadline. This requires NDJSON support. No search text is passed to Atuin. Commands entered afterward join session recall. The user's hooks handle persistence and any sync independently. Other sessions' changes appear on the next launch. Ctrl+R and Alt+. share the same bounded snapshot. Weft does not import the Bash history file.

Set `"atuin": false` in the editor profile to opt out. Private startup and explicitly selected JSONL or SQLite history also skip the import. An unavailable Atuin falls back to session recall. Private mode clears the snapshot and turning it off does not import again.

A plan step can contain up to 32 lines and 4,096 bytes. Tabs and line feeds are preserved, and CRLF becomes LF. Titles, criteria and `/edit` proposals stay on one line. Ctrl+X stages the whole step. Enter submits the reviewed draft to the same persistent shell, so directory and variable changes can carry across steps.

Leading whitespace excludes a command from Weft recall and its JSONL and SQLite writers. Startup hooks can still maintain separate histories. Recall defaults to memory, bounded to 50,000 entries and 16 MiB of command and directory text. Successful, single-line commands can supply ghost text, preferring the current directory. Suggestions appear only when the complete suffix fits on the line. Press Ctrl+R and combine filters with a fuzzy query, for example `:cwd :fail :cmd=cargo tst`. Other filters include `:ok` and `:since=1797000000` (Unix seconds). The command filter compares the first whitespace-delimited word. Try `cargo status:failed cwd:here since:7d` or `~80 bluetoth`. [Search and filtering](search.md) describes alternatives, regexes, similarity and the scope of metadata filters.

Use `/editor private on` to clear in-memory recall and pause collection. Use `/editor private off` to resume. Shared recall refreshes at the next Brush prompt. Leading whitespace, recognized Weft controls, instruction text and foreground output are excluded. The editor never automatically sends history to a model. If you recall a command and ask to revise it, the usual selection rules apply. Startup scripts, shell history, terminal recordings, clipboard managers and external editors have independent privacy settings.

To opt into cross-session recall, create a dedicated directory owned by you with mode 0700. Add this top-level object to a **private** editor profile, replacing the absolute path. The file is created with mode 0600. Use a fresh path for each backend.

```json
{
  "history": {
    "backend": "jsonl",
    "path": "/home/USER/.local/state/weft/commands.jsonl",
    "exclude_prefixes": ["export ", "secret-tool "]
  }
}
```

Both backends store command text, working directory, Unix start time, elapsed milliseconds to the next prompt and exit status. A command that exits the process has no next prompt. Exclusion prefixes are literal, case-sensitive and also apply to recalled records. History is plaintext and may include sensitive arguments. No automatic secret detection is implied.

- `jsonl` uses a locked, append-only file with O(delta) incremental reads across prompts and automatic atomic compaction at 16 MiB. A torn partial line disables storage. Run `/editor persist on` to create `$XDG_STATE_HOME/weft/history.jsonl` (`0700`/`0600`) immediately; future interactive launches auto-attach unless `--clean`, explicit `--editor`, `private` or `ATUIN_SESSION` is set.
- `sqlite` uses the optional `/usr/bin/sqlite3` CLI in safe mode. A single transaction retains up to 50,000 records and 16 MiB of serialized entries. No shell command text appears in the helper's arguments.
- `/editor persist off` pauses persistence for this session. The private file stays in place. Use `--clean` to prevent automatic attachment on a later launch. Weft decides whether to attach after startup files run, including when Atuin import is disabled.
- JSONL rotation keeps the newest complete records that fit in 8 MiB, including the command that triggered rotation. Writers wait up to about 250 ms for the lock and recheck file identity before appending. A malformed replacement leaves the last good snapshot available.
- A missing helper, invalid path, lock failure or read/write error switches the current session to memory and issues a warning. There is no automatic retry of an uncertain write.

## Mouse positioning

Set `"mouse": true` in the editor profile to enable left-click positioning. This needs SGR mouse tracking and cursor position reports. A click asks the terminal for its current caret position. Weft resolves the click against visible draft cells, including wide graphemes, wraps and multiline input. The request expires after 300 ms or on the next key. Clicks on a menu, suggestion or status line cannot accept text. Native terminal selection may require Shift while tracking is active. Tracking is off by default and released for foreground programs.
