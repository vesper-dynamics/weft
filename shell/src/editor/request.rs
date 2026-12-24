//! Explicit help and inference operate on an instruction, never the live
//! command stream. Restore the parked line on success, cancellation or error.
use super::Editor;
use crate::terminal::emit;
use bd_editor::Line;
use brush_core::ShellExtensions;
use brush_interactive::ShellRef;
use std::{io, time::Instant};

impl Editor {
    pub(super) async fn request(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        input: &str,
        original: Option<Line>,
    ) -> io::Result<Line> {
        let start = Instant::now();
        if self.diagnostics.tracing() && !self.options.private {
            self.control.begin_trace(start);
        }
        let mut next = Line::default();
        let mut pending = crate::busy::Pending::default();
        let (kind, args) = input.split_once(char::is_whitespace).unwrap_or((input, ""));
        let result = if let Some(line) = &original {
            crate::busy::wait(
                self.control.revise_draft(shell, &line.draft, input),
                &mut pending,
            )
            .await
        } else if kind == "/help" {
            self.control.dismiss();
            emit(&format!(
                "{}\r\n",
                crate::help::render(args, &self.engine.preferences)
            ))
            .map_err(Into::into)
        } else if kind == "/editor" {
            self.control.dismiss();
            self.options
                .manage(&mut self.engine, args, &mut self.recall)
        } else {
            // Bind any proposal to the actual target before restoring
            // typeahead. Typing during generation invalidates the offer.
            let result = crate::busy::wait(
                self.control.dispatch(shell, input, &next.draft),
                &mut pending,
            )
            .await;
            pending.restore(&mut next.draft);
            result
        };
        self.diagnostics.record(
            if original.is_some() { "/edit" } else { kind },
            start,
            result.is_ok(),
            self.control.take_metrics(),
        );
        if let Err(e) = result {
            crate::panel::line(&format!("\nweft · {e:#}")).map_err(io::Error::other)?;
        }
        Ok(original.unwrap_or(next))
    }
}
