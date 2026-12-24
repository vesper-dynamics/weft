//! Untrusted prose may never inject terminal control codes. Shell prompts
//! and foreground programs have their own, deliberately separate I/O paths.
use crate::terminal::emit;
use anyhow::Result;

pub(crate) fn safe(text: &str) -> String {
    weft::context::clean_text(text, None)
        .0
        .replace('\t', "    ")
        .replace('\n', "\r\n")
}

pub fn line(text: &str) -> Result<()> {
    emit(&format!("{}\r\n", safe(text)))?;
    Ok(())
}

pub fn heading(text: &str) -> Result<()> {
    emit(&format!("\x1b[1;38;5;174m◆ {}\x1b[0m\r\n", safe(text)))?;
    Ok(())
}

#[test]
fn strips_escape_and_direction_override() {
    assert_eq!(
        safe("a\x1b]52;X\x07\x1b[31mhi\x1b[0m\u{202e}\nb"),
        "ahi\r\nb"
    );
}

pub fn review(command: &str) -> Result<()> {
    let flags = crate::syntax::cues(command);
    if !flags.is_empty() {
        line(&format!("Review  {}", flags.join(" · ")))?
    }
    Ok(())
}

/// Only trusted decoration carries escapes. Show removed and inserted text
/// independently so a proposed deletion is still visible without color.
#[cfg(feature = "ai")]
pub fn diff(before: &str, after: &str) -> Result<()> {
    for (mark, color, value) in [("−", 174, before), ("+", 150, after)] {
        let value = if value.is_empty() { "(empty)" } else { value };
        let row = format!("{mark}  {}", safe(value));
        if std::env::var_os("NO_COLOR").is_some() {
            emit(&format!("{row}\r\n"))?;
        } else {
            emit(&format!("\x1b[38;5;{color}m{row}\x1b[0m\r\n"))?;
        }
    }
    Ok(())
}
