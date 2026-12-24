//! Local command directory. Dispatch, completion and help share the same
//! vocabulary. Looking up a topic must never dispatch the example it names.
mod keys;
mod labels;
mod modal;
mod page;
mod plan;
mod settings;
mod topics;

use bd_editor::Preferences;
pub(crate) use page::Page;
use page::{Rows, Section};

const GROUPS: [Section; 4] = [
    (
        "Ask and edit",
        &[
            ("/ask", "Ask a question"),
            ("/fix", "Fix last command"),
            ("/edit", "Propose a command"),
            ("/explain", "Explain a command"),
            ("/apply", "Apply pending patch"),
        ],
    ),
    (
        "Plans and checks",
        &[
            ("/plan", "Create or manage a plan"),
            ("/adapt", "Revise remaining steps"),
            ("/skip", "Skip the current step"),
            ("/verify", "Check a result"),
            ("/cancel", "Dismiss a proposal"),
        ],
    ),
    (
        "Inspect and search",
        &[
            ("/skills", "Browse guides"),
            ("/inspect", "Check local facts"),
            ("/find", "Search a local file"),
            ("/around", "Read nearby lines"),
            ("/research", "Ask about file excerpts"),
            ("/forget", "Clear recent context"),
            ("/help", "Look up a topic"),
        ],
    ),
    (
        "Session",
        &[
            ("/editor", "Change editor settings"),
            ("/configure", "Change settings"),
            ("/model", "Show or change model"),
            ("/worker", "Check the worker"),
            ("/status", "Show task and budget"),
            ("/ui", "Open workspace (F2)"),
            ("/theme", "Preview panel colors"),
        ],
    ),
];

const GUIDES: Rows = &[
    ("keys", "Everyday shortcuts"),
    ("move", "Move the cursor"),
    ("select", "Select, copy and paste"),
    ("drafts", "Edit and undo changes"),
    ("history", "Search past commands"),
    ("completion", "Use suggestions and menus"),
    ("vi", "Vi editing keys"),
    ("helix", "Helix editing keys"),
];

pub fn commands() -> impl Iterator<Item = (&'static str, &'static str)> {
    GROUPS.iter().flat_map(|(_, rows)| rows.iter().copied())
}

pub fn subjects() -> impl Iterator<Item = (&'static str, &'static str)> {
    commands()
        .map(|(name, desc)| (&name[1..], desc))
        .chain(GUIDES.iter().copied())
        .chain([
            ("copy", "Copy selected text"),
            ("paste", "Paste from the clipboard or from Weft"),
            ("cut", "Cut selected text"),
            ("undo", "Undo a change"),
            ("redo", "Restore an undone edit"),
        ])
}

fn index(page: &mut Page, prefs: &Preferences) {
    page.title("Weft help");
    if let Some(key) = labels::labels(prefs, bd_editor::Action::Next).first() {
        page.note(format!(
            "Type /help and a space, then press {key} to browse topics."
        ));
    } else {
        page.note("Type /help and a command name to learn more.");
    }
    page.pair(GROUPS[0], GROUPS[1]);
    page.pair(GROUPS[2], GROUPS[3]);
    page.group("Getting started");
    page.rows(&[
        (
            "/help plan",
            "See all plan commands and try an offline example.",
        ),
        (
            "/help keys",
            "Shortcuts by task. Press F1 while typing to keep your draft.",
        ),
    ]);
}

pub(crate) fn page(query: &str, prefs: &Preferences) -> Page {
    let mut page = Page::default();
    let q = query.trim().trim_start_matches('/').to_ascii_lowercase();
    match q.as_str() {
        "" => index(&mut page, prefs),
        "keyboard" | "shortcuts" | "keys" | "hotkeys" => keys::quick(&mut page, prefs),
        "help" => {
            page.title("Using help");
            page.rows(&[
                ("/help", "List commands by task."),
                ("/help browse", "Filter help topics in a panel."),
                ("/help plan", "Show syntax, steps and examples."),
                ("/help keys paste", "Find a shortcut by its action."),
                ("F1", "Look up keys without leaving the current draft."),
            ]);
            page.group("Keyboard guides");
            for &(name, desc) in GUIDES {
                page.row(format!("/help {name}"), desc);
            }
            page.note("A space before a slash command sends it to the shell.");
        }
        topic if commands().any(|(verb, _)| &verb[1..] == topic) => topics::show(&mut page, topic),
        topic => keys::lookup(
            &mut page,
            prefs,
            topic.strip_prefix("keys ").unwrap_or(topic).trim(),
        ),
    }
    page
}

pub fn render(query: &str, prefs: &Preferences) -> String {
    page(query, prefs)
        .render(
            crate::terminal::cols(),
            std::env::var_os("NO_COLOR").is_none(),
        )
        .replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use bd_editor::Action;
    use unicode_width::UnicodeWidthStr;

    fn plain(topic: &str) -> String {
        page(topic, &Preferences::default()).render(80, false)
    }

    #[test]
    fn one_entry_per_control_with_a_dedicated_page() {
        let index = plain("");
        let directory = index
            .split_once("Ask and edit")
            .unwrap()
            .1
            .split_once("Getting started")
            .unwrap()
            .0;
        let names: Vec<_> = directory
            .split_whitespace()
            .filter(|word| word.starts_with('/'))
            .collect();
        assert_eq!(names.len(), commands().count());
        for (name, _) in commands() {
            assert_eq!(names.iter().filter(|&&s| s == name).count(), 1, "{name}");
            assert_ne!(plain(name), index, "{name}");
        }
        assert_eq!(plain(" /PLAN "), plain("plan"));
        assert!(plain("plan").contains("/plan local pwd"));
        assert!(!index.contains("/plan local"));
        for name in ["", "keys", "plan"] {
            assert!(plain(name).lines().count() <= 22, "{name}");
        }
    }

    #[test]
    fn every_completed_topic_fits_in_terminal_cells() {
        for name in std::iter::once("").chain(subjects().map(|(name, _)| name)) {
            let p = page(name, &Preferences::default());
            assert!(!p.render(80, false).starts_with("No matching"), "{name}");
            for width in [16, 26, 42, 72, 80, 132] {
                let text = p.render(width, false);
                assert!(!text.contains(['\x1b', '\t']));
                for line in text.lines() {
                    assert!(line.width() < width, "{name} at {width} columns: {line}");
                }
            }
        }
    }

    #[test]
    fn lookup_uses_exact_chords_and_active_bindings() {
        assert!(!plain("Ctrl+R").contains("Ctrl+Right"));
        assert!(plain("Ctrl+R").contains("Search past commands"));
        assert!(plain("keys undo").contains("Ctrl+Z"));
        assert!(plain("copy").contains("Alt+C"));
        assert!(plain("copy").contains("Alt+Y"));
        let mut prefs = Preferences::default();
        prefs.bindings.insert("ctrl-r".into(), Action::Undo);
        prefs.bindings.insert("alt-z".into(), Action::Search);
        assert!(
            page("Ctrl+R", &prefs)
                .render(80, false)
                .contains("Undo your last edit")
        );
        let history = page("history", &prefs).render(80, false);
        assert!(history.contains("Alt+Z"));
        assert!(!history.contains("Ctrl+R"));
    }

    #[test]
    fn shortcuts_align_within_and_across_groups() {
        let text = plain("keys");
        let column = |key: &str, verb: &str| {
            text.lines()
                .find(|row| row.trim_start().starts_with(key))
                .unwrap()
                .find(verb)
                .unwrap()
        };
        let start = column("Tab", "Complete");
        assert_eq!(column("Ctrl+Z", "Undo"), start);
        assert_eq!(column("Ctrl+X", "Put"), start);
        assert_eq!(column("/help move", "Move"), start);
    }

    #[test]
    fn unknown_topics_do_not_echo_input() {
        let result = plain("secret\x1b[2J");
        assert!(result.starts_with("No matching"));
        assert!(!result.contains("secret"));
        assert!(!result.contains('\x1b'));
    }
}
