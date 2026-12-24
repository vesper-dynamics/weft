//! Keyboard reference for the active profile. Ask the editor which action a
//! chord performs. Never print arbitrary binding names or abbreviation text.
use super::{Page, labels::labels, modal::modal};
use bd_editor::{
    Action::{self, *},
    Mode, Preferences,
};

type List = &'static [(Action, &'static str)];
const MOVE: List = &[
    (Left, "Move left one character."),
    (
        Right,
        "Move right or accept the visible suggestion at the end.",
    ),
    (PageUp, "Jump up ten lines."),
    (PageDown, "Jump down ten lines."),
    (WordLeft, "Move back one word."),
    (WordRight, "Move forward or accept one suggested word."),
    (Start, "Jump to the start of the draft."),
    (End, "Jump to the end of the draft."),
    (Up, "Move up a line, then recall an older command."),
    (Down, "Move down a line, then return to newer commands."),
];
const SELECT: List = &[
    (SelectLeft, "Extend the selection to the left."),
    (SelectRight, "Extend the selection to the right."),
    (SelectUp, "Extend the selection up one line."),
    (SelectDown, "Extend the selection down one line."),
    (Mark, "Start or stop selecting as you move."),
    (SelectAll, "Select the whole draft."),
    (
        SelectToken,
        "Select the shell word under the cursor. Repeat to expand.",
    ),
    (SelectPipeline, "Select the current part of a pipeline."),
    (
        ToggleQuote,
        "Cycle bare, single and double quotes on a word.",
    ),
];
const CLIPBOARD: List = &[
    (Copy, "Copy the selection inside Weft."),
    (Cut, "Cut the selection inside Weft."),
    (Yank, "Paste the last text copied or cut inside Weft."),
    (
        YankPop,
        "Cycle earlier entries in the kill ring after pasting.",
    ),
];
const DRAFTS: List = &[
    (Newline, "Insert a new line without running the command."),
    (Undo, "Undo your last edit."),
    (Redo, "Redo an edit you undid."),
    (
        UndoAssistant,
        "Undo an assistant edit and keep your later additions.",
    ),
    (Backspace, "Delete the selection or previous character."),
    (Delete, "Delete the selection or next character."),
    (KillWordForward, "Cut the next word."),
    (Transpose, "Swap adjacent characters."),
    (
        InsertLastArg,
        "Insert the last word. Repeat for older commands.",
    ),
    (KillWord, "Cut the previous word."),
    (KillLeft, "Cut back to the start of the draft."),
    (KillRight, "Cut forward to the end of the draft."),
    (SaveDraft, "Save a copy of the draft at this prompt."),
    (SwitchDraft, "Switch between saved drafts."),
    (Clear, "Clear the screen and redraw your draft."),
];
const COMPLETION: List = &[
    (Next, "Complete a word or highlight the next choice."),
    (Previous, "Cycle back to the previous choice."),
    (
        Expand,
        "Expand a configured abbreviation before the cursor.",
    ),
    (Accept, "Accept the suggested text."),
    (AcceptWord, "Accept one suggested word."),
];
const SEARCH: List = &[
    (
        Search,
        "Search past commands. Type part of a command to narrow the list.",
    ),
    (
        JumpDirectory,
        "Jump to a frequent directory (stages cd into the draft).",
    ),
    (
        Snippets,
        "Insert or save a reusable command snippet with placeholders.",
    ),
];
const FIXED: super::Rows = &[
    ("F1", "Show shortcuts and keep the current draft."),
    (
        "Enter",
        "Submit complete input. In search, choose a result.",
    ),
    ("Ctrl+C", "Cancel input or stop a request."),
    (
        "Ctrl+D",
        "Exit on an empty prompt. Otherwise delete forward.",
    ),
    (
        "Ctrl+G",
        "Ask from an empty line or request an edit to a draft.",
    ),
    ("Ctrl+X", "Stage a proposal or plan step for review."),
    ("Alt+E", "Open the draft in VISUAL or EDITOR."),
    ("Alt+C", "Copy selected text to the system clipboard."),
    ("Alt+V", "Paste from the system clipboard."),
    ("Esc", "Cancel a menu or search, or clear a selection."),
];

fn actions(page: &mut Page, prefs: &Preferences, list: List) {
    for &(action, text) in list {
        let keys = labels(prefs, action);
        if !keys.is_empty() {
            for (index, pair) in keys.chunks(2).enumerate() {
                page.row(
                    pair.join(", "),
                    if index == 0 { text } else { "Same action." },
                );
            }
        } else if !matches!(action, Accept | AcceptWord) {
            page.row("Unbound", text);
        }
    }
}

pub fn quick(page: &mut Page, prefs: &Preferences) {
    page.title(format!("Keyboard shortcuts   {:?} mode", prefs.mode));
    page.note("For Ctrl+G, hold Ctrl and tap G. Look up /help copy or /help Ctrl+R.");
    actions(
        page,
        prefs,
        &[
            (Next, "Complete a word or cycle choices."),
            (Search, "Find a past command. Enter recalls it for editing."),
            (Undo, "Undo your last edit."),
            (Redo, "Redo your last edit."),
        ],
    );
    if let Some(key) = labels(prefs, Newline).first() {
        page.row(key, "Insert a line break. See /help drafts for more keys.");
    }
    page.row("Ctrl+C", "Cancel input or stop a request.");
    page.row("Ctrl+D", "Exit on an empty prompt.");
    page.group("Ask and review");
    page.row(
        "Ctrl+G",
        "Ask a question or revise your draft or selection.",
    );
    page.row("Ctrl+X", "Put a proposal or plan step in the editor.");
    page.row("Enter", "Run the command after reviewing it.");
    actions(
        page,
        prefs,
        &[(UndoAssistant, "Undo the assistant's edit.")],
    );
    page.group("More shortcuts");
    for &(name, desc) in super::GUIDES {
        match name {
            "keys" => continue,
            "vi" if prefs.mode != Mode::Vi => continue,
            "helix" if prefs.mode != Mode::Helix => continue,
            _ => {}
        }
        page.row(format!("/help {name}"), desc);
    }
}

pub fn lookup(page: &mut Page, prefs: &Preferences, query: &str) {
    match query {
        "move" | "movement" | "cursor" => {
            page.title("Move the cursor");
            actions(page, prefs, MOVE);
        }
        "select" | "selection" | "clipboard" | "copy" | "paste" | "cut" => {
            page.title("Select, copy and paste");
            page.note("Hold Shift and press an arrow to select text. Esc clears the selection.");
            page.group("System clipboard");
            page.row("Alt+C", "Copy the selection to the system clipboard.");
            page.row("Alt+V", "Paste from the system clipboard.");
            page.row("Ctrl+C", "Cancel input. Use Alt+C to copy.");
            page.note("System clipboard access needs wl-clipboard or xclip.");
            page.group("Inside Weft");
            actions(page, prefs, CLIPBOARD);
            if matches!(query, "select" | "selection") {
                page.group("Selecting text");
                actions(page, prefs, SELECT);
            }
        }
        "drafts" | "draft" | "editing" => {
            page.title("Edit a draft");
            actions(page, prefs, DRAFTS);
            page.row("Alt+E", "Open your draft in VISUAL or EDITOR.");
            page.note("Saved copies last until you leave this prompt.");
        }
        "completion" | "menu" | "suggestions" => {
            page.title("Completions and suggestions");
            actions(page, prefs, COMPLETION);
            page.row("Esc", "Restore your text before completion.");
            page.row(
                "Right",
                "Accept the visible suggestion at the end of a line.",
            );
            page.row("Ctrl+Right", "Accept one suggested word.");
            page.note(
                "Enter chooses from a visible menu. Press Enter again to submit. Use cd to enter a directory.",
            );
            page.note("Try /editor menu ide");
        }
        "history" | "search" => {
            page.title("Search command history");
            actions(page, prefs, SEARCH);
            page.note("Type to filter the list above Search. Your draft stays below it.");
            page.group("During search");
            page.rows(&[
                ("Up", "Move up from the best match at the bottom."),
                ("Down", "Move down. Arrows stop at either end."),
                ("Ctrl+U", "Clear the query."),
                ("Esc", "Return to your original draft."),
                ("Enter", "Recall the match. Press Enter again to run it."),
            ]);
            page.group("Combine filters and search words");
            page.rows(&[
                (":cwd", "Only this directory."),
                (":ok", "Only commands that succeeded."),
                (":fail", "Only commands that failed."),
                (":cmd=NAME", "Only this first word."),
                (":since=SECONDS", "Only entries since this Unix timestamp."),
            ]);
            page.note("Try cargo status:failed cwd:here since:7d. Time units are m, h or d.");
            page.note("Use ~80 bluetoth for similar words. See /help find for more filters.");
        }
        "vi" | "helix" => modal(page, query),
        _ => search(page, prefs, query),
    }
}

fn search(page: &mut Page, prefs: &Preferences, query: &str) {
    let chord;
    let query = if query.starts_with("ctrl-") || query.starts_with("alt-") {
        chord = query.replacen('-', "+", 1);
        &chord
    } else {
        query
    };
    let mut matches = vec![];
    let contains = |s: &str| s.to_ascii_lowercase().contains(query);
    for &(key, text) in FIXED {
        if contains(key) || contains(text) {
            matches.push((key.to_owned(), text));
        }
    }
    for &(action, text) in [MOVE, SELECT, CLIPBOARD, DRAFTS, COMPLETION, SEARCH]
        .into_iter()
        .flatten()
    {
        let keys = labels(prefs, action);
        if !keys.is_empty() && (keys.iter().any(|s| contains(s)) || contains(text)) {
            matches.push((keys.join(", "), text));
        }
    }
    // An exact chord takes precedence over longer names such as Ctrl+Right
    // when someone looks up Ctrl+R.
    let exact =
        |(names, _): &(String, &str)| names.split(", ").any(|key| key.eq_ignore_ascii_case(query));
    if matches.iter().any(exact) {
        matches.retain(exact);
    }
    if matches.is_empty() || query.is_empty() {
        page.title("No matching help topic");
        page.note("Use /help to browse commands or /help keys for shortcuts.");
        page.note("Try /help plan or /help undo.");
        return;
    }
    page.title("Matching shortcuts");
    for (key, text) in matches {
        page.row(key, text);
    }
}
