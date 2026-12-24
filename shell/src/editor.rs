//! Brush adapter. The editor crate owns editing state. This host owns the
//! terminal lease, shell parser, explicit model requests and final submission.
mod atuin;
mod clipboard;
mod external;
mod jobs;
mod native_prompt;
mod options;
mod palette;
mod picker;
mod prompt;
mod recall;
mod request;
mod snippets;
mod storage;
mod submission;
mod typo;
mod view;
mod workbench;

pub(crate) use submission::SubmittedLine;

use crate::{
    completion::complete,
    control::Control,
    display::{Frame, inline::Inline},
    terminal::{self, emit},
};
use brush_core::ShellExtensions;
use brush_interactive::{InputBackend, InteractivePrompt, ReadResult, ShellError, ShellRef};

use bd_editor::{Intent, Line};

#[derive(Default)]
pub struct Editor {
    pub diagnostics: crate::diagnostics::Diagnostics,
    engine: bd_editor::Editor,
    options: options::Options,
    recall: recall::Recall,
    control: Control,
    command_marker: bool,
    warned_exit: bool,
    stopped_jobs: Vec<usize>,
    last_status: u8,
    last_elapsed_ms: u64,
    last_jobs: usize,
    messages: bd_editor::Messages,
}

impl Editor {
    #[cfg(feature = "ai")]
    pub fn configure(&mut self, profile: crate::settings::Profile) {
        self.control.configure(profile)
    }
    pub fn disable(&mut self, reason: &'static str) {
        self.control.disable(reason)
    }
    pub fn load(&mut self, path: &std::path::Path) -> anyhow::Result<()> {
        let mut options = options::Options::load(path)?;
        self.engine.preferences = std::mem::take(&mut options.editing);
        self.recall.storage = options.history.take();
        self.recall.reset_cursor();
        self.options = options;
        Ok(())
    }
    /// Defer backend selection until Brush has run the user's startup files.
    pub fn allow_auto_history(&mut self) {
        self.recall.allow_auto = true;
    }
}

impl InputBackend for Editor {
    async fn read_line(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        prompt: InteractivePrompt,
    ) -> Result<ReadResult, ShellError> {
        let mut wake = terminal::Wake::new();
        let (mut lease, cwd) = self.begin_prompt(shell).await?;
        self.poll_jobs(shell).await;
        let mut synced = (0, 0);
        let mut frame = Frame::default();
        frame.attach(&mut lease)?;
        frame.print_above(&self.messages)?;
        let mut prompt = self.resolve_prompt(&cwd, &prompt.prompt);
        let markers = self.options.use_markers();
        if markers {
            emit("\x1b]133;A\x07")?;
        }
        if let Some((head, tail)) = prompt.rsplit_once('\n') {
            emit(&head.replace('\n', "\r\n"))?;
            emit("\r\n")?;
            prompt = tail.to_owned();
        }
        let mut line = Line::default();
        let mut parked: Option<Line> = None;
        let mut pointer = crate::pointer::Pointer::default();
        let mut input_marker = markers;
        'redraw: loop {
            let size = (terminal::cols(), terminal::rows());
            if size != synced {
                jobs::dimensions(&mut *shell.lock().await, size);
                synced = size;
            }
            if !frame.overlay_active() {
                frame.print_above(&self.messages)?;
            }
            let editing = parked.is_some();
            let ps = if editing {
                "\x1b[38;5;174medit › \x1b[0m"
            } else {
                &prompt
            };
            self.draw(&mut frame, ps, &mut line, &cwd, parked.as_ref())?;
            lease.track_cursor(
                line.cursor_shape(self.engine.preferences.mode) != bd_editor::CursorShape::Default,
            );
            if std::mem::take(&mut input_marker) {
                emit("\x1b]133;B\x07")?;
            }
            while !wake.input().await? {
                // Let Brush reap completed jobs, but park their messages until
                // the modal returns. Printing here would displace the prompt.
                let count = self.last_jobs;
                self.poll_jobs(shell).await;
                if count != self.last_jobs && self.options.prompt == options::PromptStyle::Native {
                    prompt = self.resolve_prompt(&cwd, "");
                    continue 'redraw;
                }
                if (!frame.overlay_active() && frame.print_above(&self.messages)?)
                    || (terminal::cols(), terminal::rows()) != size
                {
                    continue 'redraw;
                }
            }
            if (terminal::cols(), terminal::rows()) != size {
                continue;
            }
            let Some(key) = pointer
                .read(self.options.mouse, &frame, ps, &mut line)
                .await?
            else {
                continue;
            };
            if key == terminal::Key::F2 {
                self.palette(&cwd, &mut frame, ps, &mut line, parked.as_mut(), &mut wake)
                    .await;
                continue;
            }
            line.set_literal_quotes(
                self.engine.preferences.pairs
                    && matches!(&key,terminal::Key::Text(text) if text=="'")
                    && crate::research::in_filter(line.draft.text(), line.draft.cursor()),
            );
            let intent = self.engine.handle(&mut line, key, &cwd, editing);
            if !editing && self.warn_exit(shell, &intent, &mut line).await {
                continue;
            }
            let d = &mut line.draft;
            match intent {
                Intent::Submit if !editing && d.text().trim_end() == "/ask" => {
                    self.control.dismiss();
                    line = Line::default();
                    line.draft.insert("/ask ");
                    line.draft.hint = "Type a question · Enter ask · Ctrl+C cancel".into();
                }
                Intent::Submit if !editing && let Some(page) = workbench::route(d.text()) => {
                    self.control.dismiss();
                    line = Line::default();
                    if let Err(error) = self
                        .open_panel(
                            page,
                            &cwd,
                            Inline::new(&mut frame, ps, &line.draft),
                            &mut wake,
                        )
                        .await
                    {
                        line.draft.hint = error.to_string();
                    }
                }
                Intent::Submit if editing || Control::is_control(d.text()) => {
                    frame.finish(ps, d.text())?;
                    line = self.request(shell, d.text(), parked.take()).await?;
                }
                Intent::Assist | Intent::Interrupt | Intent::Eof
                    if let Some(original) = parked.take() =>
                {
                    frame.finish(ps, d.text())?;
                    line = original;
                }
                Intent::Assist if let Err(error) = self.control.assist(d.text()) => {
                    d.hint = error.to_string()
                }
                Intent::Assist if d.text() == "/ask " => line = Line::default(),
                Intent::Assist if d.text().is_empty() => d.insert("/ask "),
                Intent::Assist => parked = Some(std::mem::take(&mut line)),
                Intent::Stage => {
                    if let Err(e) = self.control.stage(d) {
                        d.hint = e.to_string();
                    }
                }
                Intent::Dismiss => self.control.dismiss(),
                Intent::Submit if let Some(hint) = typo::hint(d.text()) => {
                    d.hint = hint;
                }
                Intent::Submit => {
                    if let Some(result) = self.submit_line(shell, &mut frame, ps, d, &cwd).await? {
                        lease.track_cursor(false);
                        return Ok(result);
                    }
                }
                Intent::Interrupt | Intent::Eof => {
                    self.control.dismiss();
                    frame.finish(ps, d.text())?;
                    lease.track_cursor(false);
                    return Ok(if intent == Intent::Eof {
                        ReadResult::Eof
                    } else {
                        ReadResult::Interrupted
                    });
                }
                Intent::Complete(reverse) => {
                    if let Some(menu) = complete(shell, d, &self.control).await {
                        line.complete(menu, reverse);
                    } else {
                        d.hint = "No completions".into();
                    }
                }
                Intent::Help => {
                    if let Err(err) = self
                        .open_panel(
                            workbench::Page::Keys,
                            &cwd,
                            Inline::new(&mut frame, ps, d),
                            &mut wake,
                        )
                        .await
                    {
                        d.hint = err.to_string();
                    }
                }
                Intent::ClearScreen => {
                    frame.restore()?;
                    emit("\x1b[2J\x1b[H")?;
                    frame = Frame::default();
                    frame.attach(&mut lease)?;
                }
                Intent::InsertLastArg => {
                    line.insert_last_arg(&self.engine.history, crate::syntax::last_arg)
                }
                Intent::SelectToken | Intent::SelectPipeline => {
                    if !crate::syntax::select(d, intent == Intent::SelectPipeline) {
                        d.hint = "No complete syntax at the cursor".into();
                    }
                }
                Intent::ToggleQuote => {
                    if !crate::syntax::toggle_quote(d) {
                        d.hint = "No complete word at the cursor".into();
                    }
                }
                Intent::JumpDirectory | Intent::Snippets => {
                    self.run_picker(
                        intent == Intent::Snippets,
                        &cwd,
                        &mut frame,
                        ps,
                        d,
                        &mut wake,
                    )
                    .await;
                }
                Intent::ExternalEditor => {
                    lease = self
                        .launch_external(shell, &mut frame, ps, d, &cwd, lease)
                        .await?;
                    frame.attach(&mut lease)?;
                }
                Intent::ClipboardCopy | Intent::ClipboardPaste => {
                    if let Err(err) = clipboard::transfer(d, intent == Intent::ClipboardCopy).await
                    {
                        d.hint = err.to_string();
                    }
                }
                Intent::Redraw => {}
            }
        }
    }
}
