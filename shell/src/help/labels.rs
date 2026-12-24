//! Derive the visible shortcuts from the same keymap used by the editor.
//! Never interpolate a binding name or abbreviation from a profile.
use bd_editor::{Action, Key, Preferences, key_action};

// Physical labels match the terminal decoder. A profile can move an action
// between letters. List only keys that still resolve to that action.
pub(super) fn labels(prefs: &Preferences, action: Action) -> Vec<String> {
    let mut names = vec![];
    let mut add = |key: Key, name: &str| {
        if key_action(&key, prefs) == action {
            names.push(name.to_string());
        }
    };
    for (key, label) in [
        (Key::Left, "Left"),
        (Key::Right, "Right"),
        (Key::Up, "Up"),
        (Key::Down, "Down"),
        (Key::WordLeft, "Ctrl+Left"),
        (Key::WordRight, "Ctrl+Right"),
        (Key::ShiftLeft, "Shift+Left"),
        (Key::ShiftRight, "Shift+Right"),
        (Key::ShiftUp, "Shift+Up"),
        (Key::ShiftDown, "Shift+Down"),
        (Key::CtrlDelete, "Ctrl+Delete"),
        (Key::Alt('.'), "Alt+."),
        (Key::PageUp, "PageUp"),
        (Key::PageDown, "PageDown"),
        (Key::Delete, "Delete"),
        (Key::BackTab, "Shift+Tab"),
        (Key::Control(127), "Backspace"),
        (Key::Control(0), "Ctrl+Space"),
        (Key::Alt(' '), "Alt+Space"),
    ] {
        add(key, label);
    }
    for c in 'a'..='z' {
        let letter = c.to_ascii_uppercase();
        if c != 'd' {
            // Ctrl+D has context-dependent behavior.
            let label = if c == 'i' {
                "Tab".into()
            } else {
                format!("Ctrl+{letter}")
            };
            add(Key::Control(c as u8 - b'a' + 1), &label);
        }
        add(Key::Alt(c), &format!("Alt+{letter}"));
    }
    add(Key::Control(10), "Alt+Enter");
    add(Key::Control(10), "Shift+Enter");
    add(Key::Control(23), "Alt+Backspace");
    add(Key::Control(23), "Ctrl+Backspace");
    add(Key::Control(31), "Ctrl+_");
    add(Key::Control(1), "Home");
    add(Key::Control(5), "End");
    names
}
