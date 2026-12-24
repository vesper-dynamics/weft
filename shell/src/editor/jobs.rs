//! Brush owns jobs. Poll its table only at a prompt and queue notifications
//! through the same bounded path as other background messages.
use super::Editor;
use bd_editor::{Intent, Line};
use brush_core::{Shell, ShellExtensions, ShellVariable, jobs::JobState};
use brush_interactive::ShellRef;

pub(super) fn dimensions(shell: &mut Shell<impl ShellExtensions>, size: (usize, usize)) {
    for (name, value) in [("COLUMNS", size.0), ("LINES", size.1)] {
        let old = shell.env_var(name);
        if old.is_some_and(ShellVariable::is_readonly) {
            continue;
        }
        let mut var = ShellVariable::new(value.to_string());
        if old.is_some_and(ShellVariable::is_exported) {
            var.export();
        }
        let _ = shell.set_env_global(name, var);
    }
}

impl Editor {
    pub(super) async fn poll_jobs(&mut self, shell: &ShellRef<impl ShellExtensions>) {
        let mut runtime = shell.lock().await;
        if !runtime.options().enable_job_control || runtime.jobs().jobs.is_empty() {
            self.last_jobs = runtime.jobs().jobs.len();
            self.stopped_jobs.clear();
            self.warned_exit = false;
            return;
        }
        if let Ok(done) = runtime.jobs_mut().poll() {
            for (job, _) in done {
                let message = job.to_string();
                let _ = self
                    .messages
                    .printer()
                    .print(&message[..message.floor_char_boundary(4096)]);
            }
        }
        self.last_jobs = runtime.jobs().jobs.len();
        let stopped = runtime
            .jobs()
            .jobs
            .iter()
            .filter(|job| matches!(job.state, JobState::Stopped));
        let mut current = Vec::new();
        for job in stopped {
            current.push(job.id);
            if !self.stopped_jobs.contains(&job.id) {
                let message = job.to_string();
                let _ = self
                    .messages
                    .printer()
                    .print(&message[..message.floor_char_boundary(4096)]);
            }
        }
        if current != self.stopped_jobs {
            self.warned_exit = false;
            self.stopped_jobs = current;
        }
    }

    /// Guard a direct interactive exit only. Never interpret arbitrary shell
    /// code or rewrite commands containing redirects, expansions or pipelines.
    pub(super) async fn warn_exit(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        intent: &Intent,
        line: &mut Line,
    ) -> bool {
        if *intent == Intent::Interrupt {
            self.warned_exit = false;
        }
        if !matches!(intent, Intent::Submit | Intent::Eof) {
            return false;
        }
        let mut words = line.draft.text().split_whitespace();
        let exiting = *intent == Intent::Eof
            || (words.next() == Some("exit")
                && words.next().is_none_or(|n| n.parse::<i64>().is_ok())
                && words.next().is_none());
        if !exiting || std::mem::take(&mut self.warned_exit) {
            self.warned_exit = false;
            return false;
        }
        if !shell
            .lock()
            .await
            .jobs()
            .jobs
            .iter()
            .any(|j| matches!(j.state, JobState::Stopped))
        {
            return false;
        }
        self.warned_exit = true;
        self.control.dismiss();
        *line = Line::default();
        let _ = self.messages.printer().print("There are stopped jobs.");
        true
    }
}
