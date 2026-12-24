//! Cancellation of an interactive session with a live foreground child.
//! Brush retains normal job control, including every user-requested exit.
use rustix::{
    io::Errno,
    process::{
        Signal, WaitId, WaitIdOptions, WaitOptions, getpgrp, kill_process_group, waitid, waitpgid,
    },
    termios::{OptionalActions, Termios, tcgetattr, tcgetpgrp, tcsetattr},
};
use std::{io::stdin, time::Duration};
use tokio::time::{Instant, sleep};

pub(crate) struct Shutdown(Option<Termios>);

impl Shutdown {
    /// Snapshot the tty before the first prompt can enter raw mode.
    pub fn new() -> Self {
        Self(tcgetattr(stdin()).ok())
    }

    /// Run while the interactive future is parked, before its terminal guard
    /// gives the tty back to the invoking shell. Never resume cancelled input.
    pub async fn forward(&self, signal: Signal) {
        let Ok(group) = tcgetpgrp(stdin()) else {
            return;
        };
        // A foreground group can belong to an enclosing shell. Require a
        // waitable relationship, without consuming a pipeline member's status.
        // Never pass group 1 to kill(-pgid, ...), which would mean every process.
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
        if group.as_raw_pid() <= 1
            || group == getpgrp()
            || waitid(WaitId::Pgid(Some(group)), options).is_err()
            || tcgetpgrp(stdin()) != Ok(group)
            || kill_process_group(group, signal).is_err()
        {
            return;
        }

        // Reap only direct children in that group. A program may deliberately
        // ignore the signal. Bound the grace period and never escalate to KILL.
        let deadline = Instant::now() + Duration::from_millis(350);
        while Instant::now() < deadline {
            match waitpgid(group, WaitOptions::NOHANG) {
                Ok(Some(_)) | Err(Errno::INTR) => continue,
                Ok(None) => sleep(Duration::from_millis(5)).await,
                Err(_) => break,
            }
        }
        if let Some(saved) = &self.0
            && tcgetpgrp(stdin()) == Ok(group)
        {
            let _ = tcsetattr(stdin(), OptionalActions::Now, saved);
        }
    }
}
