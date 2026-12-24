//! Animate only the empty row immediately below an inference heading. The
//! first visible token takes exclusive ownership of that row. No detached
//! writer may tick after cancellation, failure or a return to Brush.
use crate::{markdown::Markdown, provider, settings::Endpoint, terminal};
use anyhow::Result;
use bd_ui::toolkit::Spinner;
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};

const CLEAR: &str = "\r\x1b[2K\x1b[?25h";

#[derive(Clone, Copy, PartialEq)]
enum State {
    Waiting,
    Visible,
    Streaming,
}

struct Progress<'a> {
    state: Cell<State>,
    thinking: Cell<bool>,
    markdown: RefCell<Markdown>,
    spinner: Spinner,
    color: bool,
    write: &'a dyn Fn(&str) -> std::io::Result<()>,
}

impl<'a> Progress<'a> {
    fn new(write: &'a dyn Fn(&str) -> std::io::Result<()>) -> Self {
        Self {
            state: Cell::new(State::Waiting),
            thinking: Cell::new(false),
            markdown: RefCell::new(Markdown::default()),
            spinner: match std::env::var("WEFT_SPINNER").as_deref() {
                Ok("static") => Spinner::Still,
                _ if std::env::var("TERM").as_deref() == Ok("dumb") => Spinner::Still,
                Ok("ascii") => Spinner::Ascii,
                _ => Spinner::Dots,
            },
            color: std::env::var_os("NO_COLOR").is_none(),
            write,
        }
    }

    fn publish(&self, piece: &str) {
        if self.state.get() != State::Streaming
            && weft::context::clean_text(piece, None).0.trim().is_empty()
        {
            return;
        }
        let rendered = self.markdown.borrow_mut().feed(piece);
        if rendered.is_empty() {
            return;
        }
        self.retire();
        let _ = (self.write)(&rendered);
    }

    fn flush_markdown(&self) {
        let tail = self.markdown.borrow_mut().finish();
        if !tail.is_empty() {
            self.retire();
            let _ = (self.write)(&tail);
        }
    }

    fn tick(&self, stage: &str, elapsed: Duration) -> std::io::Result<()> {
        if self.state.get() != State::Streaming {
            self.state.set(State::Visible);
            let stage = if self.thinking.get() {
                "Thinking"
            } else {
                stage
            };
            (self.write)(&frame(
                stage,
                elapsed,
                terminal::cols(),
                self.spinner,
                self.color,
            ))?;
        }
        Ok(())
    }

    // Keep the timer in the request future. Fast replies never paint and
    // static mode wakes only for the elapsed seconds after the first frame.
    async fn run<T>(
        &self,
        deadline: Duration,
        stage: &str,
        work: impl Future<Output = Result<T>>,
    ) -> Result<T> {
        let request = tokio::time::timeout(deadline, work);
        tokio::pin!(request);
        let start = Instant::now();
        let period = if self.spinner == Spinner::Still {
            1000
        } else {
            100
        };
        let mut ticks = tokio::time::interval_at(
            tokio::time::Instant::now() + Duration::from_millis(150),
            Duration::from_millis(period),
        );
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                biased;
                result = &mut request => return result?,
                _ = ticks.tick(), if self.state.get() != State::Streaming => {
                    self.tick(stage, start.elapsed())?;
                }
            }
        }
    }

    fn retire(&self) {
        if self.state.replace(State::Streaming) == State::Visible {
            let _ = (self.write)(CLEAR);
        }
    }
}

impl Drop for Progress<'_> {
    fn drop(&mut self) {
        self.flush_markdown();
        self.retire();
    }
}

fn frame(stage: &str, elapsed: Duration, cols: usize, spinner: Spinner, color: bool) -> String {
    let glyph = spinner.frame((elapsed.as_millis() / 100) as usize);
    let separator = if spinner == Spinner::Dots { "·" } else { "-" };
    // The host supplies fixed ASCII stage names. Keep a meaningful phase
    // when space gets tight and leave the pending-wrap cell untouched.
    let full = format!("{glyph}  {stage} {separator} {}s", elapsed.as_secs());
    let label = if full.chars().count() < cols {
        full
    } else if stage.len() < cols {
        stage.to_string()
    } else if cols > 1 {
        glyph.to_string()
    } else {
        String::new()
    };
    let ink = if color { "\x1b[38;5;215m" } else { "" };
    format!("\r\x1b[?2026h\x1b[?25l{ink}{label}\x1b[0m\x1b[K\x1b[?2026l")
}

pub async fn chat(
    endpoint: &Endpoint,
    packet: &weft::context::Packet,
    stage: &'static str,
    prose: bool,
    mut trace: Option<&mut crate::trace::Call>,
    reasoning_bytes: &mut usize,
) -> Result<String> {
    let result = stream(endpoint, packet, stage, prose, &mut trace, reasoning_bytes).await;
    if let Some(call) = trace {
        call.finish(&result);
    }
    result
}

pub async fn chat_external(
    endpoint: &Endpoint,
    packet: &weft::context::ExternalPacket,
    stage: &'static str,
    prose: bool,
    mut trace: Option<&mut crate::trace::Call>,
    reasoning_bytes: &mut usize,
) -> Result<String> {
    let result = stream_external(endpoint, packet, stage, prose, &mut trace, reasoning_bytes).await;
    if let Some(call) = trace {
        call.finish(&result);
    }
    result
}

pub async fn chat_tools(
    endpoint: &Endpoint,
    packet: &weft::context::Packet,
    stage: &'static str,
    prose: bool,
    mut trace: Option<&mut crate::trace::Call>,
    reasoning_bytes: &mut usize,
) -> Result<provider::TurnOutput> {
    let result = stream_tools(endpoint, packet, stage, prose, &mut trace, reasoning_bytes).await;
    if let Some(call) = trace {
        match &result {
            Ok(turn) => call.finish(&Ok(turn.text.clone())),
            Err(err) => call.finish_err(err),
        }
    }
    result
}

async fn stream_tools(
    endpoint: &Endpoint,
    packet: &weft::context::Packet,
    stage: &'static str,
    prose: bool,
    trace: &mut Option<&mut crate::trace::Call>,
    reasoning_bytes: &mut usize,
) -> Result<provider::TurnOutput> {
    let progress = Progress::new(&terminal::emit);
    let work = provider::chat_tools(endpoint, packet, |chunk| match chunk {
        provider::Chunk::Reasoning(piece) => {
            *reasoning_bytes += piece.len();
            progress.thinking.set(true);
            if let Some(call) = trace {
                call.reasoning(piece);
            }
        }
        provider::Chunk::Content(piece) => {
            if let Some(call) = trace {
                call.piece(piece);
            }
            if !piece.trim().is_empty() {
                progress.thinking.set(false);
            }
            if prose {
                progress.publish(piece);
            }
        }
    });
    progress.run(endpoint.deadline, stage, work).await
}

async fn stream(
    endpoint: &Endpoint,
    packet: &weft::context::Packet,
    stage: &'static str,
    prose: bool,
    trace: &mut Option<&mut crate::trace::Call>,
    reasoning_bytes: &mut usize,
) -> Result<String> {
    let progress = Progress::new(&terminal::emit);
    let work = provider::chat(endpoint, packet, |chunk| match chunk {
        provider::Chunk::Reasoning(piece) => {
            *reasoning_bytes += piece.len();
            progress.thinking.set(true);
            if let Some(call) = trace {
                call.reasoning(piece);
            }
        }
        provider::Chunk::Content(piece) => {
            if let Some(call) = trace {
                call.piece(piece);
            }
            if !piece.trim().is_empty() {
                progress.thinking.set(false);
            }
            if prose {
                progress.publish(piece);
            }
        }
    });
    progress.run(endpoint.deadline, stage, work).await
}

async fn stream_external(
    endpoint: &Endpoint,
    packet: &weft::context::ExternalPacket,
    stage: &'static str,
    prose: bool,
    trace: &mut Option<&mut crate::trace::Call>,
    reasoning_bytes: &mut usize,
) -> Result<String> {
    let progress = Progress::new(&terminal::emit);
    let work = provider::chat_external(endpoint, packet, |chunk| match chunk {
        provider::Chunk::Reasoning(piece) => {
            *reasoning_bytes += piece.len();
            progress.thinking.set(true);
            if let Some(call) = trace {
                call.reasoning(piece);
            }
        }
        provider::Chunk::Content(piece) => {
            if let Some(call) = trace {
                call.piece(piece);
            }
            if !piece.trim().is_empty() {
                progress.thinking.set(false);
            }
            if prose {
                progress.publish(piece);
            }
        }
    });
    progress.run(endpoint.deadline, stage, work).await
}

#[test]
fn frames_rotate_and_show_elapsed_time_without_scrolling() {
    let frame = |stage, elapsed, width| frame(stage, elapsed, width, Spinner::Dots, true);
    let early = frame("Planning", Duration::from_millis(100), 80);
    let next = frame("Planning", Duration::from_millis(200), 80);
    assert_ne!(early, next);
    assert!(!early.contains('\n'));
    assert!(frame("Planning", Duration::from_secs(6), 80).contains("Planning · 6s"));
    assert!(!frame("Planning", Duration::from_secs(6), 6).contains("Planning"));
}

#[test]
fn streaming_takes_the_row_once_and_never_gets_erased() {
    let capture = std::cell::RefCell::new(String::new());
    let write = |s: &str| {
        capture.borrow_mut().push_str(s);
        Ok(())
    };
    {
        let p = Progress::new(&write);
        p.tick("Planning", Duration::from_millis(100)).unwrap();
        p.thinking.set(true);
        p.publish("\n");
        p.tick("Planning", Duration::from_millis(200)).unwrap();
        p.publish("one");
        p.tick("Planning", Duration::from_millis(300)).unwrap();
        p.publish(" two");
    }
    let text = capture.into_inner();
    assert_eq!(text.matches(CLEAR).count(), 1);
    assert!(text.contains("Thinking"));
    assert!(text.ends_with(&format!("{CLEAR}one two")));
    assert_eq!(text.matches("\x1b[?2026h").count(), 2);
}

#[test]
fn dropped_request_restores_the_cursor_even_before_a_token() {
    let capture = std::cell::RefCell::new(String::new());
    let write = |s: &str| {
        capture.borrow_mut().push_str(s);
        Ok(())
    };
    {
        let p = Progress::new(&write);
        p.thinking.set(true);
        p.tick("Planning", Duration::from_millis(100)).unwrap();
    }
    assert!(capture.into_inner().ends_with(CLEAR));
}

#[test]
fn reduced_motion_preserves_text_without_color_or_rotation() {
    let draw = |ms, width| {
        frame(
            "Planning",
            Duration::from_millis(ms),
            width,
            Spinner::Still,
            false,
        )
    };
    assert_eq!(draw(150, 80), draw(950, 80));
    assert!(draw(1100, 80).contains("*  Planning - 1s"));
    assert!(!draw(150, 80).contains("38;5"));
    assert!(draw(150, 9).contains("Planning"));
    assert!(!draw(150, 1).contains('*'));
}
