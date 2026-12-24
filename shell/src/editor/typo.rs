//! Guard mistaken slash controls only at interactive submission. This is a
//! suggestion, never a rewrite. Paths and shell syntax stay with Brush.
use crate::{control::Control, help};
use bd_editor::matching::suggest_label;
use std::{io::ErrorKind, path::Path};

pub(super) fn hint(input: &str) -> Option<String> {
    // Check before splitting so a leading space always bypasses controls.
    if !input.starts_with('/') || Control::is_control(input) {
        return None;
    }
    let token = input.split_whitespace().next()?;
    let word = token.strip_prefix('/')?;
    if word.is_empty()
        || !word
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
    {
        return None;
    }
    // A dangling symlink or an inaccessible path still belongs to the shell.
    if Path::new(token).symlink_metadata().err()?.kind() != ErrorKind::NotFound {
        return None;
    }
    let advice = suggest_label(word, help::commands().map(|(name, _)| &name[1..])).map_or_else(
        || "see /help".into(),
        |name| format!("did you mean /{name}?"),
    );
    Some(format!(
        "Unknown control {token} · {advice} · prefix with space to run in shell"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_suggest_controls_for_missing_single_names() {
        for (input, answer) in [
            ("/confg", "/configure"),
            ("/models", "/model"),
            ("/config", "/configure"),
            ("/plna", "/plan"),
        ] {
            assert!(hint(input).unwrap().contains(answer));
        }
        for shell in [
            " /theme",
            "/bin/true",
            "/no/such/path",
            "/tmp",
            "/",
            "/usr/*",
            "/$name",
            "/tmp*",
            "/theme",
            "/editor theme",
            "echo /confg",
        ] {
            assert!(hint(shell).is_none(), "{shell}");
        }
    }
}
