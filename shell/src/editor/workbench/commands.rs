//! Keyboard routing never returns shell text. Escape backs out one level,
//! then cancels the session. Only an explicit apply commits draft settings.
use super::{Action, Editor, Input, Key, Level, List, Page, Session, Setting};
#[cfg(feature = "ai")]
use anyhow::ensure;
use anyhow::{Context, Result};

impl Session<'_> {
    pub(super) fn list_key(&mut self, key: Key, editor: &Editor) -> Result<Option<bool>> {
        let list = &mut self.page.list;
        match key {
            Key::PageUp => list.move_by(-8),
            Key::PageDown => list.move_by(8),
            Key::Up | Key::BackTab | Key::Control(16) => list.move_by(-1),
            Key::Down | Key::Control(9 | 14) => list.move_by(1),
            Key::Control(1) => list.move_by(-512),
            Key::Control(5) => list.move_by(512),
            Key::Text(s) | Key::Paste(s) => list.type_text(&s),
            Key::Overflow => list.reject_filter(),
            Key::Control(21) => {
                list.clear();
            }
            Key::Control(8 | 127) => list.backspace(),
            Key::Control(19) => {
                if let Some(Action::Theme(theme)) = list.selected() {
                    self.options.theme = *theme;
                }
                return Ok(Some(true));
            }
            Key::Escape | Key::Left => {
                if key == Key::Escape && list.clear() {
                    return Ok(None);
                }
                if let Some(parent) = self.stack.pop() {
                    self.page = parent;
                    self.refresh(editor);
                } else {
                    return Ok(Some(false));
                }
            }
            Key::Control(13) | Key::Right => {
                let Some(action) = list.selected().cloned() else {
                    return Ok(None);
                };
                if key != Key::Right
                    || matches!(
                        action,
                        Action::Open(_) | Action::Detail(..) | Action::Receipt(_)
                    )
                {
                    return self.activate(action, editor);
                }
            }
            _ => (),
        }
        Ok(None)
    }

    fn detail(&mut self, title: &str, text: String) {
        let level = Level {
            kind: Page::Detail,
            list: List::new(title, super::directory::lines(&text)),
            detail: Some(text),
        };
        self.stack.push(std::mem::replace(&mut self.page, level));
    }

    fn activate(&mut self, action: Action, editor: &Editor) -> Result<Option<bool>> {
        match action {
            Action::Open(kind) => {
                let level = self.level(kind, editor);
                self.stack.push(std::mem::replace(&mut self.page, level));
            }
            Action::Detail(title, text) => self.detail(&title, text),
            Action::Receipt(index) => {
                let task = editor.control.current_task().context("No active plan")?;
                let r = task.receipts().get(index).context("Receipt unavailable")?;
                let status = if task.current(r) {
                    "current"
                } else {
                    "superseded"
                };
                self.detail(
                    &format!("Execution #{} · {status}", r.execution),
                    format!(
                        "{} · exit {}\nCheck  {}\n{}",
                        crate::task_ui::verdict(&r.verdict),
                        r.exit,
                        r.intended.verify,
                        r.submitted
                    ),
                );
            }
            Action::Edit(key, label, value) => {
                self.input = Some(Input {
                    key,
                    label,
                    value,
                    rejected: false,
                })
            }
            Action::Choose(name) => {
                #[cfg(feature = "ai")]
                {
                    let config = self.models.as_mut().context("inference disabled")?;
                    config.profile.update(&format!("use {name}"), self.cwd)?;
                    config.journal = false;
                    config.changed = true;
                    let endpoint = &config.profile.primary;
                    let scope = if endpoint.external() {
                        "CLOUD"
                    } else {
                        "local"
                    };
                    self.message = format!(
                        "Selected {name} · {scope} · {} · Ctrl+S apply",
                        endpoint.destination.url()
                    );
                    self.refresh(editor);
                }
                #[cfg(not(feature = "ai"))]
                {
                    let _ = name;
                    anyhow::bail!("inference disabled");
                }
            }
            Action::Toggle(name) => {
                self.toggle(name)?;
                self.refresh(editor)
            }
            Action::Theme(theme) => {
                self.options.theme = theme;
                self.message = format!("Selected {theme:?} · Ctrl+S apply");
                self.refresh(editor)
            }
            Action::Apply => return Ok(Some(true)),
            Action::Cancel => return Ok(Some(false)),
            Action::Info => (),
        }
        Ok(None)
    }

    fn toggle(&mut self, name: Setting) -> Result<()> {
        let p = &mut self.options.editing;
        use bd_editor::{MenuStyle, Mode};
        match name {
            Setting::Mode => {
                p.mode = match p.mode {
                    Mode::Emacs => Mode::Vi,
                    Mode::Vi => Mode::Helix,
                    Mode::Helix => Mode::Emacs,
                }
            }
            Setting::Menu => {
                p.menu = match p.menu {
                    MenuStyle::Columns => MenuStyle::List,
                    MenuStyle::List => MenuStyle::Ide,
                    MenuStyle::Ide => MenuStyle::Description,
                    MenuStyle::Description => MenuStyle::Columns,
                }
            }
            Setting::Suggestions => p.suggestions = !p.suggestions,
            Setting::Pairs => p.pairs = !p.pairs,
            Setting::Private => self.options.private = !self.options.private,
            Setting::Transient => self.options.transient = !self.options.transient,
            Setting::Inference | Setting::Journal | Setting::RemoveWorker => {
                #[cfg(feature = "ai")]
                match name {
                    Setting::Inference => {
                        let config = self.models.as_mut().context("inference disabled")?;
                        config.paused = !config.paused;
                        config.journal = false;
                        config.changed = true;
                    }
                    Setting::Journal => {
                        let config = self.models.as_mut().context("inference disabled")?;
                        ensure!(
                            !config.paused
                                && !config.profile.primary.external()
                                && config.profile.worker.is_some(),
                            "requires an active local provider and worker"
                        );
                        config.journal = !config.journal;
                        config.changed = true;
                    }
                    Setting::RemoveWorker => {
                        let config = self.models.as_mut().context("inference disabled")?;
                        config.profile.worker = None;
                        config.journal = false;
                        config.changed = true;
                    }
                    _ => {}
                }
                #[cfg(not(feature = "ai"))]
                anyhow::bail!("inference disabled");
            }
        }
        Ok(())
    }
}
