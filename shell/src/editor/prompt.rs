//! Complete the previous command and acquire the terminal once per prompt.
use super::Editor;
use crate::terminal::{self, Lease, emit};
use brush_core::ShellExtensions;
use brush_interactive::ShellRef;
use std::io;

impl Editor {
    /// Finish the preceding command once per Brush prompt. A redraw, help
    /// overlay or instruction never renews the lease or consumes a status.
    pub(super) async fn begin_prompt(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
    ) -> io::Result<(Lease, String)> {
        if self
            .recall
            .initialize(&mut self.engine.history, &self.options, shell)
            .await
            .is_err()
        {
            let _ = self
                .messages
                .printer()
                .print("weft · Atuin unavailable · using session recall");
        }
        let lease = Lease::acquire(self.options.use_kitty(), self.options.mouse)?;
        let (status, cwd) = {
            let runtime = shell.lock().await;
            let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
            emit(&terminal::directory(host.trim(), runtime.working_dir()))?;
            (
                runtime.last_exit_status(),
                runtime.working_dir().to_string_lossy().into_owned(),
            )
        };
        let mut elapsed_ms = 0;
        match self
            .recall
            .finish(&mut self.engine.history, status, self.options.private)
            .await
        {
            Ok(Some((cmd, ms))) => {
                elapsed_ms = ms;
                if self.options.notify_secs > 0 && ms >= self.options.notify_secs * 1000 {
                    let _ = emit(&super::native_prompt::notify_sequence(&cmd, status, ms));
                }
                if let Some(note) = super::native_prompt::telemetry_notice(status, ms) {
                    let _ = self.messages.printer().print(&format!("weft · {note}"));
                }
            }
            Ok(None) => {}
            Err(_) => {
                let _ = self
                    .messages
                    .printer()
                    .print("weft · Shared history unavailable · using session recall");
            }
        }
        self.last_status = status;
        self.last_elapsed_ms = elapsed_ms;
        self.engine.history.set_reference_time(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        );
        if self.command_marker {
            emit(&format!("\x1b]133;D;{status}\x07"))?;
            self.command_marker = false;
        }
        let runtime = shell.lock().await;
        if let Err(e) = self.control.returned(status, &runtime) {
            crate::panel::line(&e.to_string()).map_err(io::Error::other)?;
        }
        drop(runtime);
        Ok((lease, cwd))
    }

    pub(super) fn resolve_prompt(&self, cwd: &str, raw: &str) -> String {
        if self.options.prompt == super::options::PromptStyle::Native {
            super::native_prompt::render(
                std::path::Path::new(cwd),
                self.last_status,
                self.last_elapsed_ms,
                self.last_jobs,
                self.options.theme,
            )
        } else {
            raw.replace(['\x01', '\x02'], "")
        }
    }

    pub(super) async fn launch_external(
        &self,
        shell: &ShellRef<impl ShellExtensions>,
        frame: &mut crate::display::Frame,
        ps: &str,
        d: &mut bd_editor::Draft,
        cwd: &str,
        mut lease: Lease,
    ) -> io::Result<Lease> {
        let program = {
            let runtime = shell.lock().await;
            runtime
                .env_str("VISUAL")
                .filter(|s| !s.is_empty())
                .or_else(|| runtime.env_str("EDITOR"))
                .map(|s| s.into_owned())
                .unwrap_or_default()
        };
        frame.finish(ps, d.text())?;
        lease.track_cursor(false);
        drop(lease);
        let result = super::external::edit(d, &program, std::path::Path::new(cwd));
        let next = Lease::acquire(self.options.use_kitty(), self.options.mouse)?;
        if let Err(err) = result {
            d.hint = err.to_string();
        }
        Ok(next)
    }
}
