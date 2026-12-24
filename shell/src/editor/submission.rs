//! Sole interactive handoff to Brush. The editor loop calls this only for
//! an explicit Submit after instructions, menus and controls have been routed.
use super::Editor;
use crate::{display::Frame, terminal::emit};
use bd_editor::Draft;
use brush_core::ShellExtensions;
use brush_interactive::{ReadResult, ShellRef};
use brush_parser::ParseError;
use std::io;

/// The private field prevents a model reply, pasted text, or a remembered
/// proposal from being used as a human submission by the receipt code.
pub(crate) struct SubmittedLine(String);

impl SubmittedLine {
    pub(crate) fn text(&self) -> &str {
        &self.0
    }
}

fn incomplete(error: ParseError) -> bool {
    match error {
        ParseError::ParsingAtEndOfInput => true,
        ParseError::Tokenizing { inner, .. } => inner.is_incomplete(),
        _ => false,
    }
}

impl Editor {
    pub(super) async fn submit_line(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        frame: &mut Frame,
        prompt: &str,
        draft: &mut Draft,
        cwd: &str,
    ) -> io::Result<Option<ReadResult>> {
        if let Err(error) = shell.lock().await.parse_string(draft.text()) {
            if incomplete(error) {
                // At the end this appends a continuation. In the middle
                // split at the caret without deleting any selected bytes.
                let at = draft.cursor();
                let indent = crate::syntax::continuation_indent(draft.text(), at);
                let inserted = format!("\n{indent}");
                draft.edit(at..at, &inserted);
                return Ok(None);
            }
            // Brush must still report real shell syntax errors. An invalid
            // command cannot provide evidence for a staged plan step.
            self.control.dismiss();
        }
        let prompt = if self.options.transient {
            "› "
        } else {
            prompt
        };
        frame.finish(prompt, draft.text())?;
        if self.options.use_markers() {
            emit("\x1b]133;C\x07")?;
            self.command_marker = true;
        }
        // Do all fallible terminal work first. Recall, a plan receipt and
        // Brush must now receive exactly the same human-edited bytes.
        let input = SubmittedLine(draft.text().to_owned());
        self.recall.submit(input.text(), cwd, self.options.private);
        self.control.submitted(&input, self.options.private);
        Ok(Some(ReadResult::Input(input.0)))
    }
}
