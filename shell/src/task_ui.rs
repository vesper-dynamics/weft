//! Task views and explicit verification. Only human input can select a file
//! or read a directory variable. No expansion, globs or command substitution.
mod verify;
use crate::panel::{heading, line};
use anyhow::{Context, Result, bail};
pub use verify::{evaluate, verify};
use weft::praxis::{Check, Receipt, State, Step, Task, Verdict};

pub fn state(t: &Task) -> &'static str {
    match t.state() {
        State::Ready => "Ready",
        State::Paused => "Paused",
        State::Failed => "Failed",
        State::AwaitingVerification => "Needs attention",
        State::Completed => "Completed",
        State::Verified => "Verified",
    }
}

pub fn hint(t: &Task) -> String {
    let action = match t.state() {
        State::Verified | State::Completed => return String::new(),
        State::AwaitingVerification => "/plan retry N · /plan cancel",
        State::Paused => "/plan resume",
        State::Failed => "Ctrl+X retry · /adapt",
        State::Ready => "Ctrl+X stage",
    };
    format!(
        "Plan {} · {}/{} · {action}",
        state(t),
        t.index(),
        t.steps().len()
    )
}

pub(crate) fn verdict(v: &Verdict) -> String {
    match v {
        Verdict::Unverified => "unverified".into(),
        Verdict::ExitZero => "exit 0".into(),
        Verdict::Confirmed(note) => format!("verified · {note}"),
        Verdict::Contradicted(note) => format!("failed check · {note}"),
        Verdict::Inconclusive(note) => format!("inconclusive · {note}"),
    }
}

fn outstanding(t: &Task) -> impl Iterator<Item = &Receipt> {
    t.receipts().iter().filter(|r| {
        t.current(r)
            && r.exit == 0
            && !matches!(r.verdict, Verdict::Confirmed(_) | Verdict::ExitZero)
    })
}

fn checklist(t: &Task) -> Result<()> {
    let mut found = false;
    for r in outstanding(t) {
        found = true;
        line(&format!(
            "Step {} (#{}) · {} · /verify #{} check|dir|file ...",
            r.step + 1,
            r.execution,
            r.intended.verify,
            r.execution
        ))?;
    }
    for index in 0..t.index() {
        if t.skipped(index) {
            found = true;
            line(&format!(
                "Step {} skipped · /plan retry {} to reopen",
                index + 1,
                index + 1
            ))?;
        }
    }
    if !found {
        line("No unresolved checks.")?;
    }
    Ok(())
}

pub fn manual_step(command: &str) -> Step {
    Step {
        title: "Run reviewed command".into(),
        command: command.into(),
        verify: "Exit status 0".into(),
        check: Check::ExitZero,
    }
}

pub fn is_action(args: &str) -> bool {
    matches!(
        args,
        "" | "show"
            | "diff"
            | "undo"
            | "skip"
            | "pause"
            | "resume"
            | "retry"
            | "constraint"
            | "finding"
    ) || args.starts_with("constraint ")
        || args.starts_with("finding ")
        || args.starts_with("retry ")
}

pub fn manage(t: &mut Task, args: &str) -> Result<()> {
    let (action, value) = args.split_once(' ').unwrap_or((args, ""));
    match action {
        "" | "show" => {}
        "diff" => return changes(t),
        "undo" => {
            t.undo_revision().map_err(anyhow::Error::msg)?;
            line("Previous remaining steps restored. Shell state is unchanged.")?;
        }
        "pause" => t.pause(true),
        "resume" => t.pause(false),
        "skip" => t.skip().map_err(anyhow::Error::msg)?,
        "finding" => t.add_finding(value).map_err(anyhow::Error::msg)?,
        "constraint" => t.constrain(value).map_err(anyhow::Error::msg)?,
        "retry" => {
            t.reopen(value.parse().context("use /plan retry STEP_NUMBER")?)
                .map_err(anyhow::Error::msg)?;
            line(
                "Step and later work reopened. Previous shell effects remain. Review before repeating.",
            )?;
        }
        _ => bail!("unknown plan action"),
    }
    show(t)
}

/// Compare by position and include verification text. An identical command
/// with a changed acceptance criterion is still a meaningful revision.
fn changes(t: &Task) -> Result<()> {
    let prior = t.previous_work().context("no reversible plan revision")?;
    let next = &t.steps()[t.index()..];
    let mut count = 0;
    for index in 0..prior.len().max(next.len()) {
        let (before, after) = (prior.get(index), next.get(index));
        if before == after {
            continue;
        }
        count += 1;
        heading(&format!("Step {}", t.index() + index + 1))?;
        for (label, step) in [("Before", before), ("After", after)] {
            if let Some(step) = step {
                line(&format!(
                    "{label}  {}\n  {}\n  Check  {}",
                    step.title,
                    step.command.replace('\n', "\n  "),
                    step.verify
                ))?;
            }
        }
    }
    line(&format!(
        "{count} changed positions · /plan undo restores the previous remaining steps"
    ))
}

pub fn show(t: &Task) -> Result<()> {
    heading(&format!("{} · {}", t.goal(), state(t)))?;
    if t.previous_work().is_some() {
        line("/plan diff to review the revision · /plan undo to restore previous steps")?;
    }
    for rule in t.constraints() {
        line(&format!("Keep   {rule}"))?
    }
    for note in t.findings() {
        line(&format!("Finding   {note}"))?
    }
    for (index, step) in t.steps().iter().enumerate() {
        let marker = match index.cmp(&t.index()) {
            std::cmp::Ordering::Less => t.outcome(index),
            std::cmp::Ordering::Equal => "→",
            std::cmp::Ordering::Greater => " ",
        };
        line(&format!(
            "{marker} {}  {}\n     {}\n     Check  {}",
            index + 1,
            step.title,
            step.command.replace('\n', "\n     "),
            step.verify
        ))?;
        crate::panel::review(&step.command)?;
    }
    for r in t.receipts().iter().rev().take(6) {
        let command = r.submitted.replace('\n', " ↵ ");
        line(&format!(
            "#{} · step {} · {}exit {} · {} · {command}",
            r.execution,
            r.step + 1,
            if t.current(r) {
                ""
            } else {
                "earlier attempt · "
            },
            r.exit,
            verdict(&r.verdict),
        ))?;
        if let Some(check) = r.file_check {
            line(&format!("   Latest filesystem check · {check:?}"))?;
        }
    }
    Ok(())
}
