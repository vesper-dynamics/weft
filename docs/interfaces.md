# Using Weft’s workspace

Type part of a command, then press **F2**. Type `skl` and press Enter to open Skills. Type `~80 bluetoth` to find Bluetooth with an 88% word match. Enter opens the guide. **Ctrl+C** returns to the original line with its cursor and selection. This works with `./weft --offline`.

The active panel owns the keyboard. Typing updates the list above the filter. Closing a panel returns to its parent or the parked draft. Opening a panel allocates no extra terminal rows. Accepting a replacement can rewrap the draft.

Direct local Kwi displays an image over the original terminal. A local tmux pane can supply a frozen text background. Other sessions use a temporary display with the draft row when it fits. That path requires DEC 1049 and hides earlier output until dismissal. Use `WEFT_OVERLAY=text ./weft` if you prefer terminal text or see an invisible panel. See [display support and limits](decisions/0024-background.md).

A running foreground program receives its own keys. During a model request, Ctrl+C cancels the request and F2 is ignored.

## Open a panel

| At the prompt | What opens |
| --- | --- |
| Ctrl+R | Search history. Type to filter, use ↑ and ↓ to select, Enter to recall for editing or Esc to restore the draft. |
| F2 or `/ui` | Workspace. Use F2 to preserve an unfinished draft, selection, completion or history search. |
| `/configure` | Draft settings for providers, worker, editing and appearance. `/configure list` prints a provider summary. |
| `/model pick` | Configured provider and model pairs. The selected row previews its destination. No discovery request is made. |
| `/theme` or `/editor theme` | Vesper, Aurora, Ember, Matrix or Mono. Move to preview. Try typing `matrix` and pressing Ctrl+S for green on black. `NO_COLOR` forces monochrome panels. |
| `/skills browse` | Procedures for local tasks. Reading a procedure cannot run an inspection. |
| `/help browse` | Command and keyboard guides. F2 → Keyboard shortcuts uses current draft settings. F1 opens the same searchable shortcuts. Escape returns to the draft. |
| `/status ui` | Applied provider and worker state, request budget, timeout, task hint, recall count and trace state. Use `/worker test` separately for a synthetic probe. |
| F2 → Plan and receipts | Review the goal, individual steps, actual submissions, status and verdicts. Superseded receipts are labeled. |
| `/plan inspect` | Local preview of the default `/adapt` packet using the applied profile and current plan. `/plan context REQUEST` previews a specific request in scrollback. |

## Navigate the workspace

| Key | Effect |
| --- | --- |
| Type or paste a single line | Filter the current list using [search expressions](search.md). A form field takes focus while open. |
| ↑ or ↓, Shift+Tab or Tab | Move one visible choice. Ctrl+P and Ctrl+N work too. |
| Ctrl+A or Ctrl+E | Jump to the first or last match. |
| Enter | Open a row, change a setting, choose a model, or accept a field. No panel can submit a shell command. |
| Ctrl+U or Backspace | Clear the filter or field, or remove its last grapheme. |
| Esc | Leave the field, clear a filter, step back a page, or discard the draft at the root. Left steps back from a list even when filtered. |
| Ctrl+S | From a list, apply the draft for this session and close. On the theme page this accepts the preview. |
| Ctrl+C | Cancel the whole interaction and discard pending changes. |

Resize to at least 33 columns and 11 rows for navigation. The panel redraws on resize. Below that size Esc or Ctrl+C still exits. Long detail views show a limit notice after 511 display rows. A filtered preview searches the displayed rows. Use the text controls for the full packet or a specific receipt.

## Edit and save settings

The workspace edits a copy. For example, open `/configure`, choose Editor, then Auto pairs. Press Ctrl+S to apply or Ctrl+C to cancel. To change a key binding, enter `alt-z select_all` in Key binding. Use `alt-z -` to remove it. Try `ll ls -la` in Abbreviation. See [editor preferences](editor.md#preferences) for the configuration format. Enabling private recall clears Weft’s in-memory history and closes any parked search. It leaves shell and third-party history policies alone.

In Models, set the model name before editing an empty primary entry. Add provider accepts `NAME URL MODEL [KEY_ENV]`. Choose the new entry in Model picker, press Enter, check the destination and apply. Supply only an environment variable **name** for credentials. Changing the URL clears that name. Workers accept `http://127.0.0.1:PORT/v1 MODEL`. Changing providers clears conversational context. Journal access is session-only. See [models and privacy](providers.md) for the launch restrictions and exact request boundaries.

| Choice | Applied now | Saved for later |
| --- | --- | --- |
| Apply session or Ctrl+S from a list | All changes until exit | Nothing |
| Save editor | All changes until exit | Only the editor profile in a new private file for `--editor` |
| Save providers | All changes until exit | Only the provider profile in a new private file for `--config` |
| Ctrl+C | Nothing | Nothing |

A failed save leaves the form open and the running settings unchanged. Use a literal relative or absolute path in an existing directory. Quotes, shell variables and tildes are literal. Weft refuses to overwrite a file. To persist both profiles, save one, reopen settings and save the other. Load them together with `./weft --editor editor.json --config providers.json`. A session pause and journal permission are never persisted.
