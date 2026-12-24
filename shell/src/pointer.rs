//! SGR left presses use absolute coordinates. Ask for the actual terminal
//! cursor only on a click and never block waiting for a cursor report.
use crate::{
    display::Frame,
    terminal::{self, Event, emit},
};
use bd_editor::{Key, Line, layout::hit_test};
use std::{
    io,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Pointer {
    pending: Option<Click>,
}

struct Click {
    column: usize,
    row: usize,
    size: (usize, usize),
    when: Instant,
}

impl Pointer {
    pub async fn read(
        &mut self,
        enabled: bool,
        frame: &Frame,
        prompt: &str,
        line: &mut Line,
    ) -> io::Result<Option<Key>> {
        match terminal::event().await? {
            Event::Key(key) => {
                self.pending = None;
                return Ok(Some(key));
            }
            Event::Click { column, row } if enabled && !frame.overlay_active() => {
                let size = (terminal::cols(), terminal::rows());
                if column < size.0 && row < size.1 {
                    self.pending = Some(Click {
                        column,
                        row,
                        size,
                        when: Instant::now(),
                    });
                    emit("\x1b[6n")?;
                }
            }
            Event::Position { column, row } if enabled && !frame.overlay_active() => {
                if let Some(c) = self.pending.take()
                    && c.when.elapsed() < Duration::from_millis(300)
                    && c.size == (terminal::cols(), terminal::rows())
                    && let Some(y) = frame.document_row(c.row, row, column)
                    && let Some(offset) = hit_test(
                        prompt,
                        line.draft.text(),
                        c.size.0.saturating_sub(1).max(2),
                        y,
                        c.column,
                    )
                {
                    line.point(offset);
                }
            }
            _ => {}
        }
        Ok(None)
    }
}

pub fn decode(seq: &[u8]) -> Option<Event> {
    let s = std::str::from_utf8(seq).ok()?;
    let cell = |s: &str| s.parse::<u16>().ok()?.checked_sub(1).map(usize::from);
    if let Some(pair) = s.strip_suffix('R') {
        let (y, x) = pair.split_once(';')?;
        return Some(Event::Position {
            column: cell(x)?,
            row: cell(y)?,
        });
    }
    if let Some(pair) = s.strip_prefix("<0;")?.strip_suffix('M') {
        let (x, y) = pair.split_once(';')?;
        return Some(Event::Click {
            column: cell(x)?,
            row: cell(y)?,
        });
    }
    None
}
