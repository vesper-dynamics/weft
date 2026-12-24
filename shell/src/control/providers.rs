//! Provider selection has session scope. Only the launch configuration may
//! authorize external inference. Neither switching nor saving sends a request.
use super::Control;
#[cfg(feature = "ai")]
use crate::panel::line;
#[cfg(feature = "ai")]
use anyhow::ensure;
use anyhow::{Result, bail};
use brush_core::ShellExtensions;
use brush_interactive::ShellRef;

/// A session pause can be reversed. A launch restriction cannot.
#[derive(Default)]
pub(super) enum Inference {
    #[default]
    Enabled,
    #[cfg(feature = "ai")]
    Paused,
    Disabled(&'static str),
}

impl Control {
    #[cfg(feature = "ai")]
    pub fn configure(&mut self, profile: crate::settings::Profile) {
        self.ai.profile = profile
    }
    pub fn disable(&mut self, reason: &'static str) {
        self.inference = Inference::Disabled(reason);
        #[cfg(feature = "ai")]
        {
            self.ai.stats = format!("inference disabled · {reason}");
        }
    }

    pub(super) fn require_inference(&self) -> Result<()> {
        #[cfg(feature = "ai")]
        ensure!(
            !matches!(self.inference, Inference::Paused),
            "inference paused · /configure on to resume"
        );
        if let Inference::Disabled(reason) = self.inference {
            bail!("inference disabled · {reason} · /inspect and /find are available");
        }
        Ok(())
    }

    pub(super) fn status(&self) -> String {
        #[cfg(feature = "ai")]
        {
            if matches!(self.inference, Inference::Paused) {
                format!(
                    "Inference paused · /configure on to resume\n{}",
                    self.ai.status()
                )
            } else {
                self.ai.status()
            }
        }
        #[cfg(not(feature = "ai"))]
        {
            "standalone build (no AI) · /inspect, /find and manual /plan available".into()
        }
    }

    pub fn providers(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        #[cfg(feature = "ai")]
        {
            Box::new(self.ai.profile.names())
        }
        #[cfg(not(feature = "ai"))]
        {
            Box::new(std::iter::empty())
        }
    }

    /// Check the destination before opening an instruction editor. Dispatch
    /// repeats this check before constructing any packet containing a draft.
    pub fn assist(&self, draft: &str) -> Result<()> {
        self.require_inference()?;
        #[cfg(feature = "ai")]
        ensure!(
            draft.is_empty() || draft == "/ask " || !self.ai.profile.primary.external(),
            "drafts stay local · use /edit with explicit text"
        );
        #[cfg(not(feature = "ai"))]
        let _ = draft;
        Ok(())
    }

    pub(super) async fn configure_session(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        args: &str,
    ) -> Result<()> {
        if let Inference::Disabled(reason) = self.inference {
            bail!("inference disabled · {reason} · see /help configure");
        }
        #[cfg(feature = "ai")]
        match args {
            "off" | "on" => {
                self.inference = if args == "off" {
                    Inference::Paused
                } else {
                    Inference::Enabled
                };
                self.ai.forget();
                self.ai.worker = Default::default();
                self.ai.stats.clear();
                self.ai.last_packet.clear();
                line(if matches!(self.inference, Inference::Paused) {
                    "Inference paused · /configure on to resume"
                } else {
                    "Inference enabled · no request sent"
                })
            }
            _ => {
                let cwd = shell.lock().await.working_dir().to_owned();
                let message = self.ai.profile.update(args, &cwd)?;
                if args.split_whitespace().next() == Some("use") {
                    self.ai.forget();
                    self.ai.worker = Default::default();
                    self.ai.stats.clear();
                    self.ai.last_packet.clear();
                }
                if matches!(self.inference, Inference::Paused) {
                    line("Inference paused")?;
                }
                line(&message)
            }
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = (shell, args);
            bail!("AI provider configuration is unavailable in this standalone build")
        }
    }

    pub(super) async fn model(&mut self, args: &str) -> Result<()> {
        #[cfg(feature = "ai")]
        {
            if args == "list" {
                self.require_inference()?;
                let models = crate::provider::list_models(&self.ai.profile.primary).await?;
                if models.is_empty() {
                    return line("No models reported by local provider.");
                }
                let active = &self.ai.profile.primary.model;
                crate::panel::heading(&format!(
                    "Available models · {} ({})",
                    self.ai.profile.primary.destination.url(),
                    models.len()
                ))?;
                for name in &models {
                    let mark = if name == active { "*" } else { " " };
                    line(&format!("{mark} {name}"))?;
                }
                return line("Use /model NAME to switch.");
            }
            if !args.is_empty() {
                self.require_inference()?;
                ensure!(crate::settings::valid_model(args), "invalid model name");
                self.ai.forget();
                self.ai.stats.clear();
                self.ai.last_packet.clear();
                self.ai.profile.primary.model = args.into()
            }
            line(&self.status())
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = args;
            bail!("AI support is disabled in this standalone build (rebuild with --features ai)")
        }
    }
}
