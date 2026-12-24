//! Read only our visible tmux pane, once per interaction. No shell or history buffer.
use bd_ui::Panel;
use rustix::fs::{OFlags, fcntl_setfl};
use std::{
    env, fs,
    io::{self, Read},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

pub(super) fn capture(size: (u16, u16)) -> Option<(Panel, u16)> {
    let pane = env::var("TMUX_PANE").ok()?;
    if env::var_os("TMUX").is_none()
        || env::var_os("WEFT_OVERLAY").is_some()
        || pane.strip_prefix('%')?.parse::<u32>().ok()?.to_string() != pane[1..]
    {
        return None;
    }
    let tty = fs::read_link("/proc/self/fd/2").ok()?;
    if tty != fs::read_link("/proc/self/fd/0").ok()? {
        return None;
    }
    let tty = tty.to_str()?;
    let number = tty.strip_prefix("/dev/pts/")?;
    if number.parse::<u32>().ok()?.to_string() != number {
        return None;
    }

    // The tmux server checks ownership before executing either command.
    // -p writes to the client's pipe without touching the paste buffers.
    let check = format!("#{{==:#{{pane_tty}},{tty}}}");
    let read =
        format!("display-message -p -t {pane} \"#{{cursor_y}}\" ; capture-pane -epN -t {pane}");
    let mut client = Command::new("/usr/bin/tmux")
        .args(["-N", "if-shell", "-F", "-t", &pane, &check, &read])
        .current_dir("/")
        .env_clear()
        .env("TMUX", env::var_os("TMUX")?)
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let result = bounded(&mut client);
    if result.is_none() {
        let _ = client.kill();
        let _ = client.wait();
    }
    let text = result?;
    let (row, screen) = text.split_once('\n')?;
    let row = row.parse::<u16>().ok()?;
    Some((
        bd_ui::viewport::snapshot(screen, size)?,
        row.min(size.1 - 1),
    ))
}

fn bounded(client: &mut Child) -> Option<String> {
    let mut out = client.stdout.take()?;
    fcntl_setfl(&out, OFlags::NONBLOCK).ok()?;
    let deadline = Instant::now() + Duration::from_millis(80);
    let mut data = Vec::new();
    let mut buf = [0; 16384];
    while Instant::now() < deadline {
        match out.read(&mut buf) {
            Ok(0) => {
                if let Some(status) = client.try_wait().ok()? {
                    return status.success().then(|| String::from_utf8(data).ok())?;
                }
            }
            Ok(n) if data.len() + n <= 4 * 1024 * 1024 => {
                data.extend_from_slice(&buf[..n]);
                continue;
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
            _ => return None,
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    None
}
