//! Read-only lexical cues and structural shell-token edits. Never evaluates
//! substitutions, queries PATH, sources functions or decides execution.
mod highlight;
pub use highlight::colors;

use brush_parser::Token;

/// Preserve literal quotes, substitutions and escapes. Tokenizing cannot
/// evaluate the recalled text or add a submission event.
pub fn last_arg(text: &str) -> Option<String> {
    let tokens = brush_parser::tokenize_str(text).ok()?;
    let token = tokens.iter().rev().find(|t| matches!(t, Token::Word(..)))?;
    let span = token.location();
    Some(
        text.get(span.start.byte_offset..span.end.byte_offset)?
            .into(),
    )
}

/// These are review hints, never a certification that other commands are safe.
pub fn cues(text: &str) -> Vec<&'static str> {
    let mut flags = Vec::new();
    let Ok(tokens) = brush_parser::tokenize_str(text) else {
        return vec!["inspect syntax"];
    };
    for token in tokens {
        let flag = match token.to_str() {
            "sudo" | "doas" | "pkexec" => "elevation",
            "rm" | "rmdir" | "truncate" | "mkfs" | "dd" => "destructive operation",
            ">" | ">|" | "&>" => "file replacement",
            "eval" | "source" | "bash" | "sh" => "additional evaluation",
            _ => continue,
        };
        if !flags.contains(&flag) {
            flags.push(flag)
        }
    }
    flags
}

/// A token or pipeline stage is selected from byte spans, never expanded.
/// Repeating token selection expands word -> pipeline stage -> whole draft.
pub fn select(d: &mut bd_editor::Draft, pipeline: bool) -> bool {
    let Ok(tokens) = brush_parser::tokenize_str(d.text()) else {
        return false;
    };
    let cursor = d.cursor();
    let (mut start, mut end, mut word) = (0, d.text().len(), None);
    for token in tokens {
        let span = token.location();
        let range = span.start.byte_offset..span.end.byte_offset;
        if d.text().get(range.clone()).is_none() {
            return false;
        }
        if range.contains(&cursor) || (range.end == cursor && word.is_none()) {
            word = Some(range.clone());
        }
        if matches!(
            token,
            Token::Operator(ref op, _) if matches!(op.as_str(), "|" | "|&" | "&&" | "||" | ";" | "\n" | "&")
        ) {
            if range.end <= cursor {
                start = range.end;
            } else {
                end = range.start;
                break;
            }
        }
    }
    let stage = d.text().get(start..end).and_then(|s| {
        let lo = start + s.len() - s.trim_start().len();
        let hi = lo + s.trim().len();
        (lo < hi).then_some(lo..hi)
    });
    let current = d.selection();
    let target = if pipeline {
        if current == stage && !d.text().is_empty() {
            Some(0..d.text().len())
        } else {
            stage
        }
    } else if current.is_some() && current == word && stage != word {
        stage
    } else if current.is_some() && current == stage && !d.text().is_empty() {
        Some(0..d.text().len())
    } else {
        word
    };
    target.is_some_and(|r| d.select(r))
}

/// Cycle bare -> single-quoted -> double-quoted -> bare on the token at cursor.
pub fn toggle_quote(d: &mut bd_editor::Draft) -> bool {
    let Ok(tokens) = brush_parser::tokenize_str(d.text()) else {
        return false;
    };
    let cursor = d.cursor();
    let range = tokens.into_iter().find_map(|token| {
        let Token::Word(_, _) = token else {
            return None;
        };
        let span = token.location();
        let r = span.start.byte_offset..span.end.byte_offset;
        (r.contains(&cursor) || r.end == cursor).then_some(r)
    });
    let Some(range) = range else { return false };
    let Some(raw) = d.text().get(range.clone()) else {
        return false;
    };
    let next = if let Some(inner) = raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\''))
        && !inner.contains('\'')
    {
        let mut out = String::from("\"");
        for ch in inner.chars() {
            if matches!(ch, '"' | '\\' | '$' | '`') {
                out.push('\\');
            }
            out.push(ch);
        }
        out.push('"');
        out
    } else if let Some(inner) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
        && !inner.contains('\\')
        && !inner.contains('"')
    {
        if !inner.is_empty()
            && !inner.chars().any(|c| {
                c.is_whitespace()
                    || matches!(
                        c,
                        '|' | '&' | ';' | '(' | ')' | '<' | '>' | '\'' | '$' | '`'
                    )
            })
        {
            inner.to_owned()
        } else {
            format!("'{}'", inner.replace('\'', "'\\''"))
        }
    } else {
        format!("'{}'", raw.replace('\'', "'\\''"))
    };
    d.edit(range, &next);
    true
}

/// Preserve indentation on continuation newlines, adding two spaces after
/// block openers when outside single or double quotes.
pub fn continuation_indent(text: &str, cursor: usize) -> String {
    let prefix = text.get(..cursor).unwrap_or(text);
    let mut quote = 0u8;
    let bytes = prefix.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if quote == 0 {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if matches!(b, b'\'' | b'"') {
                quote = b;
            }
        } else if quote == b'"' && b == b'\\' {
            i += 2;
            continue;
        } else if b == quote {
            quote = 0;
        }
        i += 1;
    }
    if quote != 0 {
        return String::new();
    }
    let line = prefix.rsplit('\n').next().unwrap_or("");
    let indent: String = line
        .chars()
        .take_while(|c| matches!(c, ' ' | '\t'))
        .collect();
    let trimmed = line.trim_end();
    let opens = trimmed.ends_with(['{', '(', '|'])
        || trimmed.ends_with("&&")
        || trimmed.ends_with("||")
        || matches!(
            trimmed.split_whitespace().last(),
            Some("then" | "do" | "else" | "elif" | "in")
        );
    if opens { format!("{indent}  ") } else { indent }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bd_ui::Theme;

    #[test]
    fn last_argument_is_literal() {
        assert_eq!(
            last_arg("printf '%s' 'two words'").as_deref(),
            Some("'two words'")
        );
        assert_eq!(
            last_arg("echo $(echo test)").as_deref(),
            Some("$(echo test)")
        );
    }

    #[test]
    fn cues_are_based_on_tokens() {
        assert_eq!(
            cues("sudo rm a >log"),
            ["elevation", "destructive operation", "file replacement"]
        );
        assert!(cues("echo 'rm -rf'").is_empty());
    }

    #[test]
    fn selection_keeps_quoted_pipes_and_expands() {
        let mut d = bd_editor::Draft::default();
        d.insert("echo 'a | b' | tr a c");
        d.move_to(8, false);
        assert!(select(&mut d, false));
        assert_eq!(&d.text()[d.selection().unwrap()], "'a | b'");
        assert!(select(&mut d, false));
        assert_eq!(&d.text()[d.selection().unwrap()], "echo 'a | b'");
        assert!(select(&mut d, false));
        assert_eq!(&d.text()[d.selection().unwrap()], "echo 'a | b' | tr a c");
    }

    #[test]
    fn partial_input_brackets_quote_toggle_and_indent() {
        let cols = highlight::themed("echo (a) \"unclosed", 5, Theme::Vesper);
        assert!(!cols[0].is_empty() && cols[5] == cols[7] && !cols[9].is_empty());
        assert!(highlight::themed("echo hi", 0, Theme::Mono).is_empty());
        assert_eq!(
            colors("echo hi", 0, Theme::Vesper).is_empty(),
            std::env::var_os("NO_COLOR").is_some()
        );
        let mut d = bd_editor::Draft::default();
        d.insert("echo hello");
        assert!(toggle_quote(&mut d) && d.text() == "echo 'hello'");
        assert!(toggle_quote(&mut d) && d.text() == "echo \"hello\"");
        assert!(toggle_quote(&mut d) && d.text() == "echo hello");
        assert_eq!(continuation_indent("if true; then", 13), "  ");
        assert_eq!(continuation_indent("echo 'open", 10), "");
    }
}
