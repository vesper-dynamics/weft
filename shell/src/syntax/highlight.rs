//! Theme-aware lexical syntax colors, partial-quote fallback and matching
//! bracket emphasis. Read-only: never evaluates expansions or probes PATH.
use bd_ui::{Role, Theme};
use brush_parser::Token;

struct Palette {
    command: &'static str,
    operator: &'static str,
    string: &'static str,
    option: &'static str,
    expansion: &'static str,
    comment: &'static str,
    error: &'static str,
    bracket: &'static str,
}

fn palette(theme: Theme) -> Option<Palette> {
    if theme == Theme::Mono {
        return None;
    }
    Some(Palette {
        command: theme.ansi_fg(Role::Accent),
        operator: theme.ansi_fg(Role::Keyword),
        string: theme.ansi_fg(Role::Literal),
        option: theme.ansi_fg(Role::Muted),
        expansion: theme.ansi_fg(Role::Changed),
        comment: theme.ansi_fg(Role::Comment),
        error: theme.ansi_fg(Role::Diagnostic),
        bracket: theme.ansi_fg(Role::FocusMatch),
    })
}

/// One entry per byte. Rendering samples at grapheme starts. Partial input
/// falls back to a lexical scan so unclosed quotes never flash unstyled.
pub fn colors(text: &str, cursor: usize, theme: Theme) -> Vec<&'static str> {
    if bd_ui::no_color() {
        return Vec::new();
    }
    themed(text, cursor, theme)
}

pub(super) fn themed(text: &str, cursor: usize, theme: Theme) -> Vec<&'static str> {
    if text.len() > 4096 {
        return Vec::new();
    }
    let Some(pal) = palette(theme) else {
        return Vec::new();
    };
    let mut cells = vec![""; text.len()];
    if let Ok(tokens) = brush_parser::tokenize_str(text) {
        let mut command = true;
        for token in tokens {
            let span = token.location();
            let Some(slice) = cells.get_mut(span.start.byte_offset..span.end.byte_offset) else {
                continue;
            };
            match &token {
                Token::Operator(op, _) => {
                    slice.fill(pal.operator);
                    command = matches!(op.as_str(), ";" | "|" | "||" | "&&" | "&" | "(" | "\n");
                }
                Token::Word(word, _) => {
                    slice.fill(word_color(word, command, &pal));
                    command = false;
                }
            }
        }
        color_comments(text, &mut cells, pal.comment);
    } else {
        partial_scan(text, &mut cells, &pal);
    }
    highlight_brackets(text, cursor, &mut cells, pal.bracket);
    cells
}

fn word_color(word: &str, command: bool, pal: &Palette) -> &'static str {
    if word.starts_with(['\'', '"']) {
        pal.string
    } else if word.starts_with('$') {
        pal.expansion
    } else if command {
        pal.command
    } else if word.starts_with('-') {
        pal.option
    } else {
        ""
    }
}

fn color_comments(text: &str, cells: &mut [&'static str], color: &'static str) {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#'
            && cells[i].is_empty()
            && (i == 0 || matches!(bytes[i - 1], b' ' | b'\t' | b'\n' | b';' | b'|' | b'&'))
        {
            let end = text[i..].find('\n').map_or(bytes.len(), |n| i + n);
            cells[i..end].fill(color);
            i = end;
        } else {
            i += 1;
        }
    }
}

fn partial_scan(text: &str, cells: &mut [&'static str], pal: &Palette) {
    let bytes = text.as_bytes();
    let (mut i, mut command) = (0, true);
    while i < bytes.len() {
        match bytes[i] {
            b' ' | b'\t' => i += 1,
            b'\n' => {
                command = true;
                i += 1;
            }
            b'#' => {
                let end = text[i..].find('\n').map_or(bytes.len(), |n| i + n);
                cells[i..end].fill(pal.comment);
                i = end;
            }
            b'|' | b'&' | b';' | b'<' | b'>' => {
                let start = i;
                while i < bytes.len() && bytes[i] == bytes[start] && i - start < 2 {
                    i += 1;
                }
                cells[start..i].fill(pal.operator);
                command = matches!(&text[start..i], ";" | "|" | "||" | "&&" | "&");
            }
            q @ (b'\'' | b'"') => {
                let start = i;
                i += 1;
                let mut closed = false;
                while i < bytes.len() {
                    if q == b'"' && bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == q {
                        i += 1;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                cells[start..i].fill(if closed { pal.string } else { pal.error });
                command = false;
            }
            _ => {
                let start = i;
                while i < bytes.len()
                    && !matches!(
                        bytes[i],
                        b' ' | b'\t' | b'\n' | b'|' | b'&' | b';' | b'<' | b'>' | b'\'' | b'"'
                    )
                {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                cells[start..i].fill(word_color(&text[start..i], command, pal));
                command = false;
            }
        }
    }
}

fn highlight_brackets(text: &str, cursor: usize, cells: &mut [&'static str], color: &'static str) {
    let bytes = text.as_bytes();
    let probe = [cursor, cursor.saturating_sub(1)].into_iter().find(|&pos| {
        pos < bytes.len() && matches!(bytes[pos], b'(' | b')' | b'[' | b']' | b'{' | b'}')
    });
    let Some(at) = probe else { return };
    let mut stack: Vec<(u8, usize)> = Vec::new();
    let (mut i, mut quote) = (0, 0u8);
    while i < bytes.len() {
        let b = bytes[i];
        if quote == 0 {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if matches!(b, b'\'' | b'"') {
                quote = b;
            } else if matches!(b, b'(' | b'[' | b'{') {
                stack.push((b, i));
            } else if matches!(b, b')' | b']' | b'}') {
                let open = match b {
                    b')' => b'(',
                    b']' => b'[',
                    _ => b'{',
                };
                if let Some((k, start)) = stack.pop()
                    && k == open
                    && (start == at || i == at)
                {
                    cells[start] = color;
                    cells[i] = color;
                    return;
                }
            }
        } else if quote == b'"' && b == b'\\' {
            i += 2;
            continue;
        } else if b == quote {
            quote = 0;
        }
        i += 1;
    }
}
