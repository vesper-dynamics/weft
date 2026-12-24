//! Bounded local Git metadata shared by the prompt and completion.
//! Keep the worktree HEAD separate from the common ref store.
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

fn line(path: &Path) -> Option<String> {
    let mut text = String::new();
    crate::local::regular(path)
        .ok()?
        .take(4097)
        .read_to_string(&mut text)
        .ok()?;
    let value = text.trim_end_matches(['\r', '\n']);
    if text.len() > 4096 || value.is_empty() || value.chars().any(char::is_control) {
        return None;
    }
    Some(value.to_owned())
}

pub(crate) fn head_label(cwd: &Path) -> Option<String> {
    let head = line(&find_git_dir(cwd)?.join("HEAD"))?;
    if let Some(name) = head.strip_prefix("ref: refs/heads/") {
        return Some(name.to_owned());
    }
    if let Some(name) = head.strip_prefix("ref: ") {
        return Some(name.rsplit('/').next()?.to_owned());
    }
    if !matches!(head.len(), 40 | 64) || !head.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("@{}", &head[..7]))
}

fn find_git_dir(start: &Path) -> Option<PathBuf> {
    let mut dir = Some(start);
    for _ in 0..32 {
        let cur = dir?;
        let dot = cur.join(".git");
        if dot.is_dir() {
            return Some(dot);
        }
        if dot.is_file()
            && let Some(text) = line(&dot)
            && let Some(target) = text.trim().strip_prefix("gitdir:")
        {
            let path = PathBuf::from(target.trim());
            return Some(if path.is_absolute() {
                path
            } else {
                cur.join(path)
            });
        }
        dir = cur.parent();
    }
    None
}

pub(super) fn git_refs(cwd: &Path) -> Vec<(String, &'static str)> {
    let Some(git_dir) = find_git_dir(cwd) else {
        return Vec::new();
    };
    let git_dir = line(&git_dir.join("commondir"))
        .map(|dir| git_dir.join(dir))
        .unwrap_or(git_dir);
    let mut out = Vec::new();
    let mut remaining = 1024;
    collect_refs(
        &git_dir.join("refs/heads"),
        "",
        "local branch",
        &mut out,
        &mut remaining,
    );
    collect_refs(
        &git_dir.join("refs/tags"),
        "",
        "tag",
        &mut out,
        &mut remaining,
    );
    collect_refs(
        &git_dir.join("refs/remotes"),
        "",
        "remote ref",
        &mut out,
        &mut remaining,
    );
    if out.len() < 256
        && let Ok(file) = crate::local::regular(&git_dir.join("packed-refs"))
    {
        let mut text = String::new();
        let _ = file.take(65536).read_to_string(&mut text);
        for line in text.lines() {
            if let Some((_, rf)) = line.split_once(' ')
                && !line.starts_with(['#', '^'])
            {
                let parsed = rf
                    .strip_prefix("refs/heads/")
                    .map(|n| (n, "local branch"))
                    .or_else(|| rf.strip_prefix("refs/tags/").map(|n| (n, "tag")))
                    .or_else(|| rf.strip_prefix("refs/remotes/").map(|n| (n, "remote ref")));
                if let Some((name, kind)) = parsed
                    && !out.iter().any(|(existing, _)| existing == name)
                {
                    out.push((name.to_owned(), kind));
                    if out.len() >= 256 {
                        break;
                    }
                }
            }
        }
    }
    out
}

fn collect_refs(
    dir: &Path,
    prefix: &str,
    kind: &'static str,
    out: &mut Vec<(String, &'static str)>,
    remaining: &mut usize,
) {
    if prefix.matches('/').count() >= 16 || !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for entry in rd {
        if out.len() >= 256 || *remaining == 0 {
            return;
        }
        *remaining -= 1;
        let Ok(entry) = entry else { continue };
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let full = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let path = entry.path();
        let Ok(kind_of_file) = entry.file_type() else {
            continue;
        };
        if kind_of_file.is_dir() {
            collect_refs(&path, &full, kind, out, remaining);
        } else if kind_of_file.is_file() && !full.ends_with("/HEAD") && !full.ends_with(".lock") {
            out.push((full, kind));
        }
    }
}

#[test]
fn worktree_refs_and_malformed_heads() {
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path();
    fs::create_dir_all(cwd.join("common/refs/heads")).unwrap();
    fs::create_dir(cwd.join("meta")).unwrap();
    fs::write(cwd.join(".git"), "gitdir: meta\n").unwrap();
    fs::write(cwd.join("meta/commondir"), "../common\n").unwrap();
    fs::write(cwd.join("common/refs/heads/main"), "").unwrap();
    let head = cwd.join("meta/HEAD");
    fs::write(&head, "ref: refs/heads/main\n").unwrap();
    assert_eq!(head_label(cwd).as_deref(), Some("main"));
    assert_eq!(git_refs(cwd), [("main".into(), "local branch")]);
    fs::write(&head, "a".repeat(40)).unwrap();
    assert_eq!(head_label(cwd).as_deref(), Some("@aaaaaaa"));
    for bad in ["123456界", "ref: refs/heads/a\nb", &"a".repeat(4097)] {
        fs::write(&head, bad).unwrap();
        assert!(head_label(cwd).is_none());
    }
}
