//! Pair one human submission with the next Brush exit status. History can
//! change between prompts, never while browsing search results or suggestions.
use super::storage::{Cursor, Storage};
use anyhow::Result;
use bd_editor::{Entry, History};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub(super) struct Recall {
    pending: Option<(Entry, Instant)>,
    pub storage: Option<Storage>,
    cursor: Option<Cursor>,
    failed: bool,
    seeded: bool,
    pub allow_auto: bool,
    pub imported: bool,
}

impl Recall {
    pub async fn initialize(
        &mut self,
        history: &mut History,
        options: &super::options::Options,
        shell: &brush_interactive::ShellRef<impl brush_core::ShellExtensions>,
    ) -> Result<()> {
        if std::mem::replace(&mut self.seeded, true) || options.private || self.storage.is_some() {
            return Ok(());
        }
        let session = shell
            .lock()
            .await
            .env_str("ATUIN_SESSION")
            .map(|v| v.into_owned());
        if let Some(session) = session.filter(|s| !s.is_empty()) {
            // Even if the import is disabled or fails, Atuin owns persistence.
            if options.atuin != Some(false) {
                *history = super::atuin::snapshot(&session).await?;
                self.imported = true;
            }
        } else if self.allow_auto {
            self.storage = Storage::auto_if_present();
        }
        Ok(())
    }

    pub fn submit(&mut self, command: &str, cwd: &str, private: bool) {
        if private {
            return;
        }
        let entry = Entry {
            command: command.to_owned(),
            directory: cwd.to_owned(),
            status: 0,
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            elapsed_ms: 0,
        };
        if entry.eligible() && self.storage.as_ref().is_none_or(|s| s.permits(&entry)) {
            self.pending = Some((entry, Instant::now()));
        }
    }

    pub fn enable_auto(&mut self) -> Result<()> {
        let storage = Storage::enable_auto()?;
        self.storage = Some(storage);
        self.imported = false;
        self.cursor = None;
        self.failed = false;
        Ok(())
    }

    pub fn disable_storage(&mut self) {
        self.storage = None;
        self.cursor = None;
        self.failed = false;
    }

    pub fn persisting(&self) -> bool {
        self.storage.is_some() && !self.failed
    }

    pub fn reset_cursor(&mut self) {
        self.cursor = None;
    }

    /// Preserve the last usable snapshot and the just-finished command on
    /// storage failure. Do not retry an uncertain write or print user data.
    pub async fn finish(
        &mut self,
        history: &mut History,
        status: u8,
        private: bool,
    ) -> Result<Option<(String, u64)>> {
        if private {
            self.pending = None;
            return Ok(None);
        }
        let entry = self.pending.take().map(|(mut entry, start)| {
            entry.status = status;
            entry.elapsed_ms = start.elapsed().as_millis() as u64;
            entry
        });
        let summary = entry.as_ref().map(|e| (e.command.clone(), e.elapsed_ms));
        if let Some(storage) = &self.storage
            && !self.failed
        {
            match storage
                .sync(history, &mut self.cursor, entry.as_ref())
                .await
            {
                Ok(()) => {}
                Err(error) => {
                    self.failed = true;
                    if let Some(entry) = entry {
                        history.remember(entry);
                    }
                    return Err(error);
                }
            }
        } else if let Some(entry) = entry {
            history.remember(entry);
        }
        Ok(summary)
    }
}
