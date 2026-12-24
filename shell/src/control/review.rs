//! Edit proposals and receipts share the same explicit staging boundary.
//! Only a later human Enter can return the resulting program to Brush.
use super::Control;
#[cfg(feature = "ai")]
use crate::assistant::Reply;
use crate::panel::{heading, line};
use anyhow::{Context, Result, ensure};
use bd_editor::Draft;
#[cfg(feature = "ai")]
use bd_editor::Proposal;
use brush_core::ShellExtensions;
use brush_interactive::ShellRef;

impl Control {
    /// Stage one offered replacement or the focused step. Neither path submits.
    pub fn stage(&mut self, d: &mut Draft) -> Result<()> {
        if let Some(proposal) = self.proposal.take() {
            return proposal.stage(d).map_err(anyhow::Error::msg);
        }
        ensure!(d.text().is_empty(), "clear the current draft first");
        self.plan.as_mut().context("no active plan")?.stage(d)
    }

    /// Keep the unselected draft local. Even the choice of a guide must not
    /// depend on private surrounding text. Parse only after reassembly.
    pub async fn revise_draft(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        draft: &Draft,
        instruction: &str,
    ) -> Result<()> {
        self.require_inference()?;
        #[cfg(not(feature = "ai"))]
        {
            let _ = (shell, draft, instruction);
            anyhow::bail!(
                "AI support is disabled in this standalone build (rebuild with --features ai)"
            )
        }
        #[cfg(feature = "ai")]
        {
            ensure!(
                !self.ai.profile.primary.external(),
                "drafts stay local · use /edit with explicit text"
            );
            ensure!(
                !instruction.trim().is_empty(),
                "provide an edit instruction"
            );
            self.proposal = None;
            let (kind, request) = match draft.selection() {
                Some(range) => (
                    "/selection",
                    serde_json::json!({"instruction":instruction,"selection":&draft.text()[range]}),
                ),
                None => (
                    "/edit",
                    serde_json::json!({"instruction":instruction,"original_command":draft.text()}),
                ),
            };
            if let Reply::Proposal(command) =
                self.ai.ask(shell, kind, &request.to_string(), None).await?
            {
                let offer = if kind == "/selection" {
                    let offer =
                        Proposal::for_selection(command, draft).context("missing selection")?;
                    let runtime = shell.lock().await;
                    crate::assistant::validate(&runtime, offer.command())?;
                    offer
                } else {
                    Proposal::new(command, draft)
                };
                heading("Proposed replacement · Ctrl+X stage")?;
                crate::panel::review(offer.command())?;
                crate::panel::diff(offer.before(), offer.after())?;
                if kind == "/selection" {
                    line(&format!("Full command  {}", offer.command()))?;
                }
                self.proposal = Some(offer);
            }
            Ok(())
        }
    }

    pub fn dismiss(&mut self) {
        if let Some(plan) = &mut self.plan {
            plan.dismiss();
        }
        self.proposal = None;
        #[cfg(feature = "ai")]
        {
            self.patch = None;
        }
    }

    pub fn submitted(&mut self, actual: &crate::editor::SubmittedLine, private: bool) {
        if let Some(plan) = &mut self.plan {
            plan.submitted(actual);
        }
        let text = actual.text().trim();
        if private {
            self.last_command = None;
        } else if !text.is_empty() && !actual.text().starts_with(char::is_whitespace) {
            self.last_command = Some((text.to_owned(), None));
        }
        self.proposal = None;
        #[cfg(feature = "ai")]
        {
            self.patch = None;
        }
    }

    pub fn returned(
        &mut self,
        code: u8,
        shell: &brush_core::Shell<impl ShellExtensions>,
    ) -> Result<()> {
        if let Some((_, status)) = &mut self.last_command
            && status.is_none()
        {
            *status = Some(code);
        }
        let Some(plan) = &mut self.plan else {
            return Ok(());
        };
        let Some(detail) = plan.returned(code, shell)? else {
            return Ok(());
        };
        let t = plan.task();
        let state = t.state();
        let suffix = detail
            .as_deref()
            .map_or(String::new(), |d| format!(" · {d}"));
        heading(&format!(
            "Step exit {code} · {} · execution #{}{suffix}",
            crate::task_ui::state(t),
            t.receipts().len()
        ))?;
        match state {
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
            _ => {
                if let Some(step) = t.focus() {
                    line(&format!(
                        "Next   {}   {}",
                        step.title,
                        step.command.replace('\n', " ↵ ")
                    ))?;
                }
            }
        }
        Ok(())
    }
}

/// A scripted reviewer supplies the entire expected change independently.
/// Reject unknown arguments before any write, including an omitted old state.
#[cfg(feature = "ai")]
pub(super) fn apply_exact(
    patch: crate::assistant::PendingPatch,
    cwd: &std::path::Path,
    args: &str,
) -> Result<String> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Approval {
        root: std::path::PathBuf,
        path: String,
        before: serde_json::Value,
        after: String,
    }

    let raw = args
        .strip_prefix("--exact ")
        .context("use /apply or /apply --exact JSON")?;
    let approval: Approval = serde_json::from_str(raw)?;
    ensure!(
        cwd.canonicalize()? == approval.root,
        "approval belongs to a different directory"
    );
    let before = match &approval.before {
        serde_json::Value::Null => None,
        serde_json::Value::String(text) => Some(text.as_str()),
        _ => anyhow::bail!("expected null or exact previous file contents"),
    };
    patch.apply_exact(cwd, &approval.path, before, &approval.after)
}
