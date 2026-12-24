//! Optional shared history. A profile names one dedicated private file.
//! Validate ownership before opening a backend and reject broken snapshots.
mod jsonl;
mod sqlite;
use crate::control::Control;
use anyhow::{Context, Result, ensure};
use bd_editor::{Entry, History};
use rustix::fs::{Mode, OFlags, open};
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, symlink_metadata},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::PathBuf,
};

const MAX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Copy, Default)]
pub(super) struct Cursor {
    dev: u64,
    ino: u64,
    offset: u64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Backend {
    Jsonl,
    Sqlite,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Storage {
    backend: Backend,
    path: PathBuf,
    #[serde(default)]
    exclude_prefixes: Vec<String>,
}

impl Storage {
    /// Attach to `$XDG_STATE_HOME/weft/history.jsonl` if the user has already
    /// enabled persistent history in a private directory.
    pub fn auto_if_present() -> Option<Self> {
        let path = crate::local::xdg_state_dir()?.join("history.jsonl");
        let meta = symlink_metadata(&path).ok()?;
        if !meta.file_type().is_file() {
            return None;
        }
        let storage = Self {
            backend: Backend::Jsonl,
            path,
            exclude_prefixes: Vec::new(),
        };
        storage.open().ok().map(|_| storage)
    }

    /// Create the private `$XDG_STATE_HOME/weft` directory (0700) and
    /// `history.jsonl` (0600) so future sessions persist automatically.
    pub fn enable_auto() -> Result<Self> {
        let dir = crate::local::xdg_state_dir().context("HOME or XDG_STATE_HOME unavailable")?;
        if let Some(parent) = dir.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)?;
        let storage = Self {
            backend: Backend::Jsonl,
            path: dir.join("history.jsonl"),
            exclude_prefixes: Vec::new(),
        };
        let _ = storage.open()?;
        Ok(storage)
    }

    pub fn permits(&self, entry: &Entry) -> bool {
        !Control::is_control(&entry.command)
            && !self
                .exclude_prefixes
                .iter()
                .any(|p| entry.command.starts_with(p))
    }

    fn open(&self) -> Result<File> {
        ensure!(self.path.is_absolute(), "history path must be absolute");
        let folder = symlink_metadata(self.path.parent().context("missing parent")?)?;
        let uid = rustix::process::geteuid().as_raw();
        ensure!(
            folder.is_dir() && folder.uid() == uid && folder.mode() & 0o077 == 0,
            "history needs a private directory"
        );
        let open_file = || {
            open(
                &self.path,
                OFlags::RDWR
                    | OFlags::CREATE
                    | OFlags::APPEND
                    | OFlags::CLOEXEC
                    | OFlags::NONBLOCK
                    | OFlags::NOFOLLOW,
                Mode::RUSR | Mode::WUSR,
            )
            .map(File::from)
        };
        let mut file = open_file()?;
        let mut meta = file.metadata()?;
        // A peer may rename its compacted JSONL into place between open
        // and fstat. Reopen once, then apply all the same privacy checks.
        if matches!(self.backend, Backend::Jsonl) && meta.nlink() == 0 {
            file = open_file()?;
            meta = file.metadata()?;
        }
        ensure!(
            meta.is_file() && meta.uid() == uid && meta.nlink() == 1 && meta.mode() & 0o077 == 0,
            "history needs a private regular file"
        );
        // SQLite pages include indexes and unused space. Its exchange caps the
        // serialized snapshot separately from the physical file.
        let limit = match self.backend {
            Backend::Jsonl => MAX_BYTES,
            Backend::Sqlite => 2 * MAX_BYTES,
        };
        ensure!(meta.len() <= limit, "history file exceeds backend limit");
        Ok(file)
    }

    pub async fn sync(
        &self,
        history: &mut History,
        cursor: &mut Option<Cursor>,
        entry: Option<&Entry>,
    ) -> Result<()> {
        let entry = entry.filter(|e| e.eligible() && self.permits(e));
        match self.backend {
            Backend::Jsonl => {
                let store = self.clone();
                let prior = *cursor;
                let pending = entry.cloned();
                // File locks, parsing and fsync must not stall the terminal's
                // executor. Only publish a fully validated delta on success.
                let (replace, rows, next) =
                    tokio::task::spawn_blocking(move || store.exchange_jsonl(prior, pending))
                        .await??;
                if replace {
                    *history = rows;
                } else {
                    history.append(rows);
                }
                *cursor = Some(next);
            }
            Backend::Sqlite => {
                let file = self.open()?;
                let record = entry.map(serde_json::to_vec).transpose()?;
                let bytes =
                    sqlite::exchange(&self.path, file.metadata()?.len() == 0, record.as_deref())
                        .await?;
                *history = self.decode(&bytes)?;
            }
        }
        Ok(())
    }

    fn decode(&self, bytes: &[u8]) -> Result<History> {
        let mut rows = History::default();
        ensure!(
            bytes.len() as u64 <= MAX_BYTES && (bytes.is_empty() || bytes.ends_with(b"\n")),
            "incomplete history"
        );
        for row in std::str::from_utf8(bytes)?.lines() {
            let entry = serde_json::from_str(row)?;
            if self.permits(&entry) {
                rows.remember(entry);
            }
        }
        Ok(rows)
    }
}
