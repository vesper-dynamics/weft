//! Local profile paths and regular-file reads for the shell. Model workspace
//! access has separate scope and review checks in bd-agent.

use anyhow::{Result, ensure};
use rustix::fs::{Mode, OFlags, open};
use std::path::Path;

pub fn xdg_config(name: &str) -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
        })?;
    let path = base.join("weft").join(name);
    let meta = std::fs::symlink_metadata(&path).ok()?;
    meta.file_type().is_file().then_some(path)
}

pub fn xdg_state_dir() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/state"))
        })?;
    Some(base.join("weft"))
}

pub fn regular(path: &Path) -> Result<std::fs::File> {
    let file = std::fs::File::from(open(
        path,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW,
        Mode::empty(),
    )?);
    ensure!(file.metadata()?.is_file(), "expected a regular file");
    Ok(file)
}

pub fn verify_file(path: &Path, expected: &str) -> Result<bool> {
    use std::io::Read;
    let mut text = String::new();
    regular(path)?.take(65537).read_to_string(&mut text)?;
    ensure!(text.len() <= 65536, "file exceeds verification limit");
    Ok(text.strip_suffix('\n').unwrap_or(&text) == expected)
}

/// Check bytes and permission on the same no-follow descriptor. Reading one
/// extra byte rejects an appended newline without buffering an arbitrary file.
pub fn file_matches(path: &Path, expected: Option<&str>, executable: bool) -> Result<bool> {
    use std::{io::Read, os::unix::fs::PermissionsExt};
    let file = regular(path)?;
    let info = file.metadata()?;
    if executable && (info.len() == 0 || info.permissions().mode() & 0o100 == 0) {
        return Ok(false);
    }
    let Some(text) = expected else {
        return Ok(true);
    };
    let mut bytes = Vec::new();
    file.take(text.len() as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes == text.as_bytes())
}

#[test]
fn proof_requires_exact_bytes_and_owner_execute_on_the_same_regular_file() -> Result<()> {
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
    };
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("demo");
    fs::write(&path, "hello\n")?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o611))?;
    assert!(file_matches(&path, Some("hello\n"), false)?);
    assert!(!file_matches(&path, Some("hello\n"), true)?);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    assert!(file_matches(&path, Some("hello\n"), true)?);
    assert!(!file_matches(&path, Some("hello"), true)?);
    assert!(!file_matches(&path, Some("wrong\n"), true)?);
    let link = dir.path().join("link");
    symlink(&path, &link)?;
    assert!(file_matches(&link, None, true).is_err());
    fs::write(&path, "")?;
    assert!(!file_matches(&path, None, true)?);
    Ok(())
}

pub fn file_nonempty(path: &Path) -> Result<bool> {
    Ok(regular(path)?.metadata()?.len() > 0)
}

pub fn file_contains(path: &Path, needle: &str) -> Result<bool> {
    use std::io::Read;
    let mut text = String::new();
    regular(path)?.take(65537).read_to_string(&mut text)?;
    ensure!(text.len() <= 65536, "file exceeds verification limit");
    Ok(text.contains(needle))
}

/// Quoting groups spaces only. Never expand a pattern, substitute a command,
/// or interpret backslashes in filenames. Preserve spaces in the comparison.
pub fn path_argument(input: &str) -> Result<(&str, Option<&str>)> {
    use anyhow::Context;
    let input = input.trim_start();
    let (path, tail) = match input.chars().next() {
        Some(quote @ ('\'' | '"')) => {
            let (path, tail) = input[1..].split_once(quote).context("unterminated path")?;
            ensure!(
                tail.is_empty() || tail.starts_with(' '),
                "expected a space after path"
            );
            (path, tail.strip_prefix(' '))
        }
        _ => match input.split_once(' ') {
            Some((path, tail)) => (path, Some(tail)),
            None => (input, None),
        },
    };
    ensure!(
        !path.is_empty() && !path.chars().any(char::is_control),
        "invalid path"
    );
    Ok((path, tail))
}

#[test]
fn quoted_path_preserves_literal_remainder() {
    assert_eq!(
        path_argument("'two words'  rest").unwrap(),
        ("two words", Some(" rest"))
    );
    assert_eq!(path_argument("dir").unwrap(), ("dir", None));
    assert!(path_argument("\"dir\"other").is_err());
    assert!(path_argument("''").is_err());
}
