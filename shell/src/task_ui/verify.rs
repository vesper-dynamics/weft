//! Local checks. Evaluate declarative step assertions automatically on return
//! and support explicit `/verify` checks without running shell expansions.
use super::{checklist, show};
use crate::{local, panel::line};
use anyhow::{Context, Result, bail, ensure};
use brush_core::{Shell, ShellExtensions};
use std::path::{Path, PathBuf};
use weft::praxis::{Check, FileCheck, Task, Verdict};

fn resolve(shell: &Shell<impl ShellExtensions>, spec: &str, dir: bool) -> Result<PathBuf> {
    if spec == "~" || spec.starts_with("~/") {
        let home = shell
            .env_str("HOME")
            .map(|s| s.into_owned())
            .or_else(|| std::env::var("HOME").ok())
            .context("HOME is unset")?;
        ensure!(
            home.starts_with('/') && !home.chars().any(char::is_control),
            "expected an absolute HOME"
        );
        let relative = spec.strip_prefix("~/").unwrap_or("");
        ensure!(
            !relative.starts_with('/') && !relative.split('/').any(|s| s == ".."),
            "expected a relative path without parent traversal"
        );
        let mut path = PathBuf::from(home);
        if !relative.is_empty() {
            path.push(relative);
        }
        return Ok(path);
    }
    let Some(tail) = spec.strip_prefix('$') else {
        return Ok(shell.working_dir().join(spec));
    };
    let (name, relative) = tail.split_once('/').unwrap_or((tail, ""));
    ensure!(
        name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'),
        "expected a simple directory variable"
    );
    ensure!(
        dir || !relative.is_empty(),
        "expected $VARIABLE/relative-path"
    );
    ensure!(
        !relative.starts_with('/') && !relative.split('/').any(|s| s == ".."),
        "expected a relative path without parent traversal"
    );
    let base = shell.env_str(name).context("unset directory variable")?;
    ensure!(
        base.starts_with('/') && !base.chars().any(char::is_control),
        "expected an absolute directory variable"
    );
    let mut path = PathBuf::from(base.as_ref());
    if !relative.is_empty() {
        path.push(relative);
    }
    Ok(path)
}

fn directory(path: &Path) -> Result<bool> {
    // Remove trailing slashes and dot components before the final no-follow
    // check. Otherwise the kernel can follow a directory symlink first.
    let normalized: PathBuf = path.components().collect();
    let info = normalized.symlink_metadata()?;
    ensure!(!info.is_symlink(), "final path is a symbolic link");
    Ok(info.is_dir())
}

/// Evaluate a step's declarative check right after exit 0. Pure local I/O only.
pub fn evaluate(
    shell: &Shell<impl ShellExtensions>,
    check: &Check,
) -> (Verdict, Option<FileCheck>, Option<String>) {
    match check {
        Check::ExitZero => (Verdict::ExitZero, None, None),
        Check::Dir { path } => {
            match resolve(shell, path, true).and_then(|p| Ok((directory(&p)?, p))) {
                Ok((true, resolved)) => (
                    Verdict::Confirmed("directory verified".into()),
                    Some(FileCheck::DirectoryPresent),
                    Some(format!("verified dir {}", resolved.display())),
                ),
                Ok((false, resolved)) => (
                    Verdict::Contradicted("path is not a directory".into()),
                    Some(FileCheck::NotDirectory),
                    Some(format!("not a directory: {}", resolved.display())),
                ),
                Err(e) => (
                    Verdict::Contradicted(format!("directory check failed: {e}")),
                    Some(FileCheck::DirectoryUnavailable),
                    Some(format!("directory check failed ({path}): {e}")),
                ),
            }
        }
        Check::Cwd { path } => match resolve(shell, path, true) {
            Ok(expected) => {
                let actual = shell.working_dir();
                let exp_norm: PathBuf = expected.components().collect();
                let act_norm: PathBuf = actual.components().collect();
                let same = act_norm == exp_norm
                    || std::fs::canonicalize(actual)
                        .ok()
                        .zip(std::fs::canonicalize(&expected).ok())
                        .is_some_and(|(a, b)| a == b);
                if same {
                    (
                        Verdict::Confirmed("working directory verified".into()),
                        Some(FileCheck::DirectoryPresent),
                        Some(format!("verified cwd {}", actual.display())),
                    )
                } else {
                    (
                        Verdict::Contradicted("working directory differs".into()),
                        Some(FileCheck::NotDirectory),
                        Some(format!(
                            "cwd is {}, expected {}",
                            actual.display(),
                            expected.display()
                        )),
                    )
                }
            }
            Err(e) => (
                Verdict::Contradicted(format!("cwd check failed: {e}")),
                Some(FileCheck::DirectoryUnavailable),
                Some(format!("cwd check failed ({path}): {e}")),
            ),
        },
        Check::File { path } => {
            match resolve(shell, path, false).and_then(|p| Ok((local::file_nonempty(&p)?, p))) {
                Ok((true, resolved)) => (
                    Verdict::Confirmed("file verified".into()),
                    Some(FileCheck::Matched),
                    Some(format!("verified file {}", resolved.display())),
                ),
                Ok((false, resolved)) => (
                    Verdict::Contradicted("file is empty".into()),
                    Some(FileCheck::Different),
                    Some(format!("file is empty: {}", resolved.display())),
                ),
                Err(e) => (
                    Verdict::Contradicted(format!("file check failed: {e}")),
                    Some(FileCheck::Unavailable),
                    Some(format!("file check failed ({path}): {e}")),
                ),
            }
        }
        Check::Executable { path } | Check::FileExact { path, .. } => {
            let (expected, executable, label) = match check {
                Check::FileExact {
                    text, executable, ..
                } => (
                    Some(text.as_str()),
                    *executable,
                    if *executable {
                        "exact bytes and owner execute bit"
                    } else {
                        "exact bytes"
                    },
                ),
                _ => (None, true, "nonempty file and owner execute bit"),
            };
            match resolve(shell, path, false)
                .and_then(|p| local::file_matches(&p, expected, executable))
            {
                Ok(true) => (
                    Verdict::Confirmed(format!("verified {label}")),
                    Some(FileCheck::Matched),
                    Some(format!("verified {label} · {path}")),
                ),
                Ok(false) => (
                    Verdict::Contradicted(format!("expected {label}")),
                    Some(FileCheck::Different),
                    Some(format!("expected {label} · {path}")),
                ),
                Err(e) => (
                    Verdict::Contradicted(format!("file check failed: {e}")),
                    Some(FileCheck::Unavailable),
                    Some(format!("file check failed ({path}): {e}")),
                ),
            }
        }
        Check::FileContains { path, text } => match resolve(shell, path, false)
            .and_then(|p| Ok((local::file_contains(&p, text)?, p)))
        {
            Ok((true, resolved)) => (
                Verdict::Confirmed("file content verified".into()),
                Some(FileCheck::Matched),
                Some(format!("verified file {}", resolved.display())),
            ),
            Ok((false, resolved)) => (
                Verdict::Contradicted("expected text not found in file".into()),
                Some(FileCheck::Different),
                Some(format!("expected text missing in {}", resolved.display())),
            ),
            Err(e) => (
                Verdict::Contradicted(format!("file check failed: {e}")),
                Some(FileCheck::Unavailable),
                Some(format!("file check failed ({path}): {e}")),
            ),
        },
        Check::EnvSet { name } => match shell.env_str(name) {
            Some(v) if !v.is_empty() => (
                Verdict::Confirmed(format!("${name} set")),
                None,
                Some(format!("verified ${name} is set")),
            ),
            _ => (
                Verdict::Contradicted(format!("${name} is unset or empty")),
                None,
                Some(format!("${name} is unset or empty")),
            ),
        },
    }
}

/// A bare receipt number can be confused with a path. Require the displayed
/// hash prefix for the optional selector and never substitute the latest on error.
fn target(args: &str, latest: usize) -> Result<(usize, &str)> {
    let Some(rest) = args.strip_prefix('#') else {
        return Ok((latest, args));
    };
    let (id, request) = rest.split_once(' ').unwrap_or((rest, ""));
    let number = id.parse().context("expected /verify #NUMBER")?;
    ensure!(number > 0, "execution numbers start at one");
    Ok((number, request.trim_start()))
}

/// A manual observation can supplement a declared criterion. It must never
/// replace a failed content or permission check with an unrelated success.
fn recheck(task: &mut Task, shell: &Shell<impl ShellExtensions>, id: usize) -> Result<()> {
    let receipt = task.check_target(id).map_err(anyhow::Error::msg)?;
    let check = &receipt.intended.check;
    ensure!(
        !check.is_exit_zero(),
        "no declared check · use /verify dir or file"
    );
    let (verdict, result, detail) = evaluate(shell, check);
    if let Some(result) = result {
        task.file_result_for(id, result)
            .map_err(anyhow::Error::msg)?;
    }
    task.attest(id, verdict).map_err(anyhow::Error::msg)?;
    if let Some(message) = detail {
        line(&message)?;
    }
    show(task)
}

pub fn verify(task: &mut Task, shell: &Shell<impl ShellExtensions>, args: &str) -> Result<()> {
    ensure!(!task.receipts().is_empty(), "no submitted plan step");
    let (id, request) = target(args, task.receipts().len())?;
    let r = task.execution(id).map_err(anyhow::Error::msg)?;
    line(&format!(
        "Execution #{id} · step {} · {}exit {} · {}\nCheck  {}",
        r.step + 1,
        if task.current(r) {
            ""
        } else {
            "earlier attempt · "
        },
        r.exit,
        r.submitted.replace('\n', " ↵ "),
        r.intended.verify
    ))?;
    if let Some(check) = r.file_check {
        line(&format!("Latest filesystem check · {check:?}"))?;
    }
    if request.is_empty() {
        return checklist(task);
    }
    let declared = !task
        .check_target(id)
        .map_err(anyhow::Error::msg)?
        .intended
        .check
        .is_exit_zero();
    if request == "check" {
        return recheck(task, shell, id);
    }
    let (mode, rest) = request
        .split_once(' ')
        .context("use /verify [#N] dir PATH or file PATH TEXT")?;
    let (spec, expected) = local::path_argument(rest)?;
    let (path, result, yes, no, unknown) = match (mode, expected) {
        ("dir", None) => {
            let path = resolve(shell, spec, true)?;
            let result = directory(&path);
            (
                path,
                result,
                FileCheck::DirectoryPresent,
                FileCheck::NotDirectory,
                FileCheck::DirectoryUnavailable,
            )
        }
        ("file", Some(text)) if !text.is_empty() && !text.contains(['\n', '\r']) => {
            let path = resolve(shell, spec, false)?;
            let result = local::verify_file(&path, text);
            (
                path,
                result,
                FileCheck::Matched,
                FileCheck::Different,
                FileCheck::Unavailable,
            )
        }
        _ => bail!("use /verify [#N] dir PATH or file PATH TEXT"),
    };
    let check = match result {
        Ok(true) => yes,
        Ok(false) => no,
        Err(_) => unknown,
    };
    task.file_result_for(id, check)
        .map_err(anyhow::Error::msg)?;
    line(&format!("Observed path   {}", path.display()))?;
    let matched = result?;
    let message = match (mode, matched) {
        ("dir", true) => "Observed directory.",
        ("dir", false) => "The path is not a directory.",
        (_, true) => "Observed matching file content.",
        (_, false) => "File content differs.",
    };
    if matched && declared {
        line(message)?;
        return recheck(task, shell, id);
    }
    if matched {
        task.attest(id, Verdict::Confirmed(message.into()))
            .map_err(anyhow::Error::msg)?;
        line(&format!("{message} Execution #{id} verified."))?;
        show(task)
    } else {
        line(message)
    }
}

#[test]
fn invalid_selector_never_selects_the_latest_receipt() {
    assert_eq!(target("#3 dir $WORK", 5).unwrap(), (3, "dir $WORK"));
    assert_eq!(target("file x y", 5).unwrap(), (5, "file x y"));
    for bad in ["#0", "#", "#x", "#-2 file demo hello"] {
        assert!(target(bad, 5).is_err());
    }
}

#[tokio::test]
async fn declarative_checks_verify_files_dirs_cwd_and_vars() {
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("app");
    std::fs::create_dir(&sub).unwrap();
    std::fs::write(sub.join("main.go"), "package main\n").unwrap();
    let mut shell = brush_core::Shell::builder()
        .interactive(false)
        .build()
        .await
        .unwrap();
    shell.set_working_dir(&sub).unwrap();
    shell
        .set_env_global("APP", brush_core::ShellVariable::new(sub.to_str().unwrap()))
        .unwrap();

    for check in [
        Check::Dir {
            path: "$APP".into(),
        },
        Check::Cwd {
            path: "$APP".into(),
        },
        Check::File {
            path: "main.go".into(),
        },
        Check::FileContains {
            path: "main.go".into(),
            text: "package main".into(),
        },
        Check::EnvSet { name: "APP".into() },
    ] {
        let (verdict, _, _) = evaluate(&shell, &check);
        assert!(matches!(verdict, Verdict::Confirmed(_)), "{check:?}");
    }
    let (verdict, _, _) = evaluate(
        &shell,
        &Check::FileContains {
            path: "main.go".into(),
            text: "missing".into(),
        },
    );
    assert!(matches!(verdict, Verdict::Contradicted(_)));
}
