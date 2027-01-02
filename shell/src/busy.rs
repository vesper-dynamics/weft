//! The editor owns the terminal throughout an investigation. Preserve typed
//! text for the next prompt, but never replay key bindings or submit a line.
//! During an in-place edit the original draft has priority over typeahead.
use crate::terminal::{self, Key};
use anyhow::{Result, bail};
use bd_editor::Draft;
use std::time::Duration;

#[derive(Default)]
pub struct Pending {
    text: String,
    overflow: bool,
    complete: bool,
}

impl Pending {
    fn collect(&mut self, key: Key) -> Result<()> {
        match key {
            Key::Control(3) => {
                self.text.clear();
                bail!("cancelled");
            }
            // Keep one line. Concatenating two lines across an ignored Enter
            // could quietly turn a harmless argument into a different one.
            _ if self.complete => {}
            Key::Control(13 | 10) => self.complete = true,
            Key::Control(8 | 127) => {
                self.text.pop();
            }
            Key::Control(21) => self.text.clear(),
            Key::Text(s) | Key::Paste(s) if self.text.len() + s.len() <= 65536 => {
                self.text.push_str(&s)
            }
            Key::Text(_) | Key::Paste(_) | Key::Overflow => self.overflow = true,
            // Enter, stage and completion are actions. None may be deferred.
            _ => {}
        }
        Ok(())
    }

    pub fn restore(self, next: &mut Draft) {
        if self.overflow {
            next.hint = "Typeahead rejected · 64 KiB limit".into();
        } else if !self.text.is_empty() {
            next.insert(&self.text);
            if !next.text().is_empty() {
                next.hint = "Typed during request · review before Enter".into();
            }
        }
    }
}

/// Dropping the future closes the socket or kills the inspection subprocess.
/// No detached callback can change the next prompt after Ctrl+C.
pub async fn wait(work: impl Future<Output = Result<()>>, input: &mut Pending) -> Result<()> {
    let timed = tokio::time::timeout(Duration::from_secs(310), work);
    tokio::pin!(timed);
    loop {
        tokio::select! {
            answer = &mut timed => return answer?,
            _ = tokio::time::sleep(Duration::from_millis(25)) => {
                // Drain bursts together. A per-key delay could swallow the
                // beginning of a command and leave a runnable suffix behind.
                for _ in 0..4096 {
                    if !terminal::ready(Duration::ZERO)? { break; }
                    input.collect(terminal::key().await?)?;
                }
            }
        }
    }
}

#[test]
fn buffered_keys_only_restore_literal_text() {
    let mut input = Pending::default();
    for k in [
        Key::Text("echo test".into()),
        Key::Control(24),
        Key::Control(13),
        Key::Text("extra".into()),
    ] {
        input.collect(k).unwrap();
    }
    let mut draft = Draft::default();
    input.restore(&mut draft);
    assert_eq!(draft.text(), "echo test");
    let mut input = Pending::default();
    input.collect(Key::Text("discard me".into())).unwrap();
    assert!(input.collect(Key::Control(3)).is_err());
    assert!(input.text.is_empty());
}
