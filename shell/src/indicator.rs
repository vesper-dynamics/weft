//! A prompt decoration, never part of PS1 or the submitted text. Draw only
//! in unused cells on one physical row. Prefer losing the label to a wrap.
use crate::control::Control;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy)]
pub struct Indicator<'a> {
    pub model: Option<&'a str>,
    pub editing: bool,
    pub cloud: bool,
}

impl Indicator<'_> {
    pub fn paint(
        &self,
        out: &mut String,
        text: &str,
        occupied: usize,
        width: usize,
    ) -> Option<usize> {
        let asking = text == "/ask" || text.starts_with("/ask ");
        let (mode, shortcut, accent) = if self.model.is_none() {
            ("CMD", "offline", 110)
        } else if self.cloud {
            ("CLOUD", "explicit text only", 174)
        } else if self.editing {
            ("EDIT", "Ctrl+G CMD", 174)
        } else if asking {
            ("AI", "Ctrl+C cancel", 174)
        } else if Control::is_control(text) {
            ("WEFT", "Ctrl+C cancel", 174)
        } else {
            ("CMD", "Ctrl+G AI", 110)
        };
        let short = format!("{mode} · {shortcut}");
        let mut label = short.clone();
        if let Some(name) = self.model
            && name.len() <= 128
        {
            // WEFT_MODEL can also be inherited directly from the environment.
            let name = if name.is_empty() { "/model NAME" } else { name };
            let name = crate::panel::safe(name).replace(['\r', '\n'], "");
            if !name.is_empty() {
                label.push_str(" · ");
                label.push_str(&name);
            }
        }
        for choice in [label.as_str(), short.as_str(), mode] {
            let len = choice.width();
            if occupied + 3 + len <= width {
                let column = width - len + 1;
                out.push_str(&format!("\x1b[{column}G\x1b[38;5;{accent}m{choice}\x1b[0m"));
                return Some(column);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_detail_before_crowding_the_command() {
        let badge = Indicator {
            model: Some("test-model"),
            editing: false,
            cloud: false,
        };
        let draw = |occupied| {
            let mut out = String::new();
            badge.paint(&mut out, "", occupied, 79);
            out
        };
        let full = "CMD · Ctrl+G AI · test-model";
        assert!(draw(2).contains(&format!("[{}G", 80 - full.width())));
        assert!(draw(2).contains(full));
        assert!(!draw(58).contains("test-model"));
        assert!(draw(58).contains("Ctrl+G AI"));
        assert!(!draw(72).contains("Ctrl+G"));
        assert!(draw(74).is_empty());
    }

    #[test]
    fn untrusted_environment_cannot_change_the_screen() {
        let badge = Indicator {
            model: Some("a\x1b[2J\n\u{202e}b"),
            editing: false,
            cloud: false,
        };
        let mut out = String::new();
        badge.paint(&mut out, "/ask test", 9, 79);
        assert!(out.contains("AI · Ctrl+C cancel"));
        assert!(!out.contains("\x1b[2J"));
        assert!(!out.contains(['\n', '\r', '\u{202e}']));
    }
}
