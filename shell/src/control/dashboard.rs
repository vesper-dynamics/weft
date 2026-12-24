//! Supply a local snapshot without lending a modal any execution or transport
//! capability. Launch restrictions cannot be changed through the snapshot.
use super::Control;
#[cfg(feature = "ai")]
use super::Inference;
#[cfg(feature = "ai")]
use crate::settings::Profile;

impl Control {
    #[cfg(feature = "ai")]
    pub fn model_settings(&self) -> Option<(Profile, bool, bool)> {
        if matches!(self.inference, Inference::Disabled(_)) {
            return None;
        }
        Some((
            self.ai.profile.clone(),
            matches!(self.inference, Inference::Paused),
            self.ai.worker.journal_enabled,
        ))
    }

    #[cfg(feature = "ai")]
    pub fn install_models(&mut self, profile: Profile, paused: bool, journal: bool) {
        if matches!(self.inference, Inference::Disabled(_)) {
            return;
        }
        self.ai.profile = profile;
        self.ai.forget();
        self.ai.stats.clear();
        self.ai.last_packet.clear();
        self.ai.worker = Default::default();
        self.ai.worker.journal_enabled = journal
            && !paused
            && !self.ai.profile.primary.external()
            && self.ai.profile.worker.is_some();
        self.inference = if paused {
            Inference::Paused
        } else {
            Inference::Enabled
        };
    }

    pub fn dashboard(&self) -> String {
        #[cfg(feature = "ai")]
        {
            let endpoint = &self.ai.profile.primary;
            format!(
                "Weft {} · Brush\n{}\nTimeout  {} seconds\n{}",
                env!("CARGO_PKG_VERSION"),
                self.status(),
                endpoint.deadline.as_secs(),
                self.hint()
            )
        }
        #[cfg(not(feature = "ai"))]
        {
            format!(
                "Weft {} · Brush\n{}\n{}",
                env!("CARGO_PKG_VERSION"),
                self.status(),
                self.hint()
            )
        }
    }

    pub fn preview_context(&self) -> anyhow::Result<(String, String)> {
        #[cfg(feature = "ai")]
        {
            let task = self
                .current_task()
                .ok_or_else(|| anyhow::anyhow!("No active plan"))?;
            crate::assistant::preview_data(&self.ai.profile.primary, task, "")
        }
        #[cfg(not(feature = "ai"))]
        {
            anyhow::bail!("AI context preview is unavailable in this standalone build")
        }
    }
}
