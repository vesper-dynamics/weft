//! Private JSON command snippet store and {{placeholder}} span selection.
use anyhow::{Context, Result, ensure};
use bd_editor::Draft;
use rustix::fs::{Mode, OFlags, open};
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, symlink_metadata},
    io::{Read, Write},
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
};

pub(super) const MAX_SNIPPETS: usize = 256;
const MAX_SNIPPET_BYTES: u64 = 65536;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snippet {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub description: String,
}

pub(super) fn select_placeholder(draft: &mut Draft, from: usize) -> bool {
    let Some(rest) = draft.text().get(from..) else {
        return false;
    };
    let Some(open) = rest.find("{{") else {
        return false;
    };
    let Some(close) = rest[open + 2..].find("}}") else {
        return false;
    };
    let start = from + open;
    let end = start + 2 + close + 2;
    draft.select(start..end)
}

pub(super) fn shorten_home(path: &str, home: Option<&str>) -> String {
    if let Some(h) = home
        && let Some(rest) = path.strip_prefix(h)
        && (rest.is_empty() || rest.starts_with('/'))
    {
        return format!("~{rest}");
    }
    path.to_owned()
}

fn snippets_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("weft").join("snippets.json"))
}

pub(super) fn load_snippets() -> Result<Vec<Snippet>> {
    let path = snippets_path().context("config path unavailable")?;
    let mut bytes = Vec::new();
    crate::local::regular(&path)?
        .take(MAX_SNIPPET_BYTES + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_SNIPPET_BYTES,
        "snippets exceed 64 KiB"
    );
    let mut items: Vec<Snippet> = serde_json::from_slice(&bytes)?;
    items.truncate(MAX_SNIPPETS);
    Ok(items)
}

pub(super) fn save_snippets(items: &[Snippet]) -> Result<()> {
    let path = snippets_path().context("config path unavailable")?;
    let dir = path.parent().context("missing config dir")?;
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if symlink_metadata(dir).is_err() {
        std::fs::DirBuilder::new().mode(0o700).create(dir)?;
    }
    let data = serde_json::to_vec_pretty(items)?;
    ensure!(
        data.len() as u64 <= MAX_SNIPPET_BYTES,
        "snippets exceed 64 KiB"
    );
    let tmp = dir.join(format!(".weft-snippets-{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut file = File::from(open(
        &tmp,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::RUSR | Mode::WUSR,
    )?);
    file.write_all(&data)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

#[test]
fn snippet_placeholder_selection_and_home_shortening() {
    let mut d = Draft::default();
    d.insert("ssh {{user}}@{{host}}");
    assert!(select_placeholder(&mut d, 0));
    assert_eq!(&d.text()[d.selection().unwrap()], "{{user}}");
    assert_eq!(
        shorten_home("/home/alice/dev", Some("/home/alice")),
        "~/dev"
    );
    assert_eq!(shorten_home("/tmp/work", Some("/home/alice")), "/tmp/work");
}
