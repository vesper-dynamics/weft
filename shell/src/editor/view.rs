//! Build prompt decorations independently of input and submission.
use super::Editor;
use crate::display::inline::{self, Inline};
use crate::{
    control::Control,
    display::{Decorations, Frame},
    terminal,
};
use bd_editor::{Line, layout::visible_width};
use bd_ui::history;
use std::io;
use unicode_width::UnicodeWidthStr;

impl Editor {
    pub(super) fn draw(
        &self,
        frame: &mut Frame,
        ps: &str,
        line: &mut Line,
        cwd: &str,
        parked: Option<&Line>,
    ) -> io::Result<()> {
        if line.searching() {
            let size = inline::size();
            let snapshot = &self.engine.history;
            let capacity = history::capacity(size, snapshot.entries().len());
            if let Some(view) = line.history_view(snapshot, capacity) {
                let rows: Vec<_> = view
                    .rows
                    .iter()
                    .map(|hit| history::Row {
                        command: &hit.entry.command,
                        directory: &hit.entry.directory,
                        status: hit.entry.status,
                        elapsed_ms: hit.entry.elapsed_ms,
                        selected: hit.selected,
                        similarity: hit.similarity,
                        highlights: &hit.highlights,
                    })
                    .collect();
                let panel = history::render(
                    size,
                    inline::colors(self.options.theme),
                    view.query,
                    view.error,
                    view.total,
                    capacity,
                    &rows,
                );
                return Inline::new(frame, ps, &line.draft).draw(panel, size);
            }
        }
        let editing = parked.is_some();
        let mut hint = line.status(self.engine.preferences.mode);
        let context = if let Some(original) = parked {
            let scope = if original.draft.selection().is_some() {
                "selection"
            } else {
                "draft"
            };
            format!("Enter send {scope} + instruction · Ctrl+C restore")
        } else {
            self.control.hint()
        };
        if !context.is_empty() {
            if !hint.is_empty() {
                hint.push_str(" · ");
            }
            hint.push_str(&context);
        }
        // Right must never insert a hidden suffix, even when a narrow
        // window would otherwise clip the last arguments of the command.
        let text = line.draft.text();
        let cells = if editing || Control::is_control(text) || text.contains(['\n', '\t']) {
            0
        } else {
            terminal::size()
                .0
                .saturating_sub(1 + visible_width(ps) + text.width())
        };
        line.set_hint_space(cells);
        let ghost = line.ghost(&self.engine.preferences, &self.engine.history, cwd);
        let extra = line.rows_at(
            ps,
            &self.engine.preferences,
            &self.engine.history,
            terminal::size().0.saturating_sub(1),
        );
        frame.draw(
            ps,
            &line.draft,
            self.options.theme,
            Decorations {
                hint: &hint,
                indicator: Some(self.control.indicator(editing)),
                ghost,
                extra,
                cursor_shape: line.cursor_shape(self.engine.preferences.mode),
            },
        )
    }
}
