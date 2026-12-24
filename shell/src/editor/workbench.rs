//! A prompt-only interaction. Keep the live draft parked in the
//! editor. Return focus to the prompt before reporting errors or redrawing.
mod commands;
mod configuration;
mod directory;
mod fields;
mod models;
use crate::display::inline::{self as screen, Inline};

use super::{Editor, options::Options};
#[cfg(feature = "ai")]
use crate::settings::Profile;
use crate::terminal;
use anyhow::Result;
use std::path::Path;

use bd_editor::Key;
use bd_ui::{Item, List, Theme};

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(feature = "ai"), allow(dead_code))]
pub(super) enum Page {
    Palette,
    Config,
    Models,
    Worker,
    Pick,
    Editing,
    Theme,
    Skills,
    Help,
    Keys,
    Diagnostics,
    Context,
    Plan,
    Detail,
}

#[derive(Clone, Copy)]
#[cfg_attr(not(feature = "ai"), allow(dead_code))]
enum Field {
    Model(bool, &'static str),
    Add,
    Remove,
    Worker,
    Binding,
    Abbreviation,
    SaveModels,
    SaveEditor,
}

#[derive(Clone, Copy)]
#[cfg_attr(not(feature = "ai"), allow(dead_code))]
enum Setting {
    Mode,
    Menu,
    Suggestions,
    Pairs,
    Private,
    Transient,
    Inference,
    Journal,
    RemoveWorker,
}

#[derive(Clone)]
#[cfg_attr(not(feature = "ai"), allow(dead_code))]
enum Action {
    Open(Page),
    Detail(String, String),
    Receipt(usize),
    Edit(Field, &'static str, String),
    Choose(String),
    Toggle(Setting),
    Theme(Theme),
    Apply,
    Cancel,
    Info,
}

type Row = Item<Action>;
struct Level {
    kind: Page,
    list: List<Action>,
    detail: Option<String>,
}
struct Input {
    key: Field,
    label: &'static str,
    value: String,
    rejected: bool,
}
#[cfg(feature = "ai")]
struct Models {
    profile: Profile,
    paused: bool,
    journal: bool,
    changed: bool,
}
struct Session<'a> {
    stack: Vec<Level>,
    page: Level,
    input: Option<Input>,
    message: String,
    options: Options,
    #[cfg(feature = "ai")]
    models: Option<Models>,
    cwd: &'a Path,
}

pub(super) fn route(text: &str) -> Option<Page> {
    Some(match text.trim_end() {
        "/configure" | "/configure ui" => Page::Config,
        "/ui" => Page::Palette,
        "/model pick" => Page::Pick,
        "/help browse" => Page::Help,
        "/skills browse" => Page::Skills,
        "/status ui" => Page::Diagnostics,
        "/plan inspect" => Page::Context,
        "/theme" | "/editor theme" => Page::Theme,
        _ => return None,
    })
}

impl Editor {
    pub(super) async fn open_panel(
        &mut self,
        start: Page,
        cwd: &str,
        mut surface: Inline<'_>,
        wake: &mut terminal::Wake,
    ) -> Result<()> {
        let mut options = self.options.clone();
        options.editing = self.engine.preferences.clone();
        options.history = self.recall.storage.clone();
        #[cfg(feature = "ai")]
        let models = self
            .control
            .model_settings()
            .map(|(profile, paused, journal)| Models {
                profile,
                paused,
                journal,
                changed: false,
            });
        let mut state = Session {
            page: Level {
                kind: start,
                list: List::new("", vec![]),
                detail: None,
            },
            stack: Vec::new(),
            options,
            #[cfg(feature = "ai")]
            models,
            input: None,
            message: String::new(),
            cwd: Path::new(cwd),
        };
        state.page = state.level(start, self);
        if state.run(self, &mut surface, wake).await? {
            #[cfg(feature = "ai")]
            if let Some(models) = state.models.filter(|m| m.changed) {
                self.control
                    .install_models(models.profile, models.paused, models.journal);
            }
            if state.options.private && !self.options.private {
                self.engine.history = Default::default();
                self.recall.imported = false;
                self.recall.reset_cursor();
            }
            self.engine.preferences = std::mem::take(&mut state.options.editing);
            state.options.history = None;
            self.options = state.options;
        }
        Ok(())
    }
}

impl Session<'_> {
    async fn run(
        &mut self,
        editor: &Editor,
        surface: &mut Inline<'_>,
        wake: &mut terminal::Wake,
    ) -> Result<bool> {
        let mut width = screen::size().0;
        loop {
            let size = screen::size();
            if size.0 != width {
                width = size.0;
                self.refresh(editor);
            }
            let theme = match self.page.list.selected() {
                Some(Action::Theme(theme)) => *theme,
                _ => self.options.theme,
            };
            let field = self.input.as_ref().map(|i| (i.label, i.value.as_str()));
            // Leave room for the parked prompt and previous shell output.
            let height = size
                .1
                .saturating_sub(1)
                .min((size.1 / 2).saturating_sub(1).max(10));
            let frame = bd_ui::render_named(
                "Weft",
                &self.page.list,
                (size.0, height),
                screen::colors(theme),
                field,
                &self.message,
            );
            surface.draw(frame, size)?;
            while screen::size() == size && !wake.input().await? {}
            if screen::size() != size {
                continue;
            }
            let key = terminal::key().await?;
            if matches!(key, Key::Control(3 | 4)) {
                return Ok(false);
            }
            if size.0 < 33 || height < 10 {
                if key == Key::Escape {
                    return Ok(false);
                }
                continue;
            }
            self.message.clear();
            let event = if self.input.is_some() {
                self.input_key(key, editor)
            } else {
                self.list_key(key, editor)
            };
            match event {
                Ok(Some(commit)) => return Ok(commit),
                Ok(None) => (),
                Err(error) => self.message = error.to_string(),
            }
        }
    }

    fn refresh(&mut self, editor: &Editor) {
        let items = if let Some(detail) = &self.page.detail {
            directory::lines(detail)
        } else {
            self.rows(self.page.kind, editor).1
        };
        self.page.list.replace(items);
    }

    fn level(&self, kind: Page, editor: &Editor) -> Level {
        let (name, rows) = self.rows(kind, editor);
        let mut list = List::new(name, rows);
        list.focus(|action| match action {
            Action::Theme(theme) => *theme == self.options.theme,
            #[cfg(feature = "ai")]
            Action::Choose(name) => self
                .models
                .as_ref()
                .is_some_and(|m| m.profile.active() == name),
            _ => false,
        });
        Level {
            kind,
            list,
            detail: None,
        }
    }
}
