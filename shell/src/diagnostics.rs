//! The --debug event has a closed schema of counters and built-in IDs.
//! Keep raw captures on a separate, explicitly enabled sink. The two files
//! share an operation sequence even for failed or cancelled requests.
#[cfg(feature = "ai")]
use crate::trace::Sink;
#[cfg(feature = "ai")]
pub use bd_agent::Metrics;
use serde_json::json;
use std::{
    fs::{File, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    time::Instant,
};

#[cfg(not(feature = "ai"))]
#[derive(Default)]
pub struct Metrics {
    pub guide: Option<&'static str>,
    pub guide_route: Option<&'static str>,
    pub inspection: bool,
    pub inventory_sources: usize,
    pub review: Option<&'static str>,
    pub answer_bytes: usize,
    pub primary_bytes: usize,
    pub sanitized_chars: usize,
    pub redacted_tokens: usize,
    pub primary_reasoning_bytes: usize,
    pub worker_reasoning_bytes: usize,
    pub output_limit: bool,
    /// Selected local procedure or general planner.
    pub plan_route: Option<&'static str>,
    /// A new planning request followed a reasoning-only cutoff.
    pub plan_retry: bool,
    /// Diagnostic choice ID or a fixed fallback category, never model text.
    pub interpretation: Option<&'static str>,
    pub dropped_receipts: usize,
    pub worker_route: Option<&'static str>,
    pub worker_bytes: usize,
    pub worker_accepted: usize,
    pub fallback: bool,
    pub followed: bool,
    pub scanned: Option<u64>,
    pub matches: u64,
    pub candidates: usize,
    pub complete: bool,
}

#[cfg(not(feature = "ai"))]
impl Metrics {
    pub fn scan(&mut self, page: &weft::evidence::Page) {
        self.scanned = Some(page.scanned);
        self.matches = page.matches;
        self.candidates = page.hits.len();
        self.complete = page.reached_end && page.skipped == 0;
    }
}

#[derive(Default)]
pub struct Diagnostics {
    file: Option<File>,
    count: usize,
    #[cfg(feature = "ai")]
    trace: Option<Sink>,
}

fn create(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

impl Diagnostics {
    pub fn open(&mut self, path: &Path) -> io::Result<()> {
        self.file = Some(create(path)?);
        Ok(())
    }

    #[cfg(feature = "ai")]
    pub fn open_trace(&mut self, path: &Path) -> io::Result<()> {
        self.trace = Some(Sink::new(create(path)?));
        Ok(())
    }

    #[cfg(not(feature = "ai"))]
    pub fn open_trace(&mut self, _path: &Path) -> io::Result<()> {
        Err(io::Error::other("standalone build without ai feature"))
    }

    pub fn tracing(&self) -> bool {
        #[cfg(feature = "ai")]
        {
            self.trace.is_some()
        }
        #[cfg(not(feature = "ai"))]
        {
            false
        }
    }

    pub fn record(&mut self, kind: &str, start: Instant, ok: bool, m: Metrics) {
        #[cfg(feature = "ai")]
        if self.file.is_none() && self.trace.is_none() {
            return;
        }
        #[cfg(not(feature = "ai"))]
        if self.file.is_none() {
            return;
        }
        // Log only a known verb, even if the caller passes a complete request.
        let Some((verb, _)) = crate::help::commands().find(|(key, _)| *key == kind) else {
            return;
        };
        self.count += 1;
        let event = json!({
            "sanitized_chars":m.sanitized_chars, "redacted_tokens":m.redacted_tokens,
            "review":m.review, "answer_bytes":m.answer_bytes,
            "inventory_sources":m.inventory_sources,
            "schema":1, "sequence":self.count, "operation":verb,
            "elapsed_ms":start.elapsed().as_millis(), "ok":ok,
            "guide":m.guide, "guide_route":m.guide_route, "inspection":m.inspection,
            "included_subject":m.followed,"primary_output_limit":m.output_limit,
            "interpretation":m.interpretation,"plan_route":m.plan_route,"plan_retry":m.plan_retry,
            "primary_reasoning_bytes":m.primary_reasoning_bytes,
            "worker_reasoning_bytes":m.worker_reasoning_bytes,
            "primary_request_bytes":m.primary_bytes, "receipts_omitted":m.dropped_receipts,
            "worker_request_bytes":m.worker_bytes,"worker_accepted":m.worker_accepted,
            "worker_fallback":m.fallback,"worker_route":m.worker_route,
            "search":m.scanned.map(|bytes|json!({"bytes":bytes, "matches":m.matches,
                "candidates":m.candidates, "complete_scan":m.complete})),
        });
        if let Some(file) = self.file.as_mut()
            && writeln!(file, "{event}").is_err()
        {
            self.file = None;
            let _ = crate::panel::line("Diagnostics stopped · write failure");
        }
        #[cfg(feature = "ai")]
        if let Some(trace) = self.trace.as_mut()
            && trace.record(&event, m.capture.as_ref()).is_err()
        {
            self.trace = None;
            let _ = crate::panel::line("Model trace stopped · write failure or 64 MiB limit");
        }
        if self.count >= 4096 {
            self.file = None;
            #[cfg(feature = "ai")]
            {
                self.trace = None;
            }
            let _ = crate::panel::line("Diagnostics stopped · 4096-event limit");
        }
    }
}
