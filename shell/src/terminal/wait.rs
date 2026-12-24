//! Wait for input or a terminal resize without reading ahead. Readiness is
//! only a wakeup. The synchronous decoder remains the sole stdin consumer.
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    io::{self, Read, Write},
    os::unix::net::UnixStream,
};
use tokio::signal::unix::{SignalKind, signal};

pub(crate) struct Wake(Option<Resize>);

struct Resize {
    resize: UnixStream,
    watcher: tokio::task::JoinHandle<()>,
}

impl Drop for Resize {
    fn drop(&mut self) {
        self.watcher.abort();
    }
}

impl Resize {
    fn new() -> io::Result<Self> {
        // A dedicated descriptor wakes poll without changing O_NONBLOCK on
        // the terminal inherited by foreground programs. Coalesce bursts.
        let (resize, mut notify) = UnixStream::pair()?;
        notify.set_nonblocking(true)?;
        resize.set_nonblocking(true)?;
        let mut changes = signal(SignalKind::window_change())?;
        let watcher = tokio::spawn(async move {
            while changes.recv().await.is_some() {
                if let Err(e) = notify.write_all(&[1])
                    && e.kind() != io::ErrorKind::WouldBlock
                {
                    break;
                }
            }
        });
        Ok(Self { resize, watcher })
    }

    fn drain(&mut self) -> bool {
        let mut buf = [0; 512];
        loop {
            match self.resize.read(&mut buf) {
                Ok(0) => return false,
                Ok(_) => continue,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return e.kind() == io::ErrorKind::WouldBlock,
            }
        }
    }
}

impl Wake {
    pub fn new() -> Self {
        // The editor also checks geometry on idle ticks. Keep that path
        // available if a resize watcher cannot be created or goes away.
        Self(Resize::new().ok())
    }

    pub async fn input(&mut self) -> io::Result<bool> {
        // Let the outer shutdown handler run even during sustained input.
        tokio::task::yield_now().await;
        self.wait(&io::stdin())
    }

    fn wait(&mut self, stdin: &impl std::os::fd::AsFd) -> io::Result<bool> {
        let mut input = PollFd::new(stdin, PollFlags::IN);
        let mut both;
        let fds = if let Some(watcher) = &self.0 {
            both = [input, PollFd::new(&watcher.resize, PollFlags::IN)];
            &mut both[..]
        } else {
            std::slice::from_mut(&mut input)
        };
        let idle = Timespec {
            tv_sec: 0,
            tv_nsec: 120_000_000,
        };
        match poll(fds, Some(&idle)) {
            Err(rustix::io::Errno::INTR) => return Ok(false),
            result => {
                result?;
            }
        }
        let input_ready = !fds[0].revents().is_empty();
        if let Some(fd) = fds.get(1)
            && !fd.revents().is_empty()
        {
            // A hung-up descriptor remains ready forever. Retire it so
            // the next wait sleeps and stdin remains the sole input source.
            if fd.revents() != PollFlags::IN || !self.0.as_mut().is_some_and(Resize::drain) {
                self.0 = None;
            }
            return Ok(false);
        }
        Ok(input_ready)
    }
}

#[tokio::test]
async fn closed_resize_watcher_falls_back_to_stdin() {
    let (resize, notify) = UnixStream::pair().unwrap();
    let watcher = tokio::spawn(std::future::pending());
    let mut wake = Wake(Some(Resize { resize, watcher }));
    // Parallel process tests can briefly inherit this fd between fork and
    // exec. Shut down the socket itself so EOF precedes the first poll.
    notify.shutdown(std::net::Shutdown::Both).unwrap();
    drop(notify);
    let file = tempfile::tempfile().unwrap();
    assert!(!wake.wait(&file).unwrap());
    assert!(wake.0.is_none());
    assert!(wake.wait(&file).unwrap());
}

/// Encode the filesystem bytes directly, including non-UTF-8 path names.
pub(crate) fn directory(host: &str, cwd: &std::path::Path) -> String {
    use std::{fmt::Write, os::unix::ffi::OsStrExt};
    let host = if host
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
    {
        host
    } else {
        ""
    };
    let mut marker = format!("\x1b]7;file://{host}");
    for &b in cwd.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            marker.push(b.into());
        } else {
            let _ = write!(marker, "%{b:02X}");
        }
    }
    marker.push('\x07');
    marker
}

#[test]
fn cwd_is_a_single_terminal_string() {
    let cwd = std::path::Path::new("/test file/é%#\x07\x1b");
    assert_eq!(
        directory("host-1", cwd),
        "\x1b]7;file://host-1/test%20file/%C3%A9%25%23%07%1B\x07"
    );
    assert!(!directory("bad\x07host", cwd).contains("bad"));
}
