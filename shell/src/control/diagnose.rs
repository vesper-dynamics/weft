//! Add a current metadata observation to /fix for one literal cat operand.
//! Never evaluate shell syntax, follow links, read contents or capture output.
use std::{io::ErrorKind, path::Path, time::Duration};

fn operand(command: &str) -> Option<&str> {
    let name = command.strip_prefix("cat ")?;
    if name.is_empty()
        || name.starts_with('-')
        || matches!(name, "." | "..")
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return None;
    }
    Some(name)
}

/// Keep the decision to stop investigating independent of prompt wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Entry {
    Missing,
    Symlink,
    Regular,
    Other,
    Unavailable,
}

impl Entry {
    pub(super) fn description(self) -> &'static str {
        match self {
            Self::Missing => "absent",
            Self::Symlink => "symlink, target not inspected",
            Self::Regular => "regular file present, contents and permissions untested",
            Self::Other => "present, not a regular file",
            Self::Unavailable => "metadata unavailable",
        }
    }
}

pub(super) async fn observation(cwd: &Path, command: &str) -> Option<Entry> {
    let name = operand(command)?;
    let read = tokio::fs::symlink_metadata(cwd.join(name));
    let result = tokio::time::timeout(Duration::from_secs(1), read).await;
    Some(match result {
        Ok(Ok(meta)) if meta.is_symlink() => Entry::Symlink,
        Ok(Ok(meta)) if meta.is_file() => Entry::Regular,
        Ok(Ok(_)) => Entry::Other,
        Ok(Err(e)) if e.kind() == ErrorKind::NotFound => Entry::Missing,
        _ => Entry::Unavailable,
    })
}

#[tokio::test]
async fn checks_only_a_literal_name_in_the_current_directory() {
    let root = tempfile::tempdir().unwrap();
    for cmd in [
        "cat ../x",
        "cat -n",
        "cat $X",
        "cat x y",
        "cat x;true",
        "cat /x",
        "cat *",
        "cat .",
    ] {
        assert!(observation(root.path(), cmd).await.is_none());
    }
    assert_eq!(
        observation(root.path(), "cat demo").await,
        Some(Entry::Missing)
    );
    std::fs::write(root.path().join("present"), "").unwrap();
    assert_eq!(
        observation(root.path(), "cat present").await,
        Some(Entry::Regular)
    );
    std::os::unix::fs::symlink("unavailable", root.path().join("demo")).unwrap();
    assert_eq!(
        observation(root.path(), "cat demo").await,
        Some(Entry::Symlink)
    );
}
