//! Cell-aware help output. Labels share one column across sections. Narrow
//! screens get stacked descriptions and the index loses its second column.
use crate::panel::safe;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub type Rows = &'static [(&'static str, &'static str)];
pub type Section = (&'static str, Rows);

#[derive(Default)]
pub struct Page {
    lines: Vec<Line>,
}

enum Line {
    Title(String),
    Group(&'static str),
    Note(String),
    Row(String, &'static str),
    Index(Section, Section),
}

impl Page {
    pub fn title(&mut self, title: impl Into<String>) {
        self.lines.push(Line::Title(title.into()));
    }

    pub fn group(&mut self, title: &'static str) {
        self.lines.push(Line::Group(title));
    }

    pub fn note(&mut self, text: impl Into<String>) {
        self.lines.push(Line::Note(text.into()));
    }

    pub fn row(&mut self, label: impl Into<String>, description: &'static str) {
        self.lines.push(Line::Row(label.into(), description));
    }

    pub fn rows(&mut self, rows: Rows) {
        for &(label, text) in rows {
            self.row(label, text);
        }
    }

    pub fn pair(&mut self, a: Section, b: Section) {
        self.lines.push(Line::Index(a, b));
    }

    pub fn render(&self, width: usize, color: bool) -> String {
        // Reserve the terminal's final cell to avoid delayed wrapping.
        let width = width.saturating_sub(1).clamp(1, 98);
        let label = self
            .lines
            .iter()
            .map(|line| match line {
                Line::Row(key, _) => key.width(),
                Line::Index(a, b) => {
                    a.1.iter()
                        .chain(b.1)
                        .map(|(key, _)| key.width())
                        .max()
                        .unwrap_or(0)
                }
                _ => 0,
            })
            .max()
            .unwrap_or(0);
        let mut out = Canvas {
            width,
            label,
            color,
            rows: vec![],
        };
        for line in &self.lines {
            match line {
                Line::Title(s) => out.wrap(s, 0, Style::Title),
                Line::Note(s) => out.wrap(s, 2, Style::Text),
                Line::Group(s) => out.group(s),
                Line::Row(key, text) => out.row(key, text),
                Line::Index(a, b) => out.pair(*a, *b),
            }
        }
        out.rows.join("\n")
    }
}

#[derive(Clone, Copy)]
enum Style {
    Title,
    Section,
    Key,
    Text,
}

struct Canvas {
    width: usize,
    label: usize,
    color: bool,
    rows: Vec<String>,
}

impl Canvas {
    fn paint(&self, s: &str, style: Style) -> String {
        // Only our own style codes may reach the terminal.
        let text = safe(s).replace(['\r', '\n'], " ");
        if !self.color {
            return text;
        }
        let sgr = match style {
            Style::Title => "1;38;5;174",
            Style::Section => "1;38;5;152",
            Style::Key => "38;5;116",
            Style::Text => return text,
        };
        format!("\x1b[{sgr}m{text}\x1b[0m")
    }

    fn group(&mut self, name: &str) {
        self.rows.push(String::new());
        self.wrap(name, 0, Style::Section);
    }

    fn wrap(&mut self, text: &str, indent: usize, style: Style) {
        let indent = indent.min(self.width.saturating_sub(10));
        for part in wrap(text, self.width - indent) {
            self.rows
                .push(format!("{}{}", " ".repeat(indent), self.paint(part, style)));
        }
    }

    fn cell(&self, key: &str, text: &str) -> String {
        let pad = " ".repeat(self.label.saturating_sub(key.width()) + 2);
        format!(
            "  {}{pad}{}",
            self.paint(key, Style::Key),
            self.paint(text, Style::Text)
        )
    }

    fn row(&mut self, key: &str, desc: &str) {
        let start = self.label + 4;
        if self.width < start + 16 {
            self.wrap(key, 2, Style::Key);
            self.wrap(desc, 4, Style::Text);
        } else {
            let mut parts = wrap(desc, self.width - start);
            self.rows
                .push(self.cell(key, parts.next().unwrap_or_default()));
            for rest in parts {
                self.rows.push(format!(
                    "{}{}",
                    " ".repeat(start),
                    self.paint(rest, Style::Text)
                ));
            }
        }
    }

    fn pair(&mut self, a: Section, b: Section) {
        let widest = |section: Section| {
            section
                .1
                .iter()
                .map(|(_, s)| self.label + 4 + s.width())
                .max()
                .unwrap_or(0)
                .max(section.0.width())
        };
        let split = self.width.div_ceil(2);
        if widest(a) + 3 > split || widest(b) > self.width - split {
            for (name, rows) in [a, b] {
                self.group(name);
                for &(key, text) in rows {
                    self.row(key, text);
                }
            }
            return;
        }
        self.rows.push(String::new());
        self.rows.push(format!(
            "{}{}{}",
            self.paint(a.0, Style::Section),
            " ".repeat(split - a.0.width()),
            self.paint(b.0, Style::Section)
        ));
        for i in 0..a.1.len().max(b.1.len()) {
            let (mut row, len) = a.1.get(i).map_or((String::new(), 0), |(key, text)| {
                (self.cell(key, text), self.label + 4 + text.width())
            });
            if let Some((key, text)) = b.1.get(i) {
                row.push_str(&" ".repeat(split - len));
                row.push_str(&self.cell(key, text));
            }
            self.rows.push(row);
        }
    }
}

// Prefer a whole word, falling back to a grapheme for long command operands.
fn wrap(mut text: &str, width: usize) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        if text.is_empty() {
            return None;
        }
        let mut used = 0;
        let mut end = text.len();
        for (i, g) in text.grapheme_indices(true) {
            used += g.width();
            if used > width && i > 0 {
                end = text[..i].rfind(' ').filter(|&j| j > 0).unwrap_or(i);
                break;
            }
        }
        let (line, tail) = text.split_at(end);
        text = tail.trim_start();
        Some(line.trim_end())
    })
}
