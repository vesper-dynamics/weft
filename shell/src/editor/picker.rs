//! Inline frecency directory jumper (Alt+J) and reusable command snippets (Alt+K).
//! Panels return a typed choice staged into the draft; Enter still owns execution.
use super::{
    Editor,
    snippets::{
        MAX_SNIPPETS, Snippet, load_snippets, save_snippets, select_placeholder, shorten_home,
    },
};
use crate::{
    display::inline::{self as screen, Inline},
    terminal,
};
use anyhow::Result;
use bd_editor::{Draft, Key};
use bd_ui::{Item, List};
use brush_core::escape::{QuoteMode, quote_if_needed};
use std::collections::BTreeMap;

impl Editor {
    pub(super) async fn run_picker(
        &self,
        snippets: bool,
        cwd: &str,
        frame: &mut crate::display::Frame,
        ps: &str,
        draft: &mut Draft,
        wake: &mut terminal::Wake,
    ) {
        if snippets {
            let current = draft.text().to_owned();
            match self
                .open_snippets(&current, Inline::new(frame, ps, draft), wake)
                .await
            {
                Ok(Some(cmd)) => Self::apply_snippet(draft, &cmd),
                Ok(None) => {}
                Err(err) => draft.hint = err.to_string(),
            }
        } else {
            match self
                .jump_directory(cwd, Inline::new(frame, ps, draft), wake)
                .await
            {
                Ok(Some(cmd)) => {
                    draft.edit(0..draft.text().len(), &cmd);
                    draft.hint = "Directory staged · Enter to cd".into();
                }
                Ok(None) => {}
                Err(err) => draft.hint = err.to_string(),
            }
        }
    }

    /// Open an inline frecency picker over visited directories and return
    /// a staged `cd -- <path>` command without running it.
    pub(super) async fn jump_directory(
        &self,
        cwd: &str,
        mut surface: Inline<'_>,
        wake: &mut terminal::Wake,
    ) -> Result<Option<String>> {
        let home = std::env::var("HOME").ok();
        let hits = self.engine.history.directories("", cwd, 128);
        if hits.is_empty() {
            anyhow::bail!("No visited directories yet · run commands to build frecency");
        }
        let rows: Vec<_> = hits
            .into_iter()
            .map(|hit| {
                let label = shorten_home(&hit.path, home.as_deref());
                let badge = format!("{}×", hit.visits);
                let detail = format!(
                    "cd -- {}",
                    quote_if_needed(&hit.path, QuoteMode::SingleQuote)
                );
                Item::new(&label, &badge, &detail, hit.path)
            })
            .collect();
        let mut list = List::new("Jump to directory (Enter stages cd)", rows);
        let theme = screen::colors(self.options.theme);
        Ok(pick_from_list(&mut list, theme, &mut surface, wake)
            .await?
            .map(|target| {
                let quoted = quote_if_needed(&target, QuoteMode::SingleQuote);
                format!("cd -- {quoted}")
            }))
    }

    /// Open the inline command snippet library. Enter returns the snippet to
    /// insert into the draft. Ctrl+S saves the current draft; Ctrl+D removes.
    pub(super) async fn open_snippets(
        &self,
        draft_text: &str,
        mut surface: Inline<'_>,
        wake: &mut terminal::Wake,
    ) -> Result<Option<String>> {
        let mut store = if self.options.private {
            Vec::new()
        } else {
            load_snippets().unwrap_or_default()
        };
        let rows = snippet_rows(&store, &self.engine.preferences.abbreviations);
        if rows.is_empty() && draft_text.trim().is_empty() {
            anyhow::bail!("No snippets yet · type a command then press Alt+K and Ctrl+S");
        }
        let title = if draft_text.trim().is_empty() {
            "Snippets (Enter insert · Ctrl+D delete)"
        } else {
            "Snippets (Enter insert · Ctrl+S save draft · Ctrl+D delete)"
        };
        let mut list = List::new(title, rows);
        let theme = screen::colors(self.options.theme);
        let save_text =
            (!self.options.private && !draft_text.trim().is_empty()).then(|| draft_text.to_owned());
        run_snippet_loop(
            &mut list,
            &mut store,
            &self.engine.preferences.abbreviations,
            save_text.as_deref(),
            theme,
            &mut surface,
            wake,
        )
        .await
    }

    pub(super) fn apply_snippet(draft: &mut Draft, command: &str) {
        let start = draft.selection().map_or(draft.cursor(), |r| r.start);
        draft.insert(command);
        if select_placeholder(draft, start) {
            draft.hint = "Snippet inserted · type to replace placeholder".into();
        } else {
            draft.hint = "Snippet inserted · Enter to run".into();
        }
    }
}

fn snippet_rows(
    store: &[Snippet],
    abbrevs: &BTreeMap<String, String>,
) -> Vec<Item<(bool, String, String)>> {
    let mut rows: Vec<_> = store
        .iter()
        .map(|s| {
            let preview = s.command.replace('\n', " ↵ ");
            let detail = if s.description.is_empty() {
                preview
            } else {
                format!("{} — {preview}", s.description)
            };
            Item::new(
                &s.name,
                "snippet",
                &detail,
                (true, s.name.clone(), s.command.clone()),
            )
        })
        .collect();
    for (k, v) in abbrevs {
        rows.push(Item::new(k, "abbrev", v, (false, k.clone(), v.clone())));
    }
    rows
}

async fn pick_from_list<T: Clone>(
    list: &mut List<T>,
    theme: bd_ui::Theme,
    surface: &mut Inline<'_>,
    wake: &mut terminal::Wake,
) -> Result<Option<T>> {
    loop {
        let size = screen::size();
        let height = size
            .1
            .saturating_sub(1)
            .min((size.1 / 2).saturating_sub(1).max(10));
        let frame = bd_ui::render_named("Weft", list, (size.0, height), theme, None, "");
        surface.draw(frame, size)?;
        while screen::size() == size && !wake.input().await? {}
        if screen::size() != size {
            continue;
        }
        match terminal::key().await? {
            Key::Control(3 | 4) | Key::Escape => return Ok(None),
            _ if size.0 < 33 || height < 10 => continue,
            Key::Control(13) => return Ok(list.selected().cloned()),
            other => apply_list_key(list, other),
        }
    }
}

async fn run_snippet_loop(
    list: &mut List<(bool, String, String)>,
    store: &mut Vec<Snippet>,
    abbrevs: &BTreeMap<String, String>,
    draft_text: Option<&str>,
    theme: bd_ui::Theme,
    surface: &mut Inline<'_>,
    wake: &mut terminal::Wake,
) -> Result<Option<String>> {
    let mut message = String::new();
    let mut naming: Option<String> = None;
    loop {
        let size = screen::size();
        let height = size
            .1
            .saturating_sub(1)
            .min((size.1 / 2).saturating_sub(1).max(10));
        let field = naming.as_deref().map(|v| ("Snippet name", v));
        let frame = bd_ui::render_named("Weft", list, (size.0, height), theme, field, &message);
        surface.draw(frame, size)?;
        while screen::size() == size && !wake.input().await? {}
        if screen::size() != size {
            continue;
        }
        let key = terminal::key().await?;
        if size.0 < 33 || height < 10 {
            if matches!(key, Key::Control(3 | 4) | Key::Escape) {
                return Ok(None);
            }
            continue;
        }
        message.clear();
        if let Some(name) = &mut naming {
            match key {
                Key::Control(3 | 4) | Key::Escape => naming = None,
                Key::Control(8 | 127) => {
                    name.pop();
                }
                Key::Control(21) => name.clear(),
                Key::Text(s) if name.len() + s.len() <= 48 && !s.chars().any(char::is_control) => {
                    name.push_str(&s);
                }
                Key::Control(13) => {
                    let trimmed = name.trim().to_owned();
                    naming = None;
                    if let Some(cmd) = draft_text
                        && !trimmed.is_empty()
                    {
                        store.retain(|s| s.name != trimmed);
                        store.insert(
                            0,
                            Snippet {
                                name: trimmed.clone(),
                                command: cmd.to_owned(),
                                description: String::new(),
                            },
                        );
                        store.truncate(MAX_SNIPPETS);
                        match save_snippets(store) {
                            Ok(()) => {
                                list.replace(snippet_rows(store, abbrevs));
                                message = format!("Saved snippet '{trimmed}'");
                            }
                            Err(err) => message = format!("Save failed: {err}"),
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        match key {
            Key::Control(3) | Key::Escape => return Ok(None),
            Key::Control(13) => return Ok(list.selected().map(|(_, _, cmd)| cmd.clone())),
            Key::Control(19) => {
                if draft_text.is_some() {
                    naming = Some(String::new());
                } else {
                    message = "Type a command first to save as a snippet".into();
                }
            }
            Key::Control(4) => {
                if let Some((true, name, _)) = list.selected().cloned() {
                    store.retain(|s| s.name != name);
                    let _ = save_snippets(store);
                    list.replace(snippet_rows(store, abbrevs));
                    message = format!("Removed snippet '{name}'");
                }
            }
            other => apply_list_key(list, other),
        }
    }
}

fn apply_list_key<T>(list: &mut List<T>, key: Key) {
    match key {
        Key::Up | Key::Control(16) => list.move_by(-1),
        Key::Down | Key::Control(14) => list.move_by(1),
        Key::PageUp => list.move_by(-8),
        Key::PageDown => list.move_by(8),
        Key::Control(8 | 127) => list.backspace(),
        Key::Control(21) => {
            list.clear();
        }
        Key::Text(text) | Key::Paste(text) => list.type_text(&text),
        Key::Overflow => list.reject_filter(),
        _ => {}
    }
}
