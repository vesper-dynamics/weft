//! Serialize cooperating JSONL writers across inode replacement. Only lock
//! acquisition can be retried. Never replay a write after an uncertain error.
use super::{Cursor, MAX_BYTES, Storage};
use anyhow::{Context, Result, bail, ensure};
use bd_editor::{Entry, History};
use std::{
    fs::{File, TryLockError, symlink_metadata},
    io::{Read, Seek, SeekFrom, Write},
    os::unix::fs::MetadataExt,
    time::{Duration, Instant},
};

impl Storage {
    fn locked(&self) -> Result<File> {
        let deadline = Instant::now() + Duration::from_millis(250);
        let mut delay = Duration::from_millis(1);
        loop {
            let file = self.open()?;
            match file.try_lock() {
                Ok(()) => {
                    // A peer can compact between open and lock. Never append
                    // to the old file descriptor after its name moved.
                    let current = symlink_metadata(&self.path)?;
                    let meta = file.metadata()?;
                    if (current.dev(), current.ino()) == (meta.dev(), meta.ino()) {
                        return Ok(file);
                    }
                }
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(e)) => return Err(e.into()),
            }
            drop(file);
            if Instant::now() >= deadline {
                bail!("history busy");
            }
            std::thread::sleep(delay);
            delay = (delay * 2).min(Duration::from_millis(10));
        }
    }

    pub(super) fn exchange_jsonl(
        &self,
        prior: Option<Cursor>,
        entry: Option<Entry>,
    ) -> Result<(bool, History, Cursor)> {
        let mut file = self.locked()?;
        let meta = file.metadata()?;
        let mut next = Cursor {
            dev: meta.dev(),
            ino: meta.ino(),
            offset: meta.len(),
        };
        ensure!(next.offset <= MAX_BYTES, "history exceeds 16 MiB");
        let prior =
            prior.filter(|c| c.dev == next.dev && c.ino == next.ino && c.offset <= next.offset);
        let start = prior.map_or(0, |c| c.offset);
        let mut rows = History::default();
        if start < next.offset {
            file.seek(SeekFrom::Start(start))?;
            let mut bytes = vec![0; (next.offset - start) as usize];
            file.read_exact(&mut bytes)?;
            rows = self.decode(&bytes)?;
        }
        if let Some(entry) = entry {
            let mut row = serde_json::to_vec(&entry)?;
            row.push(b'\n');
            if next.offset + row.len() as u64 > MAX_BYTES {
                next = self.compact(&mut file, &row, MAX_BYTES / 2)?;
            } else {
                file.write_all(&row)?;
                next.offset += row.len() as u64;
            }
            rows.remember(entry);
        }
        Ok((prior.is_none(), rows, next))
    }

    /// Reserve the new record first. Copy the longest complete suffix of the
    /// validated log, including rows hidden by this reader's prefix filters.
    fn compact(&self, file: &mut File, row: &[u8], budget: u64) -> Result<Cursor> {
        let room = budget
            .checked_sub(row.len() as u64)
            .context("history entry too large")?;
        let len = file.metadata()?.len();
        // Include one preceding byte so an exact boundary keeps the full row.
        let start = len.saturating_sub(room + 1);
        file.seek(SeekFrom::Start(start))?;
        let mut tail = vec![0; (len - start) as usize];
        file.read_exact(&mut tail)?;
        let skip = if len > room {
            tail.iter()
                .position(|b| *b == b'\n')
                .context("incomplete history")?
                + 1
        } else {
            0
        };
        let parent = self.path.parent().context("missing parent")?;
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        tmp.write_all(&tail[skip..])?;
        tmp.write_all(row)?;
        tmp.as_file().sync_all()?;
        let meta = tmp.as_file().metadata()?;
        tmp.persist(&self.path)?;
        File::open(parent)?.sync_all()?;
        Ok(Cursor {
            dev: meta.dev(),
            ino: meta.ino(),
            offset: meta.len(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::storage::Backend;

    fn temp() -> Result<(tempfile::TempDir, Storage)> {
        let dir = tempfile::Builder::new()
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir()?;
        let path = dir.path().join("history");
        Ok((
            dir,
            Storage {
                backend: Backend::Jsonl,
                path,
                exclude_prefixes: vec![],
            },
        ))
    }

    #[test]
    fn rotation_keeps_exact_suffix_and_newest() {
        for budget in [10, 11, 12] {
            let (_dir, store) = temp().unwrap();
            let mut file = store.locked().unwrap();
            file.write_all(b"old\nlonger\nx\n").unwrap();
            let c = store.compact(&mut file, b"y\n", budget).unwrap();
            let expected = if budget == 10 {
                "x\ny\n"
            } else {
                "longer\nx\ny\n"
            };
            assert_eq!(std::fs::read_to_string(&store.path).unwrap(), expected);
            assert_eq!(c.offset, expected.len() as u64);
            assert_ne!(c.ino, file.metadata().unwrap().ino());
            assert_eq!(symlink_metadata(&store.path).unwrap().mode() & 0o777, 0o600);
        }
    }

    fn entry(n: usize) -> Entry {
        Entry {
            command: format!("echo {n}"),
            directory: "/".into(),
            status: 0,
            timestamp: 1,
            elapsed_ms: 0,
        }
    }

    #[test]
    fn multiple_links_cannot_redirect_or_expose_appends() {
        let (dir, store) = temp().unwrap();
        store.open().unwrap();
        let other = dir.path().join("other");
        std::fs::hard_link(&store.path, &other).unwrap();
        assert!(store.exchange_jsonl(None, Some(entry(1))).is_err());
        assert_eq!(std::fs::metadata(&other).unwrap().len(), 0);
        std::fs::remove_file(&store.path).unwrap();
        std::os::unix::fs::symlink(&other, &store.path).unwrap();
        assert!(store.exchange_jsonl(None, Some(entry(2))).is_err());
        assert_eq!(std::fs::metadata(&other).unwrap().len(), 0);
    }

    #[test]
    fn concurrent_writers_survive_contention() {
        let (_dir, store) = temp().unwrap();
        let locked = store.locked().unwrap();
        std::thread::scope(|scope| {
            for n in 0..8 {
                let s = &store;
                scope.spawn(move || s.exchange_jsonl(None, Some(entry(n))).unwrap());
            }
            std::thread::sleep(Duration::from_millis(15));
            drop(locked);
        });
        let (_, rows, c) = store.exchange_jsonl(None, None).unwrap();
        let unique: std::collections::BTreeSet<_> =
            rows.entries().iter().map(|e| &e.command).collect();
        assert_eq!((rows.entries().len(), unique.len()), (8, 8));
        assert!(
            store
                .exchange_jsonl(Some(c), None)
                .unwrap()
                .1
                .entries()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn replacement_and_incremental_append_use_the_current_inode() {
        let (dir, store) = temp().unwrap();
        let mut history = History::default();
        let mut cursor = None;
        store
            .sync(&mut history, &mut cursor, Some(&entry(1)))
            .await
            .unwrap();
        let mut replacement = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        serde_json::to_writer(&mut replacement, &entry(2)).unwrap();
        writeln!(replacement).unwrap();
        replacement.persist(&store.path).unwrap();
        store
            .sync(&mut history, &mut cursor, Some(&entry(3)))
            .await
            .unwrap();
        store
            .sync(&mut history, &mut cursor, Some(&entry(4)))
            .await
            .unwrap();
        let commands: Vec<_> = history
            .entries()
            .iter()
            .map(|e| e.command.as_str())
            .collect();
        assert_eq!(commands, ["echo 2", "echo 3", "echo 4"]);
    }

    #[tokio::test]
    async fn invalid_replacement_keeps_last_good_snapshot() {
        let (_dir, store) = temp().unwrap();
        let mut history = History::default();
        let mut cursor = None;
        store
            .sync(&mut history, &mut cursor, Some(&entry(1)))
            .await
            .unwrap();
        let replacement = tempfile::NamedTempFile::new_in(_dir.path()).unwrap();
        replacement.as_file().write_all(b"invalid\n").unwrap();
        replacement.persist(&store.path).unwrap();
        assert!(
            store
                .sync(&mut history, &mut cursor, Some(&entry(2)))
                .await
                .is_err()
        );
        assert_eq!(history.entries().len(), 1);
        assert_eq!(history.entries()[0].command, "echo 1");
        assert_eq!(std::fs::read(&store.path).unwrap(), b"invalid\n");
    }
}
