//! Cached ANSI foreground cues for themes added by the shared palette library.
//! The shell prompt uses the host's background; full panels paint both inks.
use bd_ui::{Role, Theme};
use std::sync::LazyLock;

static CUES: LazyLock<[[String; Role::ALL.len()]; Theme::ALL.len()]> = LazyLock::new(|| {
    Theme::ALL.map(|theme| {
        Role::ALL.map(|role| {
            let paint = theme.paint(role);
            let Some(fg) = paint.fg else {
                return String::new();
            };
            let bold = if paint.bold { "1;" } else { "" };
            let underline = if paint.underline { "4;" } else { "" };
            format!("\x1b[{bold}{underline}38;5;{fg}m")
        })
    })
});

pub(crate) fn cue(theme: Theme, role: Role) -> &'static str {
    &CUES[theme as usize][role as usize]
}

#[test]
fn new_theme_cues_follow_shared_palette() {
    for theme in Theme::ALL {
        for role in Role::ALL {
            let cue = cue(theme, role);
            if let Some(fg) = theme.paint(role).fg {
                assert!(cue.ends_with(&format!("38;5;{fg}m")));
            } else {
                assert!(cue.is_empty());
            }
        }
    }
}
