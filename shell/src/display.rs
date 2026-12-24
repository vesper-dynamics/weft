//! One synchronized frame per edit. Overlay rows never become input bytes.
//! Paint selections and ghost text in unused cells and restore the real caret.
mod graphics;
pub(crate) mod inline;
mod pane;
use crate::{
    indicator::Indicator,
    terminal::{cols, emit, rows},
};
use bd_editor::{
    Draft,
    layout::{layout, visible_width},
};
use std::io;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Default)]
pub struct Frame {
    inline: inline::Previous,
    display: Option<bd_terminal::Overlay>,
    row: usize,
    top: usize,
    bottom: usize,
    painted_rows: u16,
    // One-based badge column and row distance below the caret.
    badge: Option<(usize, usize)>,
    column: usize,
    theme: bd_ui::Theme,
    custom_cursor: bool,
}

#[derive(Default)]
pub struct Decorations<'a> {
    pub hint: &'a str,
    pub indicator: Option<Indicator<'a>>,
    pub ghost: Option<&'a str>,
    pub extra: Vec<String>,
    pub cursor_shape: bd_editor::CursorShape,
}

fn clipped(label: &str, width: usize) -> String {
    let mut used = 0;
    crate::panel::safe(label)
        .replace(['\r', '\n'], " ")
        .graphemes(true)
        .take_while(|g| {
            used += g.width();
            used <= width
        })
        .collect()
}

impl Frame {
    fn begin(&mut self) -> String {
        let mut out = String::from("\x1b[?2026h\x1b[?25l\r");
        if self.row > 0 {
            out.push_str(&format!("\x1b[{}A", self.row));
        }
        out.push_str("\x1b[J");
        out
    }

    /// Only the prompt owner can retire the previous frame. Never
    /// interpolate an external message into the prompt or the editable text.
    pub fn print_above(&mut self, messages: &bd_editor::Messages) -> io::Result<bool> {
        let mut lines = messages.drain().peekable();
        if lines.peek().is_none() {
            return Ok(false);
        }
        self.restore()?;
        let mut out = self.begin();
        for line in lines {
            out.push_str(&crate::panel::safe(&line));
            out.push_str("\r\n");
        }
        out.push_str("\x1b[?25h\x1b[?2026l");
        self.row = 0;
        emit(&out)?;
        Ok(true)
    }

    pub fn draw(
        &mut self,
        prompt: &str,
        d: &Draft,
        theme: bd_ui::Theme,
        decor: Decorations<'_>,
    ) -> io::Result<()> {
        self.theme = theme;
        if !decor.extra.is_empty() {
            let size = inline::size();
            let width = usize::from(size.0.saturating_sub(1)).max(1);
            let count = decor
                .extra
                .len()
                .min(usize::from(size.1.saturating_sub(1)).max(1));
            let mut c = bd_ui::Canvas::new(width, count, inline::colors(theme));
            for (i, label) in decor.extra.iter().take(count).enumerate() {
                let role = if label.trim_start().starts_with("› ") {
                    bd_ui::Role::Active
                } else {
                    bd_ui::Role::Body
                };
                c.text(0, i, width, &clipped(label, width), role);
            }
            return inline::Inline::new(self, prompt, d).draw(c.finish(), size);
        }
        let mut colors = crate::syntax::colors(d.text(), d.cursor(), theme);
        if let Some(range) = d.selection() {
            colors.resize(d.text().len(), "");
            colors[range].fill("\x1b[7m");
        }
        self.paint(prompt, d.text(), d.cursor(), &colors, decor)
    }

    fn paint(
        &mut self,
        prompt: &str,
        text: &str,
        cursor: usize,
        colors: &[&str],
        decor: Decorations<'_>,
    ) -> io::Result<()> {
        self.restore()?;
        let out = self.build(prompt, text, cursor, colors, decor, (cols(), rows()));
        emit(&out)
    }

    fn build(
        &mut self,
        prompt: &str,
        text: &str,
        cursor: usize,
        colors: &[&str],
        decor: Decorations<'_>,
        size: (usize, usize),
    ) -> String {
        let width = size.0.saturating_sub(1).max(2);
        let view = layout(prompt, text, cursor, width, colors);
        let height = size.1;
        let room = height.saturating_sub(2).max(1);
        let start = view.y.saturating_sub(room - 1);
        let end = (start + room).min(view.lines.len());
        let more = start > 0 || end < view.lines.len();
        let show_hint = height >= 2 && (more || !decor.hint.is_empty());
        let mut out = self.begin();
        out.push_str(&view.lines[start..end].join("\r\n"));
        self.badge = None;
        if view.lines.len() == 1 {
            let mut occupied = visible_width(&view.lines[0]);
            if let Some(ghost) = decor.ghost {
                let value = clipped(ghost, width.saturating_sub(occupied));
                occupied += value.width();
                out.push_str(&format!("\x1b[2;38;5;245m{value}\x1b[0m"));
            }
            if !show_hint && let Some(badge) = decor.indicator {
                self.badge = badge.paint(&mut out, text, occupied, width).map(|x| (x, 0));
            }
        }
        let mut below = end - view.y - 1;
        if show_hint {
            below += 1;
            let hint = if more {
                format!(
                    "rows {}–{} of {}  ·  {}",
                    start + 1,
                    end,
                    view.lines.len(),
                    decor.hint
                )
            } else {
                decor.hint.to_owned()
            };
            let label = clipped(&hint, width);
            let occupied = label.width();
            out.push_str(&format!("\r\n\x1b[38;5;110m{label}\x1b[0m"));
            if let Some(badge) = decor.indicator {
                self.badge = badge
                    .paint(&mut out, text, occupied, width)
                    .map(|x| (x, below));
            }
        }
        if below > 0 {
            out.push_str(&format!("\x1b[{below}A"));
        }
        let shape = match decor.cursor_shape {
            bd_editor::CursorShape::Default => {
                if std::mem::take(&mut self.custom_cursor) {
                    "\x1b[0 q"
                } else {
                    ""
                }
            }
            bd_editor::CursorShape::Block => {
                self.custom_cursor = true;
                "\x1b[2 q"
            }
            bd_editor::CursorShape::Beam => {
                self.custom_cursor = true;
                "\x1b[6 q"
            }
            bd_editor::CursorShape::Underline => {
                self.custom_cursor = true;
                "\x1b[4 q"
            }
        };
        out.push_str(&format!(
            "\r\x1b[{}G{shape}\x1b[?25h\x1b[?2026l",
            view.x + 1
        ));
        self.row = view.y - start;
        self.top = start;
        self.bottom = end;
        self.painted_rows = (end - start + usize::from(show_hint)) as u16;
        self.column = view.x;
        out
    }

    /// Resolve a click relative to a fresh terminal cursor report. Neither
    /// clipped lines nor UI rows are valid parts of the logical document.
    pub fn document_row(&self, clicked: usize, row: usize, column: usize) -> Option<usize> {
        let target = (self.top + self.row + clicked).checked_sub(row)?;
        (column == self.column && (self.top..self.bottom).contains(&target)).then_some(target)
    }

    pub fn finish(&mut self, prompt: &str, text: &str) -> io::Result<()> {
        self.paint(
            prompt,
            text,
            text.len(),
            &crate::syntax::colors(text, usize::MAX, self.theme),
            Decorations::default(),
        )?;
        self.row = 0;
        emit("\r\n\x1b[J")
    }
}

#[test]
fn clip_removes_control_sequences_and_keeps_whole_graphemes() {
    assert_eq!(clipped("界e\u{301}ab", 3), "界e\u{301}");
    assert!(!clipped("some\x1b]52;\x07\u{202e}", 60).contains(['\x1b', '\x07', '\u{202e}']));
}

#[test]
fn indicator_aligns_with_hint_row_when_present() {
    let badge = Indicator {
        model: Some("demo"),
        editing: false,
        cloud: false,
    };
    let mut frame = Frame::default();
    let with_hint = frame.build(
        "❯ ",
        "echo hi",
        7,
        &[],
        Decorations {
            hint: "Plan step · Enter run",
            indicator: Some(badge),
            ..Decorations::default()
        },
        (100, 24),
    );
    let (prompt_row, hint_row) = with_hint.split_once("\r\n").unwrap();
    assert!(!prompt_row.contains("CMD ·"));
    assert!(
        hint_row.contains("Plan step · Enter run") && hint_row.contains("CMD · Ctrl+G AI · demo")
    );

    let multiline = frame.build(
        "❯ ",
        "echo a\necho b",
        13,
        &[],
        Decorations {
            hint: "Plan step",
            indicator: Some(badge),
            ..Decorations::default()
        },
        (100, 24),
    );
    assert!(multiline.contains("CMD · Ctrl+G AI · demo"));
}
