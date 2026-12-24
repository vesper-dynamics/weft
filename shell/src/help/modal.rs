//! Normal and visual mode reference.
use super::Page;

pub(super) fn modal(page: &mut Page, mode: &str) {
    let vi = mode == "vi";
    page.title(if vi { "Vi keys" } else { "Helix keys" });
    page.note(format!(
        "Use /editor mode {mode}. Each draft starts in insert mode."
    ));
    page.note("Press Esc for normal mode. Uppercase letters use Shift.");
    page.group("Move and select");
    page.rows(&[
        (
            "h / l / j / k",
            "Move left, right, down or up (prefix with count).",
        ),
        ("0 / ^ / $", "Start, first non-space or end of line/draft."),
        ("gg / G", "Start or end of draft."),
        ("b / e", "Previous or next word."),
        (
            "f / F / t / T",
            "Find or move till a character (; and , repeat).",
        ),
        ("v", "Toggle selection mode."),
    ]);
    if vi {
        page.row("w", "Move to the end of a word.");
        page.row(
            "x / s / r",
            "Cut character, substitute or replace one char.",
        );
        page.row("dd / cc / yy", "Cut, change or copy the entire draft.");
        page.row(
            "dw / cw / yw",
            "Operators with motions (w, b, $, 0, ^, f/t).",
        );
        page.row(
            "ci\" / diw / da(",
            "Inner and around text objects (w, quotes, pairs).",
        );
        page.row(
            "D / C / S / ~",
            "Cut/change to end, change line, or toggle case.",
        );
    } else {
        page.row("w", "Select to the end of the word.");
        page.row("x", "Select this line.");
    }
    page.group("Edit");
    page.rows(&[
        (
            "i / a / I / A",
            "Insert here, after cursor, at start or at end.",
        ),
        ("o / O", "Open a new line below or above in insert mode."),
        ("y / d / c / p", "Copy, cut, change or paste inside Weft."),
        ("u / U", "Undo or redo."),
        ("/", "Search history."),
    ]);
}
