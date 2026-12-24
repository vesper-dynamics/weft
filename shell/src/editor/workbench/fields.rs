//! Form edits operate on owned copies. Reuse launch validation and publish
//! private files without replacing a previous configuration.
use super::{Field, Session};
use anyhow::{Context, Result, bail, ensure};
use std::{io::Write, path::Path};

impl Session<'_> {
    pub(super) fn accept(&mut self, key: Field, text: &str) -> Result<bool> {
        match key {
            Field::SaveEditor => {
                ensure!(!text.is_empty(), "enter a new path");
                self.save_editor(&self.cwd.join(text))?;
                return Ok(true);
            }
            Field::Binding | Field::Abbreviation => {
                let (name, value) = text
                    .split_once(' ')
                    .context("use NAME VALUE or NAME - to remove")?;
                let mut prefs = self.options.editing.clone();
                if matches!(key, Field::Binding) {
                    if value == "-" {
                        prefs.bindings.remove(name);
                    } else {
                        let action =
                            serde_json::from_value(serde_json::Value::String(value.to_owned()))
                                .context("unknown action · use snake_case")?;
                        prefs.bindings.insert(name.into(), action);
                    }
                } else if value == "-" {
                    prefs.abbreviations.remove(name);
                } else {
                    prefs.abbreviations.insert(name.into(), value.into());
                }
                prefs.validate().map_err(anyhow::Error::msg)?;
                self.options.editing = prefs;
            }
            _ => {
                #[cfg(not(feature = "ai"))]
                bail!("inference disabled");
                #[cfg(feature = "ai")]
                {
                    let models = self.models.as_mut().context("inference disabled")?;
                    match key {
                        Field::Model(worker, key) => {
                            models.profile.set_field(worker, key, text)?;
                            if key == "url" || worker {
                                models.journal = false;
                            }
                        }
                        Field::Add | Field::Remove => {
                            let verb = if matches!(key, Field::Add) {
                                "add"
                            } else {
                                "remove"
                            };
                            models.profile.update(&format!("{verb} {text}"), self.cwd)?;
                        }
                        Field::Worker => {
                            let (url, model) = text.split_once(' ').context("use URL MODEL")?;
                            models.profile.add_worker(url, model)?;
                            models.journal = false;
                        }
                        Field::SaveModels => {
                            ensure!(!text.is_empty(), "enter a new path");
                            models.profile.save(&self.cwd.join(text))?;
                            return Ok(true);
                        }
                        _ => bail!("unknown field"),
                    }
                    models.changed = true;
                }
            }
        }
        self.message = "Draft updated · Ctrl+S apply".into();
        Ok(false)
    }

    fn save_editor(&self, path: &Path) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(&self.options)?;
        ensure!(bytes.len() <= 65536, "editor settings exceed 64 KiB");
        let mut file =
            tempfile::NamedTempFile::new_in(path.parent().context("expected file path")?)?;
        file.write_all(&bytes)?;
        file.as_file().sync_all()?;
        file.persist_noclobber(path)
            .map_err(|e| e.error)
            .context("save requires a new writable path")?;
        Ok(())
    }
}
use super::{Editor, Key};
use unicode_segmentation::UnicodeSegmentation;
impl Session<'_> {
    pub(super) fn input_key(&mut self, key: Key, editor: &Editor) -> Result<Option<bool>> {
        let mut input = self.input.take().context("no active field")?;
        match key {
            Key::Escape => return Ok(None),
            Key::Control(13) if input.rejected => {
                self.message = "Ctrl+U clears the rejected field".into()
            }
            Key::Control(13) => match self.accept(input.key, input.value.trim()) {
                Ok(true) => return Ok(Some(true)),
                Ok(false) => {
                    self.refresh(editor);
                    return Ok(None);
                }
                Err(e) => self.message = e.to_string(),
            },
            Key::Control(21) => {
                input.value.clear();
                input.rejected = false;
            }
            Key::Overflow => {
                input.rejected = true;
                self.message = "Paste rejected · Ctrl+U clear".into();
            }
            _ if input.rejected => self.message = "Ctrl+U clears the rejected field".into(),
            Key::Control(8 | 127) => {
                if let Some((offset, _)) = input.value.grapheme_indices(true).next_back() {
                    input.value.truncate(offset)
                }
            }
            Key::Text(s) | Key::Paste(s) => {
                if input.value.len() + s.len() <= 1024
                    && !s.chars().any(|c| {
                        c.is_control()
                            || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                    })
                {
                    input.value.push_str(&s);
                } else {
                    input.rejected = true;
                    self.message = "One line, at most 1024 bytes · Ctrl+U clear".into()
                }
            }
            _ => (),
        }
        self.input = Some(input);
        Ok(None)
    }
}
