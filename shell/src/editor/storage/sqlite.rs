//! Optional SQLite CLI transport. Keep commands out of argv and SQL syntax.
//! No startup file, shell interpreter, extension or interactive dot command.
use super::MAX_BYTES;
use anyhow::{Context, Result, ensure};
use std::{fmt::Write, path::Path, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};

fn query(empty: bool, record: Option<&[u8]>) -> Result<String> {
    let mut sql = String::from("PRAGMA trusted_schema=OFF;\n");
    // An editor profile can contain a typo. Never initialize a table in an
    // existing database that belongs to another application. The CLI's bail
    // flag stops on the missing table before it gets to a write transaction.
    if empty {
        sql.push_str("CREATE TABLE IF NOT EXISTS weft_history (id INTEGER PRIMARY KEY, entry TEXT NOT NULL);\n");
    } else {
        sql.push_str("SELECT id,entry FROM weft_history LIMIT 0;\n");
    }
    if let Some(row) = record {
        // Encode every byte, even quotes and newlines. Keep a bounded window
        // inside a single writer transaction shared by all Weft sessions.
        sql.push_str("BEGIN IMMEDIATE; INSERT INTO weft_history(entry) VALUES(CAST(X'");
        for byte in row {
            write!(&mut sql, "{byte:02x}")?;
        }
        sql.push_str(
            "' AS TEXT));
            DELETE FROM weft_history WHERE id NOT IN
                (SELECT id FROM weft_history ORDER BY id DESC LIMIT 50000);
            DELETE FROM weft_history WHERE id IN
                (SELECT id FROM (SELECT id, SUM(length(CAST(entry AS BLOB))+1)
                    OVER (ORDER BY id DESC) AS bytes FROM weft_history) WHERE bytes > 16777216);
            COMMIT;\n",
        );
    }
    sql.push_str(
        "SELECT entry FROM
        (SELECT id,entry FROM weft_history ORDER BY id DESC LIMIT 50000) ORDER BY id;\n",
    );
    Ok(sql)
}

pub(super) async fn exchange(path: &Path, empty: bool, record: Option<&[u8]>) -> Result<Vec<u8>> {
    let sql = query(empty, record)?;
    tokio::time::timeout(Duration::from_millis(750), async {
        let mut child = Command::new("/usr/bin/sqlite3")
            .args([
                "-batch",
                "-bail",
                "-init",
                "/dev/null",
                "-safe",
                "-noheader",
                "-list",
                "-cmd",
                ".timeout 150",
            ])
            .arg(path)
            .env_clear()
            .kill_on_drop(true)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        child
            .stdin
            .take()
            .context("missing input")?
            .write_all(sql.as_bytes())
            .await?;
        let mut bytes = Vec::new();
        child
            .stdout
            .take()
            .context("missing output")?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .await?;
        ensure!(bytes.len() as u64 <= MAX_BYTES, "history full");
        ensure!(
            child.wait().await?.success(),
            "history database unavailable"
        );
        Ok(bytes)
    })
    .await?
}

#[test]
fn command_text_cannot_enter_sql() {
    let sql = query(false, Some(b"it's fine\n.shell echo marker\n")).unwrap();
    assert!(!sql.contains("fine") && !sql.contains("marker"));
}
