//! Explicit clipboard transfers. Never interpolate command text into argv,
//! issue terminal clipboard queries, or treat pasted bytes as key bindings.
use crate::terminal::emit;
use anyhow::{Context, Result, ensure};
use bd_editor::Draft;
use std::{path::PathBuf, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};

fn find_program(name: &str) -> Option<PathBuf> {
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let fallback = PathBuf::from("/usr/bin").join(name);
    fallback.is_file().then_some(fallback)
}

fn clipboard_command(copy: bool) -> Option<Command> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some()
        && let Some(bin) = find_program(if copy { "wl-copy" } else { "wl-paste" })
    {
        let mut cmd = Command::new(bin);
        if !copy {
            cmd.arg("--no-newline");
        }
        return Some(cmd);
    }
    if let Some(bin) = find_program("xclip") {
        let mut cmd = Command::new(bin);
        cmd.args(["-selection", "clipboard", if copy { "-in" } else { "-out" }]);
        return Some(cmd);
    }
    if let Some(bin) = find_program("xsel") {
        let mut cmd = Command::new(bin);
        cmd.args(["--clipboard", if copy { "--input" } else { "--output" }]);
        return Some(cmd);
    }
    None
}

fn osc52_sequence(text: &str) -> Result<String> {
    ensure!(text.len() <= 65536, "clipboard exceeds 64 KiB");
    Ok(format!("\x1b]52;c;{}\x07", encode_base64(text.as_bytes())))
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

pub async fn transfer(d: &mut Draft, copy: bool) -> Result<()> {
    let input = if copy {
        Some(&d.text()[d.selection().context("select text to copy")?])
    } else {
        None
    };
    let Some(mut cmd) = clipboard_command(copy) else {
        if let Some(value) = input {
            // Write-only OSC 52 fallback for SSH and minimal terminals.
            // Never query the terminal clipboard.
            emit(&osc52_sequence(value)?)?;
            d.hint = "Copied selection via terminal clipboard (OSC 52)".into();
            return Ok(());
        }
        anyhow::bail!("clipboard helper unavailable");
    };
    let output = tokio::time::timeout(Duration::from_secs(2), exchange(&mut cmd, input)).await??;
    if copy {
        d.hint = "Copied selection to system clipboard".into();
    } else {
        d.insert(&output.replace("\r\n", "\n").replace('\r', "\n"));
    }
    Ok(())
}

async fn exchange(cmd: &mut Command, input: Option<&str>) -> Result<String> {
    let mut child = cmd
        .kill_on_drop(true)
        .stderr(Stdio::null())
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(if input.is_none() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .spawn()
        .context("clipboard helper unavailable")?;
    let mut text = String::new();
    if let Some(value) = input {
        child
            .stdin
            .take()
            .context("clipboard input missing")?
            .write_all(value.as_bytes())
            .await?;
    } else {
        child
            .stdout
            .take()
            .context("clipboard output missing")?
            .take(65537)
            .read_to_string(&mut text)
            .await?;
        ensure!(text.len() <= 65536, "clipboard exceeds 64 KiB");
    }
    ensure!(child.wait().await?.success(), "clipboard helper failed");
    Ok(text)
}

#[tokio::test]
async fn clipboard_transport_bounds_paste_and_closes_copy_input() {
    exchange(&mut Command::new("/usr/bin/cat"), Some("literal $text"))
        .await
        .unwrap();
    let mut cmd = Command::new("/usr/bin/printf");
    cmd.arg("a\nb");
    assert_eq!(exchange(&mut cmd, None).await.unwrap(), "a\nb");
    let mut big = Command::new("/usr/bin/printf");
    big.arg("%70000d").arg("0");
    assert!(exchange(&mut big, None).await.is_err());
    assert_eq!(osc52_sequence("hi").unwrap(), "\x1b]52;c;aGk=\x07");
    assert_eq!(osc52_sequence("weft").unwrap(), "\x1b]52;c;d2VmdA==\x07");
}
