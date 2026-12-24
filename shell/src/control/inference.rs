//! Separate literal external requests from local context resolution. Only
//! completely decoded and validated replies may change the review state.
use super::Control;
#[cfg(feature = "ai")]
use super::Plan;
#[cfg(feature = "ai")]
use crate::{
    assistant::Reply,
    panel::{heading, line},
};
use anyhow::Result;
#[cfg(feature = "ai")]
use anyhow::{Context, ensure};
use bd_editor::{Draft, Proposal};
use brush_core::ShellExtensions;
use brush_interactive::ShellRef;
#[cfg(feature = "ai")]
use weft::praxis::Task;

impl Control {
    pub(super) async fn request_model(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        kind: &str,
        args: &str,
        target: &Draft,
        previous: Option<&Proposal>,
    ) -> Result<()> {
        self.require_inference()?;
        #[cfg(not(feature = "ai"))]
        {
            let _ = (shell, kind, args, target, previous);
            anyhow::bail!(
                "AI support is disabled in this standalone build (rebuild with --features ai)"
            )
        }
        #[cfg(feature = "ai")]
        {
            if kind == "/plan" {
                ensure!(self.plan.is_none(), "use /adapt or /plan cancel first")
            }
            let task_question = kind == "/ask" && args.split_whitespace().next() == Some("@task");
            let result = if task_question {
                ensure!(
                    !self.ai.profile.primary.external(),
                    "Praxis context requires a local provider"
                );
                let question = args.trim_start()["@task".len()..].trim();
                ensure!(!question.is_empty(), "use /ask @task QUESTION");
                let task = self
                    .plan
                    .as_ref()
                    .map(Plan::task)
                    .context("no active plan")?;
                self.ai.ask(shell, kind, question, Some(task)).await?
            } else if self.ai.profile.primary.external() {
                ensure!(
                    kind != "/fix",
                    "command context stays local · use /ask with explicit text"
                );
                self.ai.external(shell, kind, args).await?
            } else if kind == "/fix" {
                let (cmd, status) = self
                    .last_command
                    .as_ref()
                    .context("no recent shell command to diagnose")?;
                let code = status.context("last command has no recorded exit status")?;
                ensure!(
                    code != 0 || !args.is_empty(),
                    "last command exited 0 · pass a note with /fix NOTE to ask about it"
                );
                let cwd = shell.lock().await.working_dir().to_owned();
                let observation = super::diagnose::observation(&cwd, cmd).await;
                if observation.is_some() {
                    self.ai.metrics.inspection = true;
                    heading("Checking file metadata")?;
                }

                if args.is_empty() && observation == Some(super::diagnose::Entry::Missing) {
                    self.ai.diagnose_missing(shell, cmd, code).await?
                } else {
                    let mut prompt = format!(
                        "My last shell command was:\n```bash\n{cmd}\n```\nIt exited with status {code}."
                    );
                    if let Some(fact) = observation {
                        let fact = fact.description();
                        prompt.push_str(&format!("\nCurrent observation for the literal cat operand: {fact}. This is a fresh check, not the earlier output. Do not repeat it or assume missing contents."));
                    }
                    if !args.is_empty() {
                        prompt.push_str("\nNote: ");
                        prompt.push_str(args);
                    }
                    prompt.push_str(
                        "\nDiagnose why it failed. Use tools only for unresolved questions. Offer a reviewed fix via propose_command if the intended outcome is clear.",
                    );
                    self.ai.ask(shell, "/ask", &prompt, None).await?
                }
            } else {
                let context = if kind == "/adapt" {
                    Some(
                        self.plan
                            .as_ref()
                            .map(Plan::task)
                            .context("no active plan")?,
                    )
                } else {
                    None
                };
                let request = match (kind, args) {
                    ("/adapt", _) => crate::assistant::adapt_request(args),
                    ("/explain", "") => previous
                        .map(Proposal::command)
                        .or_else(|| {
                            self.plan
                                .as_ref()
                                .map(Plan::task)?
                                .focus()
                                .map(|s| s.command.as_str())
                        })
                        .context("provide a command")?,
                    _ => args,
                };
                self.ai.ask(shell, kind, request, context).await?
            };
            match result {
                Reply::Answer => Ok(()),
                Reply::Proposal(command) => {
                    heading("Proposed command · Ctrl+X stage · /cancel dismiss")?;
                    crate::panel::review(&command)?;
                    if std::env::var_os("NO_COLOR").is_some() {
                        line(&command)?;
                    } else {
                        crate::terminal::emit(&format!(
                            "\x1b[38;5;150m  {}\x1b[0m\r\n",
                            crate::panel::safe(&command)
                        ))?;
                    }
                    self.ai.metrics.review = Some("command");
                    self.proposal = Some(Proposal::new(command, target));
                    Ok(())
                }
                Reply::Patch(patch) => {
                    crate::assistant::render_patch(&patch)?;
                    self.ai.metrics.review = Some("patch");
                    self.patch = Some(patch);
                    Ok(())
                }
                Reply::Plan(steps) => {
                    if kind == "/adapt" {
                        self.task()?.revise(steps).map_err(anyhow::Error::msg)?
                    } else {
                        self.plan = Some(Plan::new(
                            Task::new(args, steps).map_err(anyhow::Error::msg)?,
                        ))
                    }
                    self.ai.metrics.review = Some("plan");
                    self.show()
                }
            }
        }
    }
}
