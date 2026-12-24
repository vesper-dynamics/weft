//! Explicit editor controls. They never enter shell history, have no dispatch
//! path from noninteractive input, and cannot submit text to Brush themselves.
mod dashboard;
#[cfg(feature = "ai")]
mod diagnose;
mod inference;
mod plan;
mod providers;
mod review;

#[cfg(feature = "ai")]
use crate::assistant::Assistant;
use crate::{inspect, panel::line};
use anyhow::{Context, Result, bail, ensure};
use bd_editor::Draft;
use brush_core::ShellExtensions;
use brush_interactive::ShellRef;
use plan::Plan;
use providers::Inference;
use weft::{praxis::Task, skills};

#[derive(Default)]
pub struct Control {
    #[cfg(feature = "ai")]
    ai: Assistant,
    #[cfg(not(feature = "ai"))]
    metrics: crate::diagnostics::Metrics,
    inference: Inference,
    plan: Option<Plan>,
    bookmarks: Option<crate::research::Bookmarks>,
    proposal: Option<bd_editor::Proposal>,
    #[cfg(feature = "ai")]
    patch: Option<crate::assistant::PendingPatch>,
    last_command: Option<(String, Option<u8>)>,
}

impl Control {
    pub fn begin_trace(&mut self, start: std::time::Instant) {
        #[cfg(feature = "ai")]
        {
            self.ai.metrics.capture = Some(crate::trace::Capture::new(start));
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = start;
        }
    }

    pub fn take_metrics(&mut self) -> crate::diagnostics::Metrics {
        #[cfg(feature = "ai")]
        {
            let metrics = std::mem::take(&mut self.ai.metrics);
            // Worker probes do not replace the last chat packet.
            if metrics.primary_bytes > 0 || metrics.worker_route == Some("diagnostic") {
                self.ai.last_packet.push_str(&format!(
                    "\nReasoning bytes · primary {} · worker {}",
                    metrics.primary_reasoning_bytes, metrics.worker_reasoning_bytes
                ));
            }
            metrics
        }
        #[cfg(not(feature = "ai"))]
        {
            std::mem::take(&mut self.metrics)
        }
    }

    fn metrics_mut(&mut self) -> &mut crate::diagnostics::Metrics {
        #[cfg(feature = "ai")]
        {
            &mut self.ai.metrics
        }
        #[cfg(not(feature = "ai"))]
        {
            &mut self.metrics
        }
    }

    pub fn is_control(input: &str) -> bool {
        input.starts_with('/')
            && input
                .split_whitespace()
                .next()
                .is_some_and(|verb| crate::help::commands().any(|(name, _)| name == verb))
    }

    pub fn indicator(&self, editing: bool) -> crate::indicator::Indicator<'_> {
        #[cfg(feature = "ai")]
        {
            crate::indicator::Indicator {
                cloud: self.ai.profile.primary.external(),
                model: (matches!(self.inference, Inference::Enabled))
                    .then_some(self.ai.profile.primary.model.as_str()),
                editing,
            }
        }
        #[cfg(not(feature = "ai"))]
        {
            crate::indicator::Indicator {
                cloud: false,
                model: None,
                editing,
            }
        }
    }

    pub fn hint(&self) -> String {
        if self.plan.as_ref().is_some_and(Plan::staged) {
            return "Plan step · Enter run edited draft · Ctrl+C dismiss".into();
        }
        if self.proposal.is_some() {
            return "Ctrl+X stage proposal · /cancel dismiss".into();
        }
        #[cfg(feature = "ai")]
        if self.patch.is_some() {
            return "Pending patch · /apply write file · /cancel dismiss".into();
        }
        self.current_task()
            .map(crate::task_ui::hint)
            .unwrap_or_default()
    }

    fn task(&mut self) -> Result<&mut Task> {
        self.plan.as_mut().context("no active plan")?.editable()
    }

    pub(crate) fn current_task(&self) -> Option<&Task> {
        self.plan.as_ref().map(Plan::task)
    }

    fn show(&mut self) -> Result<()> {
        crate::task_ui::show(self.task()?)
    }

    pub async fn dispatch(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        input: &str,
        target: &Draft,
    ) -> Result<()> {
        if let Some(plan) = &mut self.plan {
            plan.dismiss();
            plan.editable()?;
        }
        // A control starts a new prompt. Only /explain may still read
        // the prior preview, and no previous offer can be staged here.
        let previous = self.proposal.take();
        #[cfg(feature = "ai")]
        let pending_patch = self.patch.take();
        let (kind, args) = input.split_once(char::is_whitespace).unwrap_or((input, ""));
        let args = args.trim();
        let result = match kind {
            "/theme" => bail!("use /theme without arguments to open Appearance"),
            "/configure" => self.configure_session(shell, args).await,
            "/status" => line(&format!(
                "Weft {} · Brush · {}\n{}",
                env!("CARGO_PKG_VERSION"),
                self.status(),
                self.hint()
            )),
            "/skills" => crate::inquiry::browse(args),
            "/inspect" if args.split_whitespace().next() == Some("measure") => {
                let query = crate::measure::parse(&args["measure".len()..])?;
                ensure!(inspect::supports(query.source()), "source unavailable");
                let m = self.metrics_mut();
                m.guide = Some(query.source());
                m.guide_route = Some("explicit");
                m.inspection = true;
                crate::measure::collect(query).await?;
                Ok(())
            }
            "/inspect" => {
                let m = self.metrics_mut();
                m.guide = skills::named(args).map(|s| s.id);
                m.guide_route = Some("explicit");
                m.inspection = inspect::supports(args);
                let result = inspect::observe(args).await?;
                line(&serde_json::to_string_pretty(&result)?)
            }
            "/find" => {
                let cwd = shell.lock().await.working_dir().to_owned();
                self.bookmarks = None;
                self.bookmarks = crate::research::display(&cwd, args, self.metrics_mut()).await?;
                Ok(())
            }
            "/around" => {
                self.bookmarks
                    .as_ref()
                    .context("run /find first")?
                    .show(args)
                    .await
            }
            "/forget" => {
                #[cfg(feature = "ai")]
                self.ai.forget();
                self.bookmarks = None;
                self.last_command = None;
                line(
                    "Question context cleared. Search locations cleared. Plans and shell history are separate.",
                )
            }
            "/worker" => {
                #[cfg(feature = "ai")]
                {
                    self.require_inference()?;
                    ensure!(
                        !self.ai.profile.primary.external(),
                        "worker paused for external providers"
                    );
                    self.ai.worker_command(shell, args).await
                }
                #[cfg(not(feature = "ai"))]
                {
                    bail!(
                        "AI support is disabled in this standalone build (rebuild with --features ai)"
                    )
                }
            }
            "/model" => self.model(args).await,
            "/apply" => {
                #[cfg(feature = "ai")]
                {
                    let patch = pending_patch.context("no pending patch")?;
                    let msg = if args.is_empty() {
                        patch.apply()?
                    } else {
                        let cwd = shell.lock().await.working_dir().to_owned();
                        review::apply_exact(patch, &cwd, args)?
                    };
                    crate::panel::heading(&msg)
                }
                #[cfg(not(feature = "ai"))]
                {
                    bail!("no pending patch · AI support is disabled in this standalone build")
                }
            }
            "/cancel" => line("Proposal or patch cleared. Use /plan cancel to discard a task."),
            "/skip" => crate::task_ui::manage(self.task()?, "skip"),
            "/plan" if args == "cancel" => {
                self.plan = None;
                line("Plan cleared")
            }
            "/plan" if args == "context" || args.starts_with("context ") => {
                #[cfg(feature = "ai")]
                {
                    let t = self.current_task().context("no active plan")?;
                    if matches!(self.inference, Inference::Disabled(_)) {
                        line("Inference disabled · preview uses default limits")?;
                    }
                    crate::assistant::preview(
                        &self.ai.profile.primary,
                        t,
                        args["context".len()..].trim(),
                    )
                }
                #[cfg(not(feature = "ai"))]
                {
                    bail!("AI context preview is unavailable in this standalone build")
                }
            }
            "/plan" if crate::task_ui::is_action(args) => {
                crate::task_ui::manage(self.task()?, args)
            }
            "/plan" if args.starts_with("local ") || args.starts_with("add ") => {
                let (action, command) = args.split_once(' ').context("expected a command")?;
                let runtime = shell.lock().await;
                ensure!(
                    !Self::is_control(command) && runtime.parse_string(command).is_ok(),
                    "invalid shell command"
                );
                let step = crate::task_ui::manual_step(command);
                if action == "local" {
                    ensure!(self.plan.is_none(), "use /plan cancel first");
                    self.plan = Some(Plan::new(
                        Task::new("Local step", vec![step]).map_err(anyhow::Error::msg)?,
                    ));
                } else {
                    self.task()?.append(step).map_err(anyhow::Error::msg)?;
                }
                self.show()
            }
            "/verify" => {
                let runtime = shell.lock().await;
                let task = self.task()?;
                crate::task_ui::verify(task, &runtime, args)?;
                if task.state() == weft::praxis::State::Verified {
                    let total = task.steps().len();
                    self.plan = None;
                    crate::panel::line(&format!(
                        "Verified · {total}/{total} checks passed · plan cleared"
                    ))?;
                }
                Ok(())
            }
            "/ask" | "/edit" | "/explain" | "/fix" | "/plan" | "/adapt" | "/research" => {
                self.request_model(shell, kind, args, target, previous.as_ref())
                    .await
            }
            _ => bail!("unknown control"),
        };
        // A displayed final verdict retires the entire task.
        if result.is_ok()
            && let Some(t) = self.current_task()
        {
            match t.state() {
                weft::praxis::State::Verified => {
                    let total = t.steps().len();
                    self.plan = None;
                    line(&format!(
                        "Verified · {total}/{total} checks passed · plan cleared"
                    ))?;
                }
                weft::praxis::State::Completed => {
                    let (verified, exit_only) = t.summary_counts();
                    let total = t.steps().len();
                    self.plan = None;
                    line(&format!(
                        "Completed · {verified}/{total} checks verified · {exit_only} exit-0 only · plan cleared"
                    ))?;
                }
                _ => {}
            }
        }
        result
    }
}
