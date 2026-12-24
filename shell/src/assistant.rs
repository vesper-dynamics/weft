//! Shell host bridge for `bd-agent`. Implements `bd_agent::Host` over Brush,
//! terminal progress/Markdown streaming and read-only host observers without
//! exposing raw terminal leases or `SubmittedLine` to the agent crate.
mod observation;

use crate::{inspect, journal, panel, progress, research, terminal};
use anyhow::{Result, ensure};
use bd_agent::{BoxFuture, ChatOptions, Host, Metrics};
pub use bd_agent::{PendingPatch, Reply, adapt_request, preview_data};
use bd_provider::{TurnOutput, settings::Endpoint};
use brush_core::ShellExtensions;
use brush_interactive::ShellRef;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
use weft::{
    buffer::{Actor, Buffer},
    context::{ExternalPacket, Packet},
    evidence::Page,
    praxis::Task,
};

const MAX_DIFF_LINES: usize = 60;

/// Session assistant adapter backed by `bd_agent::Assistant`.
#[derive(Default)]
pub struct Assistant(pub bd_agent::Assistant);

impl std::ops::Deref for Assistant {
    type Target = bd_agent::Assistant;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for Assistant {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Assistant {
    pub async fn ask(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        kind: &str,
        request: &str,
        task: Option<&Task>,
    ) -> Result<Reply> {
        let host = ShellHost(shell);
        self.0.ask(&host, kind, request, task).await
    }

    pub async fn diagnose_missing(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        command: &str,
        exit: u8,
    ) -> Result<Reply> {
        self.0
            .diagnose_missing(&ShellHost(shell), command, exit)
            .await
    }

    pub async fn external(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        kind: &str,
        args: &str,
    ) -> Result<Reply> {
        let host = ShellHost(shell);
        self.0.external(&host, kind, args).await
    }

    pub async fn worker_command(
        &mut self,
        shell: &ShellRef<impl ShellExtensions>,
        args: &str,
    ) -> Result<()> {
        let host = ShellHost(shell);
        let endpoint = self.0.profile.worker.clone();
        self.0
            .worker
            .command(&host, args, endpoint.as_ref(), &mut self.0.metrics)
            .await
    }
}

/// Print a local `/plan context` preview to the shell terminal.
pub fn preview(endpoint: &Endpoint, task: &Task, request: &str) -> Result<()> {
    let (heading, body) = preview_data(endpoint, task, request)?;
    panel::heading(&heading)?;
    panel::line(&body)
}

/// Render a reviewed file patch diff with terminal colors (respecting `NO_COLOR`).
pub fn render_patch(patch: &PendingPatch) -> Result<()> {
    let kind = if patch.is_new_file() {
        "new file"
    } else {
        "edit"
    };
    panel::heading(&format!(
        "Proposed patch ({kind}) · {} · /apply to write · /cancel to dismiss",
        patch.display
    ))?;
    panel::line(&format!("Summary  {}", patch.summary))?;
    let no_color = std::env::var_os("NO_COLOR").is_some();
    let mut shown = 0usize;
    for row in patch.removed_lines() {
        if shown >= MAX_DIFF_LINES {
            return panel::line("… diff truncated");
        }
        emit_diff_line('-', 174, row, no_color)?;
        shown += 1;
    }
    for row in patch.added_lines() {
        if shown >= MAX_DIFF_LINES {
            return panel::line("… diff truncated");
        }
        emit_diff_line('+', 150, row, no_color)?;
        shown += 1;
    }
    Ok(())
}

fn emit_diff_line(sign: char, color: u8, text: &str, no_color: bool) -> Result<()> {
    let clean = panel::safe(text);
    if no_color {
        panel::line(&format!("{sign} {clean}"))
    } else {
        terminal::emit(&format!("\x1b[38;5;{color}m{sign} {clean}\x1b[0m\r\n"))?;
        Ok(())
    }
}

/// Validate a proposed command against draft rules, control verbs and Brush's parser.
pub fn validate(runtime: &brush_core::Shell<impl ShellExtensions>, command: &str) -> Result<()> {
    ensure!(
        !command.trim().is_empty() && command.len() <= 65536,
        "invalid command length"
    );
    ensure!(
        !crate::control::Control::is_control(command),
        "proposal conflicts with a Weft control"
    );
    Buffer::default()
        .replace(Actor::Assistant, 0, 0..0, command)
        .map_err(|_| anyhow::anyhow!("invalid draft characters"))?;
    ensure!(
        runtime.parse_string(command).is_ok(),
        "proposal rejected by Brush parser"
    );
    Ok(())
}

struct ShellHost<'a, SE: ShellExtensions>(&'a ShellRef<SE>);

impl<SE: ShellExtensions + Send + Sync> Host for ShellHost<'_, SE> {
    fn working_dir(&self) -> BoxFuture<'_, PathBuf> {
        Box::pin(async { self.0.lock().await.working_dir().to_owned() })
    }

    fn validate_command<'a>(&'a self, command: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let runtime = self.0.lock().await;
            validate(&runtime, command)
        })
    }

    fn inspector_ids(&self) -> &'static [&'static str] {
        inspect::SUPPORTED
    }

    fn inventory_sources(&self, question: &str) -> Vec<&'static str> {
        weft::skills::inventory(question)
    }

    fn diagnostic(&self, query: weft::skills::Diagnostic) -> Option<BoxFuture<'_, Result<Value>>> {
        Some(Box::pin(crate::measure::collect(query)))
    }

    fn inspect<'a>(&'a self, source: &'a str) -> BoxFuture<'a, Result<Value>> {
        Box::pin(inspect::observe(source))
    }

    fn inspect_for<'a>(
        &'a self,
        source: &'a str,
        question: &'a str,
    ) -> BoxFuture<'a, Result<Value>> {
        Box::pin(inspect::observe_for(source, Some(question)))
    }

    fn journal_headline(&self, report: &Value) -> String {
        journal::headline(report)
    }

    fn journal_focus(&self, report: &mut Value, chosen: Option<&BTreeSet<u64>>) {
        journal::focus(report, chosen);
    }

    fn scan_research<'a>(
        &'a self,
        cwd: &'a Path,
        query: &'a str,
        objective: &'a str,
    ) -> BoxFuture<'a, Result<Page>> {
        Box::pin(research::scan(cwd, query, objective))
    }

    fn local_ask<'a>(
        &'a self,
        question: &'a str,
        metrics: &'a mut Metrics,
    ) -> BoxFuture<'a, Result<Option<String>>> {
        Box::pin(observation::local_answer(question, metrics))
    }

    fn chat<'a>(
        &'a self,
        endpoint: &'a Endpoint,
        packet: &'a Packet,
        opts: ChatOptions<'a>,
    ) -> BoxFuture<'a, Result<String>> {
        Box::pin(progress::chat(
            endpoint,
            packet,
            opts.stage,
            opts.prose,
            opts.trace,
            opts.reasoning_bytes,
        ))
    }

    fn chat_external<'a>(
        &'a self,
        endpoint: &'a Endpoint,
        packet: &'a ExternalPacket,
        opts: ChatOptions<'a>,
    ) -> BoxFuture<'a, Result<String>> {
        Box::pin(progress::chat_external(
            endpoint,
            packet,
            opts.stage,
            opts.prose,
            opts.trace,
            opts.reasoning_bytes,
        ))
    }

    fn chat_tools<'a>(
        &'a self,
        endpoint: &'a Endpoint,
        packet: &'a Packet,
        opts: ChatOptions<'a>,
    ) -> BoxFuture<'a, Result<TurnOutput>> {
        Box::pin(progress::chat_tools(
            endpoint,
            packet,
            opts.stage,
            opts.prose,
            opts.trace,
            opts.reasoning_bytes,
        ))
    }

    fn answer(&self, text: &str) -> Result<()> {
        let mut markdown = crate::markdown::Markdown::default();
        let rendered = markdown.feed(text) + &markdown.finish();
        terminal::emit(&format!("{rendered}\r\n"))?;
        Ok(())
    }

    fn heading(&self, text: &str) -> Result<()> {
        panel::heading(text)
    }

    fn line(&self, text: &str) -> Result<()> {
        panel::line(text)
    }
}
