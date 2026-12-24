//! Non-evaluating contextual completion providers: Git subcommands/refs,
//! Linux /proc processes, ~/.ssh/config hosts, safe $ENV vars, and fuzzy files.
use super::sources::{proc_candidates, ssh_hosts};
use crate::git::git_refs;
use bd_editor::{Candidate, Draft, Menu, matching::fuzzy_cost};
use brush_core::{
    Shell, ShellExtensions,
    escape::{QuoteMode, quote_if_needed},
};
use std::{
    fs,
    path::{Path, PathBuf},
};

const GIT_SUBCOMMANDS: &[(&str, &str)] = &[
    ("status", "working tree status"),
    ("diff", "changes between commits or tree"),
    ("log", "commit logs"),
    ("switch", "switch branches"),
    ("checkout", "switch branches or restore files"),
    ("branch", "list, create or delete branches"),
    ("commit", "record changes to repository"),
    ("add", "stage file contents"),
    ("restore", "restore working tree files"),
    ("stash", "stash working tree changes"),
    ("pull", "fetch and integrate changes"),
    ("push", "update remote refs"),
    ("fetch", "download objects and refs"),
    ("merge", "join development histories"),
    ("rebase", "reapply commits on another base"),
    ("reset", "reset HEAD to specified state"),
    ("cherry-pick", "apply existing commits"),
    ("show", "show commit details"),
    ("tag", "create or list tags"),
    ("worktree", "manage working trees"),
    ("blame", "show last commit per line"),
    ("grep", "search repository lines"),
    ("clone", "clone a repository"),
];

const GIT_REF_VERBS: &[&str] = &[
    "checkout",
    "switch",
    "merge",
    "rebase",
    "diff",
    "branch",
    "log",
    "show",
    "cherry-pick",
    "reset",
    "push",
];

pub(super) fn contextual(shell: &Shell<impl ShellExtensions>, d: &Draft) -> Option<Menu> {
    let left = d.text().get(..d.cursor())?;
    let (span_start, token) = active_token(left);
    let end = d.cursor();
    if let Some(var_prefix) = token.strip_prefix("${").or_else(|| token.strip_prefix('$'))
        && !var_prefix.contains(['/', ' ', '}'])
    {
        return complete_env(shell, d, span_start..end, token, var_prefix);
    }
    let words: Vec<&str> = left[..span_start].split_whitespace().collect();
    let cmd = *words.first()?;
    match cmd {
        "git" if words.len() == 1 && !token.starts_with('-') => {
            let items = filter_candidates(
                token,
                GIT_SUBCOMMANDS
                    .iter()
                    .map(|&(name, desc)| Candidate::new(format!("{name} "), desc)),
            );
            Menu::offer(d, span_start..end, items)
        }
        "git"
            if words.len() >= 2
                && GIT_REF_VERBS.contains(&words[1])
                && !token.starts_with('-')
                && !token.contains('/') =>
        {
            let refs = git_refs(shell.working_dir());
            let items = filter_candidates(
                token,
                refs.into_iter()
                    .filter(|(name, _)| {
                        !name.starts_with('-') && !name.chars().any(char::is_control)
                    })
                    .map(|(name, kind)| {
                        Candidate::new(
                            format!("{} ", quote_if_needed(&name, QuoteMode::BackslashEscape)),
                            kind,
                        )
                    }),
            );
            Menu::offer(d, span_start..end, items)
        }
        "kill" if !token.starts_with('-') => Menu::offer(
            d,
            span_start..end,
            filter_candidates(token, proc_candidates(false)),
        ),
        "pkill" | "pgrep" if !token.starts_with('-') => Menu::offer(
            d,
            span_start..end,
            filter_candidates(token, proc_candidates(true)),
        ),
        "ssh" | "scp" | "rsync" if !token.starts_with('-') && !token.contains('/') => {
            let home = shell.env_str("HOME")?;
            let items = filter_candidates(token, ssh_hosts(Path::new(home.as_ref())));
            Menu::offer(d, span_start..end, items)
        }
        _ => None,
    }
}

pub(super) fn fuzzy_files(shell: &Shell<impl ShellExtensions>, d: &Draft) -> Option<Menu> {
    let left = d.text().get(..d.cursor())?;
    let (span_start, token) = active_token(left);
    if token.is_empty() || token.starts_with('-') {
        return None;
    }
    let (dir_prefix, needle) = match token.rsplit_once('/') {
        Some((dir, rest)) => (format!("{dir}/"), rest),
        None => (String::new(), token),
    };
    let search_dir = if let Some(rest) = dir_prefix.strip_prefix("~/")
        && let Some(home) = shell.env_str("HOME")
    {
        Path::new(home.as_ref()).join(rest)
    } else if dir_prefix.starts_with('/') {
        PathBuf::from(&dir_prefix)
    } else {
        shell.working_dir().join(&dir_prefix)
    };
    let rd = fs::read_dir(&search_dir).ok()?;
    let show_hidden = needle.starts_with('.');
    let mut items = Vec::new();
    for entry in rd.flatten().take(512) {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        if fuzzy_cost(needle, &name).is_none() {
            continue;
        }
        let path = entry.path();
        let raw = format!("{dir_prefix}{name}");
        let mut text = quote_if_needed(&raw, QuoteMode::BackslashEscape).into_owned();
        let (desc, directory) = describe_path(&path);
        if directory {
            if !text.ends_with('/') {
                text.push('/');
            }
        } else if d.cursor() == d.text().len() {
            text.push(' ');
        }
        items.push(Candidate::new(text, desc));
    }
    Menu::offer(d, span_start..d.cursor(), items)
}

/// Use one metadata lookup for both the label and the trailing slash.
/// Only links need a second lookup to follow a possible directory target.
pub(super) fn describe_path(path: &Path) -> (String, bool) {
    use std::os::unix::fs::PermissionsExt;
    let Ok(meta) = fs::symlink_metadata(path) else {
        return ("file".into(), false);
    };
    if meta.file_type().is_symlink() {
        return if path.is_dir() {
            ("link -> dir".into(), true)
        } else {
            ("symlink".into(), false)
        };
    }
    if meta.is_dir() {
        return ("dir".into(), true);
    }
    let kind = if meta.permissions().mode() & 0o111 != 0 {
        "exec"
    } else {
        "file"
    };
    (format!("{kind} · {}", format_size(meta.len())), false)
}

#[test]
fn only_directory_targets_get_slashes() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("file");
    fs::write(&path, b"abc").unwrap();
    assert_eq!(describe_path(&path), ("file · 3B".into(), false));
    assert_eq!(describe_path(tmp.path()), ("dir".into(), true));
    let link = tmp.path().join("link");
    std::os::unix::fs::symlink("file", &link).unwrap();
    assert_eq!(describe_path(&link), ("symlink".into(), false));
    fs::remove_file(&path).unwrap();
    assert_eq!(describe_path(&link), ("symlink".into(), false));
    fs::create_dir(path).unwrap();
    assert_eq!(describe_path(&link), ("link -> dir".into(), true));
}

fn format_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "K", "M", "G"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes}B")
    } else if value < 10.0 {
        format!("{value:.1}{}", UNITS[unit])
    } else {
        format!("{value:.0}{}", UNITS[unit])
    }
}

fn active_token(left: &str) -> (usize, &str) {
    let start = left
        .rfind(|c: char| c.is_whitespace() || matches!(c, '|' | '&' | ';'))
        .map_or(0, |i| i + 1);
    (start, &left[start..])
}

fn filter_candidates(needle: &str, items: impl IntoIterator<Item = Candidate>) -> Vec<Candidate> {
    let low = needle.to_ascii_lowercase();
    items
        .into_iter()
        .filter(|c| {
            low.is_empty() || fuzzy_cost(&low, &c.text.trim_end().to_ascii_lowercase()).is_some()
        })
        .collect()
}

fn complete_env(
    shell: &Shell<impl ShellExtensions>,
    d: &Draft,
    span: std::ops::Range<usize>,
    token: &str,
    prefix: &str,
) -> Option<Menu> {
    let braced = token.starts_with("${");
    let low = prefix.to_ascii_lowercase();
    let mut items = Vec::new();
    for (name, var) in shell.env().iter() {
        if !low.is_empty() && fuzzy_cost(&low, &name.to_ascii_lowercase()).is_none() {
            continue;
        }
        let inserted = if braced {
            format!("${{{name}}}")
        } else {
            format!("${name}")
        };
        let desc = if is_sensitive_var(name) {
            "env var (redacted)".into()
        } else {
            let clean: String = var
                .value()
                .to_cow_str(shell)
                .chars()
                .filter(|c| !c.is_control())
                .take(36)
                .collect();
            if clean.is_empty() {
                "env var".into()
            } else {
                format!("env = {clean}")
            }
        };
        items.push(Candidate::new(inserted, desc));
        if items.len() >= 256 {
            break;
        }
    }
    Menu::offer(d, span, items)
}

fn is_sensitive_var(name: &str) -> bool {
    let up = name.to_ascii_uppercase();
    [
        "KEY", "TOKEN", "SECRET", "PASS", "CRED", "AUTH", "COOKIE", "SESSION",
    ]
    .iter()
    .any(|needle| up.contains(needle))
}

#[test]
fn sensitive_env_names_are_redacted() {
    assert!(is_sensitive_var("OPENAI_API_KEY"));
    assert!(is_sensitive_var("github_token"));
    assert!(!is_sensitive_var("EDITOR"));
}
