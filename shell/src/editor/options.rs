//! The editor profile is independent of inference. Bad editor settings must
//! leave the default keys available, including in an explicitly offline shell.
use crate::{local, panel};
use anyhow::{Result, bail, ensure};
use bd_editor::{Editor, MenuStyle, Mode, Preferences};
use serde::{Deserialize, Serialize};
use std::{io::Read, path::Path};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum PromptStyle {
    #[default]
    Shell,
    Native,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Options {
    pub editing: Preferences,
    pub theme: bd_ui::Theme,
    pub prompt: PromptStyle,
    pub notify_secs: u64,
    pub transient: bool,
    pub markers: Option<bool>,
    pub kitty: Option<bool>,
    pub mouse: bool,
    pub private: bool,
    pub atuin: Option<bool>,
    pub history: Option<super::storage::Storage>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            editing: Preferences::default(),
            theme: bd_ui::resolve_user_theme(None, false),
            prompt: PromptStyle::default(),
            notify_secs: 0,
            transient: false,
            markers: None,
            kitty: None,
            mouse: false,
            private: false,
            atuin: None,
            history: None,
        }
    }
}

impl Options {
    pub fn use_kitty(&self) -> bool {
        self.kitty
            .unwrap_or_else(bd_terminal::Capabilities::has_prompt_protocols)
    }
    pub fn use_markers(&self) -> bool {
        self.markers
            .unwrap_or_else(bd_terminal::Capabilities::has_prompt_protocols)
    }
    pub fn load(path: &Path) -> Result<Self> {
        let mut bytes = Vec::new();
        local::regular(path)?.take(65537).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= 65536, "editor profile exceeds 64 KiB");
        let options: Self = serde_json::from_slice(&bytes)?;
        ensure!(
            options.notify_secs <= 86_400,
            "notify threshold must be at most 86400s"
        );
        options.editing.validate().map_err(anyhow::Error::msg)?;
        Ok(options)
    }
    pub fn manage(
        &mut self,
        engine: &mut Editor,
        args: &str,
        recall: &mut super::recall::Recall,
    ) -> Result<()> {
        let p = &mut engine.preferences;
        match args.split_whitespace().collect::<Vec<_>>().as_slice() {
            [] => {}
            ["mode", "emacs"] => p.mode = Mode::Emacs,
            ["mode", "vi"] => p.mode = Mode::Vi,
            ["mode", "helix"] => p.mode = Mode::Helix,
            ["menu", "columns"] => p.menu = MenuStyle::Columns,
            ["menu", "ide"] => p.menu = MenuStyle::Ide,
            ["menu", "list"] => p.menu = MenuStyle::List,
            ["menu", "description"] => p.menu = MenuStyle::Description,
            ["prompt", "shell"] => self.prompt = PromptStyle::Shell,
            ["prompt", "native"] => self.prompt = PromptStyle::Native,
            ["notify", "off"] => self.notify_secs = 0,
            ["notify", secs] => {
                let value: u64 = secs
                    .parse()
                    .map_err(|_| anyhow::anyhow!("use /editor notify <seconds|off>"))?;
                ensure!(value <= 86_400, "notify threshold must be at most 86400s");
                self.notify_secs = value;
            }
            [name, value @ ("on" | "off")] => {
                let on = *value == "on";
                match *name {
                    "pairs" => p.pairs = on,
                    "suggest" => p.suggestions = on,
                    "private" => {
                        self.private = on;
                        if on {
                            engine.history = Default::default();
                            recall.imported = false;
                            recall.reset_cursor();
                        }
                    }
                    "transient" => self.transient = on,
                    "persist" => {
                        if on {
                            recall.enable_auto()?;
                        } else {
                            recall.disable_storage();
                        }
                    }
                    _ => bail!("use /editor pairs|suggest|private|transient|persist on|off"),
                }
            }
            _ => bail!(
                "use /editor mode emacs|vi|helix, menu columns|list|ide|description, prompt shell|native, notify <secs|off> or pairs|suggest|private|transient|persist on|off"
            ),
        }
        if recall.imported && !self.private && args.is_empty() {
            panel::line("Atuin snapshot · host history plus session recall")?;
        }
        let notify = if self.notify_secs == 0 {
            "off".to_owned()
        } else {
            format!("{}s", self.notify_secs)
        };
        panel::line(&format!(
            "Editor {:?} · menu {:?} · prompt {:?} · notify {notify} · suggestions {} · pairs {} · private {} · transient {} · persist {}\n  {} bindings · {} abbreviations · {} recalled commands",
            p.mode,
            p.menu,
            self.prompt,
            p.suggestions,
            p.pairs,
            self.private,
            self.transient,
            recall.persisting() && !self.private,
            p.bindings.len(),
            p.abbreviations.len(),
            engine.history.entries().len()
        ))
    }
}
