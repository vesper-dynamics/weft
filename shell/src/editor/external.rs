//! External editing is an explicit human action. A temporary program file is
//! only data. No shell expansion and no submission occur when it comes back.
use anyhow::{Context, Result, ensure};
use bd_editor::Draft;
use std::{
    fs::{OpenOptions, Permissions},
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    process::Command,
};

pub fn edit(d: &mut Draft, program: &str, cwd: &Path) -> Result<()> {
    let dir = tempfile::Builder::new()
        .prefix("weft-edit-")
        .permissions(Permissions::from_mode(0o700))
        .tempdir_in("/tmp")?;
    let path = dir.path().join("command.sh");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    file.write_all(d.text().as_bytes())?;
    drop(file);
    let mut args = program.split_whitespace();
    let editor = args
        .next()
        .context("set VISUAL or EDITOR to a trusted editor")?;
    let status = Command::new(editor)
        .args(args)
        .arg(&path)
        .current_dir(cwd)
        .status()?;
    ensure!(status.success(), "editor exited unsuccessfully");
    let mut text = String::new();
    crate::local::regular(&path)?
        .take(65537)
        .read_to_string(&mut text)?;
    ensure!(text.len() <= 65536, "edited command exceeds 64 KiB");
    let value = text.strip_suffix('\n').unwrap_or(&text);
    d.edit(0..d.text().len(), value);
    Ok(())
}
