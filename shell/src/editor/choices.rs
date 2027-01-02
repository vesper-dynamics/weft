//! One frame and one key for every list shown above the parked prompt.
use crate::{
    display::inline::{self as screen, Inline},
    terminal,
};
use anyhow::Result;
use bd_editor::Key;
use bd_ui::{List, ListOptions};

/// The outcome of one list frame.
pub(super) enum Reply {
    /// The terminal changed size, or is too small to act on input.
    Redraw,
    /// Dismissed while the list was too small to show.
    Cancel,
    Key(Key),
}

/// Draw a list above the parked prompt and wait for one key. Leaves room for
/// the prompt and previous shell output.
pub(super) async fn ask<T>(
    list: &List<T>,
    theme: bd_ui::Theme,
    field: Option<(&str, &str)>,
    message: &str,
    surface: &mut Inline<'_>,
    wake: &mut terminal::Wake,
) -> Result<Reply> {
    let size = screen::size();
    let height = size
        .1
        .saturating_sub(1)
        .min((size.1 / 2).saturating_sub(1).max(10));
    let options = ListOptions {
        application: "Weft",
        field,
        message,
    };
    surface.draw(bd_ui::render(list, (size.0, height), theme, options), size)?;
    while screen::size() == size && !wake.input().await? {}
    if screen::size() != size {
        return Ok(Reply::Redraw);
    }
    let key = terminal::key().await?;
    Ok(if size.0 >= 33 && height >= 10 {
        Reply::Key(key)
    } else if matches!(key, Key::Control(3 | 4) | Key::Escape) {
        Reply::Cancel
    } else {
        Reply::Redraw
    })
}

/// Navigation and filter editing shared by every list.
pub(super) fn apply_list_key<T>(list: &mut List<T>, key: Key) {
    match key {
        Key::Up | Key::Control(16) => list.move_by(-1),
        Key::Down | Key::Control(14) => list.move_by(1),
        Key::PageUp => list.move_by(-8),
        Key::PageDown => list.move_by(8),
        Key::Control(8 | 127) => list.backspace(),
        Key::Control(21) => {
            list.clear();
        }
        Key::Text(text) | Key::Paste(text) => list.insert(&text),
        Key::Overflow => list.reject_filter(),
        _ => {}
    }
}
