//! Bind an in-flight receipt to its own task. A proposal can exist while a
//! step is staged, but it cannot supply the submitted text or the exit status.
use crate::editor::SubmittedLine;
use anyhow::{Result, ensure};
use bd_editor::{Draft, Proposal};
use weft::praxis::Task;

enum Phase {
    Reviewing,
    Staged,
    AwaitingStatus(String),
}

pub(super) struct Plan {
    task: Task,
    phase: Phase,
}

impl Plan {
    pub fn new(task: Task) -> Self {
        Self {
            task,
            phase: Phase::Reviewing,
        }
    }

    pub fn task(&self) -> &Task {
        &self.task
    }

    pub fn editable(&mut self) -> Result<&mut Task> {
        ensure!(
            matches!(self.phase, Phase::Reviewing),
            "finish the staged step first"
        );
        Ok(&mut self.task)
    }

    pub fn staged(&self) -> bool {
        matches!(self.phase, Phase::Staged)
    }

    pub fn stage(&mut self, draft: &mut Draft) -> Result<()> {
        let step = self.editable()?.ready().map_err(anyhow::Error::msg)?;
        Proposal::new(step.command.clone(), draft)
            .stage(draft)
            .map_err(anyhow::Error::msg)?;
        self.phase = Phase::Staged;
        Ok(())
    }

    /// A control or interrupt can cancel staging, never an actual submission.
    pub fn dismiss(&mut self) {
        if self.staged() {
            self.phase = Phase::Reviewing;
        }
    }

    pub fn submitted(&mut self, line: &SubmittedLine) {
        if self.staged() {
            self.phase = if line.text().trim().is_empty() {
                Phase::Reviewing
            } else {
                Phase::AwaitingStatus(line.text().to_owned())
            };
        }
    }

    /// Consume the association once, evaluating any declarative step check.
    /// A later prompt must never record the same execution a second time.
    pub fn returned(
        &mut self,
        code: u8,
        shell: &brush_core::Shell<impl brush_core::ShellExtensions>,
    ) -> Result<Option<Option<String>>> {
        let Phase::AwaitingStatus(actual) = &mut self.phase else {
            return Ok(None);
        };
        let actual = std::mem::take(actual);
        self.phase = Phase::Reviewing;
        let (verdict, file_check, detail) = if code == 0 {
            if let Some(step) = self.task.focus() {
                crate::task_ui::evaluate(shell, &step.check)
            } else {
                (weft::praxis::Verdict::ExitZero, None, None)
            }
        } else {
            (weft::praxis::Verdict::Unverified, None, None)
        };
        self.task
            .record_checked(actual, code, verdict, file_check)
            .map_err(anyhow::Error::msg)?;
        Ok(Some(detail))
    }
}
