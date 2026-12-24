//! Import a bounded host-local snapshot once when the shell has initialized
//! Atuin. Its own hooks own persistence. No search terms or commands are sent
//! to the helper, and no background refresh can replace a live selection.
use anyhow::{Context, Result, ensure};
use bd_editor::{Entry, History};
use serde::Deserialize;
use std::{process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};

const LIMIT: u64 = 4 << 20;

#[derive(Deserialize)]
struct Row {
    command: String,
    cwd: String,
    exit: i64,
    duration_ns: i64,
    timestamp: String,
    deleted_at: Option<String>,
}

fn decode(bytes: &[u8]) -> Result<History> {
    let mut entries = Vec::new();
    for line in std::str::from_utf8(bytes)?.lines().take(512) {
        let row: Row = serde_json::from_str(line)?;
        let (Ok(status), Ok(ns)) = (row.exit.try_into(), u64::try_from(row.duration_ns)) else {
            continue; // In-progress commands have negative duration and exit.
        };
        if row.deleted_at.is_some()
            || crate::control::Control::is_control(&row.command)
            || row.cwd.chars().any(char::is_control)
        {
            continue;
        }
        let time: jiff::Timestamp = row.timestamp.parse()?;
        entries.push((
            time,
            Entry {
                command: row.command,
                directory: row.cwd,
                status,
                elapsed_ms: ns / 1_000_000,
                timestamp: time.as_second().max(0) as u64,
            },
        ));
    }
    entries.sort_by_key(|(t, _)| *t);
    let mut history = History::default();
    for (_, entry) in entries {
        history.remember(entry);
    }
    Ok(history)
}

pub(super) async fn snapshot(session: &str) -> Result<History> {
    ensure!(
        session.len() <= 128
            && session
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-'),
        "invalid Atuin session"
    );
    let mut command = Command::new("/usr/bin/atuin");
    command
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("ATUIN_SESSION", session);
    for key in [
        "HOME",
        "USER",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_STATE_HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CACHE_HOME",
        "ATUIN_CONFIG_DIR",
        "ATUIN_DATA_DIR",
    ] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    let mut child = command
        .args([
            "search",
            "--filter-mode",
            "host",
            "--search-mode",
            "prefix",
            "--limit",
            "512",
            "--style",
            "ndjson",
            "",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut bytes = vec![];
    timeout(Duration::from_millis(750), async {
        child
            .stdout
            .take()
            .context("missing Atuin output pipe")?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .await?;
        ensure!(bytes.len() <= LIMIT as usize, "Atuin snapshot too large");
        ensure!(child.wait().await?.success(), "Atuin search failed");
        Ok::<_, anyhow::Error>(())
    })
    .await??;
    decode(&bytes)
}

#[test]
fn only_completed_visible_shell_commands_in_time_order() {
    let rows = [
        ("new", 1, 5),
        ("old", 0, 2),
        ("hidden", -1, 3),
        (" space", 0, 4),
        ("/ask ignored", 0, 1),
    ]
    .map(|(command, exit, sec)| {
        serde_json::json!({
            "command":command,"exit":exit,"duration_ns":9000000,"cwd":"/project",
            "timestamp":format!("2026-01-01T00:00:0{sec}Z")
        })
        .to_string()
    })
    .join("\n");
    let history = decode(rows.as_bytes()).unwrap();
    let items = history.entries();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].command, "old");
    assert_eq!(items[1].command, "new");
    assert_eq!(items[1].status, 1);
    assert_eq!(items[1].elapsed_ms, 9);
    assert!(decode(b"not a row").is_err());
}
