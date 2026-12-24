//! Streaming terminal Markdown formatter for untrusted model prose. Strips all
//! raw escapes first, then applies bounded ANSI styling for headings, lists,
//! inline bold/code and fenced code blocks without delaying normal tokens.
use std::env;

const RESET: &str = "\x1b[0m";
const BOLD_ON: &str = "\x1b[1m";
const BOLD_OFF: &str = "\x1b[22m";
const HEADING: &str = "\x1b[1;38;5;110m";
const BULLET: &str = "\x1b[38;5;174m•\x1b[0m ";
const INLINE_CODE: &str = "\x1b[38;5;116m";
const FENCE_BAR: &str = "\x1b[2;38;5;245m";
const FENCE_CODE: &str = "\x1b[38;5;150m";

pub struct Markdown {
    protocol: bd_agent::Prose,
    color: bool,
    bol: bool,
    bol_buf: String,
    fence: bool,
    fence_header: bool,
    heading: bool,
    eat_spaces: bool,
    bold: bool,
    code: bool,
    pending_star: bool,
}

impl Default for Markdown {
    fn default() -> Self {
        Self::new(env::var_os("NO_COLOR").is_none())
    }
}

impl Markdown {
    pub fn new(color: bool) -> Self {
        Self {
            protocol: bd_agent::Prose::default(),
            color,
            bol: true,
            bol_buf: String::new(),
            fence: false,
            fence_header: false,
            heading: false,
            eat_spaces: false,
            bold: false,
            code: false,
            pending_star: false,
        }
    }

    /// Clean one streamed fragment and render complete styling tokens immediately.
    pub fn feed(&mut self, piece: &str) -> String {
        let piece = self.protocol.feed(piece);
        let cleaned = weft::context::clean_text(&piece, None)
            .0
            .replace('\t', "    ");
        let mut out = String::with_capacity(cleaned.len() + 16);
        for ch in cleaned.chars() {
            self.push_char(ch, &mut out);
        }
        out
    }

    /// Flush any short buffered marker and reset open terminal attributes.
    pub fn finish(&mut self) -> String {
        let mut out = String::new();
        for ch in self.protocol.finish().chars() {
            self.push_char(ch, &mut out);
        }
        if !self.bol_buf.is_empty() {
            let pending = std::mem::take(&mut self.bol_buf);
            if self.fence {
                if self.color {
                    out.push_str(FENCE_CODE);
                }
                out.push_str(&pending);
            } else {
                for ch in pending.chars() {
                    self.push_inline(ch, &mut out);
                }
            }
        }
        if self.pending_star {
            self.pending_star = false;
            out.push('*');
        }
        if self.color && (self.bold || self.code || self.heading || self.fence) {
            out.push_str(RESET);
        }
        self.bold = false;
        self.code = false;
        self.heading = false;
        self.eat_spaces = false;
        self.fence = false;
        self.fence_header = false;
        self.bol = true;
        out
    }

    fn push_char(&mut self, ch: char, out: &mut String) {
        if self.fence_header {
            if ch == '\n' {
                let lang = self.bol_buf.trim().to_owned();
                self.bol_buf.clear();
                self.fence_header = false;
                self.bol = true;
                self.emit_fence_bar(&lang, out);
            } else if self.bol_buf.len() < 32 {
                self.bol_buf.push(ch);
            }
            return;
        }
        if ch == '\n' {
            self.flush_line_end(out);
            return;
        }
        if self.bol {
            self.push_bol(ch, out);
        } else if self.fence {
            out.push(ch);
        } else {
            self.push_inline(ch, out);
        }
    }

    fn flush_line_end(&mut self, out: &mut String) {
        if self.bol && !self.bol_buf.is_empty() {
            let pending = std::mem::take(&mut self.bol_buf);
            if pending.trim() == "```" {
                self.toggle_fence(out);
                return;
            }
            if self.fence {
                if self.color {
                    out.push_str(FENCE_CODE);
                }
                out.push_str(&pending);
            } else {
                self.bol = false;
                for c in pending.chars() {
                    self.push_inline(c, out);
                }
            }
        }
        if self.pending_star {
            self.pending_star = false;
            out.push('*');
        }
        if self.color && (self.bold || self.code || self.heading || self.fence) {
            out.push_str(RESET);
        }
        self.bold = false;
        self.code = false;
        self.heading = false;
        self.eat_spaces = false;
        out.push_str("\r\n");
        self.bol = true;
    }

    fn push_bol(&mut self, ch: char, out: &mut String) {
        self.bol_buf.push(ch);
        let buf = self.bol_buf.as_str();
        if self.fence {
            if buf == "```" {
                self.bol_buf.clear();
                self.toggle_fence(out);
                return;
            }
            if "```".starts_with(buf) {
                return;
            }
            let text = std::mem::take(&mut self.bol_buf);
            self.bol = false;
            if self.color {
                out.push_str(FENCE_CODE);
            }
            out.push_str(&text);
            return;
        }
        if buf == "```" {
            self.bol_buf.clear();
            self.toggle_fence(out);
            return;
        }
        if "```".starts_with(buf) {
            return;
        }
        // Headings: up to 4 `#` followed by space.
        if let Some(rest) = buf.strip_suffix(' ')
            && !rest.is_empty()
            && rest.len() <= 4
            && rest.chars().all(|c| c == '#')
        {
            self.bol_buf.clear();
            self.bol = false;
            self.heading = true;
            if self.color {
                out.push_str(HEADING);
            }
            return;
        }
        if buf.len() <= 4 && buf.chars().all(|c| c == '#') {
            return;
        }
        // Unordered list item: optional leading spaces (<= 6), `*` or `-`, then space.
        let indent = buf.bytes().take_while(|&b| b == b' ').count();
        let after = &buf[indent..];
        if indent <= 6 {
            if after.is_empty() || after == "*" || after == "-" {
                return;
            }
            if after == "* " || after == "- " {
                let spaces = &buf[..indent];
                out.push_str(spaces);
                if self.color {
                    out.push_str(BULLET);
                } else {
                    out.push_str("• ");
                }
                self.bol_buf.clear();
                self.bol = false;
                self.eat_spaces = true;
                return;
            }
        }
        // Not a recognized block prefix: emit immediately as inline content.
        let text = std::mem::take(&mut self.bol_buf);
        self.bol = false;
        for c in text.chars() {
            self.push_inline(c, out);
        }
    }

    fn toggle_fence(&mut self, out: &mut String) {
        if self.fence {
            self.fence = false;
            self.bol = false;
            self.emit_fence_bar("", out);
        } else {
            self.fence = true;
            self.fence_header = true;
            self.bol = false;
        }
    }

    fn emit_fence_bar(&self, lang: &str, out: &mut String) {
        if self.color {
            out.push_str(FENCE_BAR);
        }
        if lang.is_empty() {
            out.push_str("──────────");
        } else {
            out.push_str("─── ");
            out.push_str(lang);
            out.push_str(" ───");
        }
        if self.color {
            out.push_str(RESET);
        }
        if self.fence {
            out.push_str("\r\n");
        }
    }

    fn push_inline(&mut self, ch: char, out: &mut String) {
        if self.eat_spaces {
            if ch == ' ' {
                return;
            }
            self.eat_spaces = false;
        }
        if self.code {
            if ch == '`' {
                self.code = false;
                if self.color {
                    out.push_str(RESET);
                    if self.heading {
                        out.push_str(HEADING);
                    } else if self.bold {
                        out.push_str(BOLD_ON);
                    }
                }
            } else {
                out.push(ch);
            }
            return;
        }
        if self.pending_star {
            self.pending_star = false;
            if ch == '*' {
                self.bold = !self.bold;
                if self.color && !self.heading {
                    out.push_str(if self.bold { BOLD_ON } else { BOLD_OFF });
                }
                return;
            }
            out.push('*');
        }
        if ch == '`' {
            self.code = true;
            if self.color {
                out.push_str(INLINE_CODE);
            }
            return;
        }
        if ch == '*' {
            self.pending_star = true;
            return;
        }
        out.push(ch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams_markdown_across_chunk_boundaries_and_strips_escapes() {
        let mut md = Markdown::new(true);
        let mut out = String::new();
        for piece in [
            "## ",
            "Summary\n",
            "*   **CPU:** ",
            "`Ryzen 9`",
            "\n```",
            "bash\n",
            "echo \"**literal**\" \x1b]52;X\x07\n",
            "```\n",
        ] {
            out.push_str(&md.feed(piece));
        }
        out.push_str(&md.finish());
        assert!(out.contains(&format!("{HEADING}Summary{RESET}\r\n")));
        assert!(out.contains(&format!(
            "{BULLET}{BOLD_ON}CPU:{BOLD_OFF} {INLINE_CODE}Ryzen 9{RESET}\r\n"
        )));
        assert!(out.contains("─── bash ───"));
        assert!(out.contains("echo \"**literal**\" "));
        assert!(!out.contains("\x1b]52"));
    }

    #[test]
    fn plain_tokens_stream_without_buffering_and_no_color_emits_no_escapes() {
        let mut colored = Markdown::new(true);
        assert_eq!(colored.feed("café"), "café");
        assert_eq!(colored.feed("\x1b]52;X\x07world"), "world");
        assert_eq!(colored.finish(), "");

        let mut plain = Markdown::new(false);
        let mut text = plain.feed("## Title\n- **Bold** and `code`\n");
        text.push_str(&plain.finish());
        assert!(!text.contains('\x1b'));
        assert!(text.contains("Title\r\n• Bold and code\r\n"));
    }
}
