//! Park both live drafts while F2 owns focus. Apply a change in editing
//! mode or recall privacy to both sides before restoring the prompt.
use super::{Editor, workbench};
use crate::{
    display::{Frame, inline::Inline},
    terminal::Wake,
};
use bd_editor::Line;

impl Editor {
    pub(super) async fn palette(
        &mut self,
        cwd: &str,
        frame: &mut Frame,
        ps: &str,
        line: &mut Line,
        parked: Option<&mut Line>,
        wake: &mut Wake,
    ) {
        let mode = self.engine.preferences.mode;
        let private = self.options.private;
        if let Err(error) = self
            .open_panel(
                workbench::Page::Palette,
                cwd,
                Inline::new(frame, ps, &line.draft),
                wake,
            )
            .await
        {
            line.draft.hint = error.to_string();
        }
        for draft in std::iter::once(line).chain(parked) {
            if self.engine.preferences.mode != mode {
                draft.enter_insert();
            }
            if self.options.private && !private {
                draft.forget_recall();
            }
        }
    }
}
