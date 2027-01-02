//! Only this module manipulates terminal modes. Lease lifetime ends *before*
//! returning a command to Brush. Read one key at a time so the next program
//! never loses input to an editor-side read-ahead buffer.

pub(crate) mod shutdown;
mod wait;
use bd_terminal::read_byte;
pub use bd_terminal::{Lease, emit, ready, size};
use std::{io, time::Duration};
pub(crate) use wait::{Wake, directory};

pub use bd_editor::Key;

/// Longest gap within one escape sequence.
const ESCAPE: Duration = Duration::from_millis(40);

pub enum Event {
    Key(Key),
    Click { column: usize, row: usize },
    Position { column: usize, row: usize },
    Ignore,
}

pub async fn key() -> io::Result<Key> {
    Ok(match event().await? {
        Event::Key(k) => k,
        _ => Key::Ignore,
    })
}

pub async fn event() -> io::Result<Event> {
    let first = read_byte()?;
    if first == 27 {
        return escape().await;
    }
    literal(first).map(Event::Key)
}

fn literal(first: u8) -> io::Result<Key> {
    match first {
        0..=31 | 127 => Ok(Key::Control(first)),
        _ => {
            let width = match first {
                0..=127 => 1,
                194..=223 => 2,
                224..=239 => 3,
                240..=244 => 4,
                _ => return Ok(Key::Ignore),
            };
            let mut bytes = vec![first];
            while bytes.len() < width {
                if !ready(Duration::from_millis(100))? {
                    return Ok(Key::Ignore);
                }
                bytes.push(read_byte()?)
            }
            Ok(String::from_utf8(bytes)
                .map(Key::Text)
                .unwrap_or(Key::Ignore))
        }
    }
}

async fn escape() -> io::Result<Event> {
    if !ready(ESCAPE)? {
        return Ok(Event::Key(Key::Escape));
    }
    match read_byte()? {
        ch @ (b'a'..=b'z' | b' ' | b'.') => return Ok(Event::Key(Key::Alt(ch.into()))),
        13 | 10 => return Ok(Event::Key(Key::Control(10))),
        8 | 127 => return Ok(Event::Key(Key::Control(23))),
        b'[' | b'O' => {}
        intro @ (b']' | b'P' | b'X' | b'^' | b'_') => {
            return discard_control_string(intro == b']').await;
        }
        _ => return Ok(Event::Ignore),
    }
    let mut seq = Vec::new();
    while ready(ESCAPE)? {
        let b = read_byte()?;
        if seq.len() < 32 {
            seq.push(b)
        }
        if (0x40..=0x7e).contains(&b) {
            break;
        }
    }
    if seq.starts_with(b"<") || seq.ends_with(b"R") {
        return Ok(crate::pointer::decode(&seq).unwrap_or(Event::Ignore));
    }
    Ok(Event::Key(match seq.as_slice() {
        b"P" | b"11~" | b"1;1P" => Key::F1,
        b"Q" | b"12~" | b"1;1Q" => Key::F2,
        b"A" | b"1A" | b"1;1A" => Key::Up,
        b"B" | b"1B" | b"1;1B" => Key::Down,
        b"C" => Key::Right,
        b"D" => Key::Left,
        b"1;2A" => Key::ShiftUp,
        b"1;2B" => Key::ShiftDown,
        b"1;2C" => Key::ShiftRight,
        b"1;2D" => Key::ShiftLeft,
        b"1;5C" | b"1;3C" => Key::WordRight,
        b"1;5D" | b"1;3D" => Key::WordLeft,
        b"H" | b"1~" | b"7~" => Key::Control(1),
        b"F" | b"4~" | b"8~" => Key::Control(5),
        b"5~" => Key::PageUp,
        b"6~" => Key::PageDown,
        b"3;5~" => Key::CtrlDelete,
        b"3~" => Key::Delete,
        b"Z" => Key::BackTab,
        b"200~" => return paste().await.map(Event::Key),
        seq if seq.ends_with(b"u") => crate::keyboard::decode(seq).unwrap_or(Key::Ignore),
        _ => Key::Ignore,
    }))
}

// Unsolicited terminal control-string replies must not contribute draft
// text or Enter. Drain until ST (OSC also accepts BEL), even across idle
// input periods. No payload is retained; yield like bracketed paste so a
// missing terminator cannot prevent shutdown and terminal restoration.
async fn discard_control_string(osc: bool) -> io::Result<Event> {
    let mut escape = false;
    let mut burst = 0;
    loop {
        if burst == 1024 {
            tokio::task::yield_now().await;
            burst = 0;
        }
        while !ready(Duration::ZERO)? {
            tokio::time::sleep(Duration::from_millis(4)).await;
        }
        let b = read_byte()?;
        burst += 1;
        if (osc && b == 7) || (escape && b == b'\\') {
            return Ok(Event::Ignore);
        }
        escape = b == 27;
    }
}

// Drain even oversize pastes through the closing marker. Their trailing lines
// must never be reinterpreted as ordinary Enter keys.
async fn paste() -> io::Result<Key> {
    const END: &[u8] = b"\x1b[201~";
    const LIMIT: usize = 65536;
    let mut data = Vec::new();
    let mut matched = 0;
    let mut burst = 0;
    loop {
        // A missing closing marker must never turn a paste suffix into
        // keystrokes. Yield to the shutdown handler instead of timing out
        // into ordinary input, including after the size limit is exceeded.
        if burst == 1024 {
            tokio::task::yield_now().await;
            burst = 0;
        }
        while !ready(Duration::ZERO)? {
            tokio::time::sleep(Duration::from_millis(4)).await;
        }
        let b = read_byte()?;
        burst += 1;
        if data.len() <= LIMIT + END.len() {
            data.push(b)
        }
        matched = if END[matched] == b {
            matched + 1
        } else {
            usize::from(b == 27)
        };
        if matched == END.len() {
            break;
        }
    }
    if data.len() > LIMIT + END.len() {
        return Ok(Key::Overflow);
    }
    data.truncate(data.len() - END.len());
    Ok(match String::from_utf8(data) {
        Ok(s) => Key::Paste(s.replace("\r\n", "\n").replace('\r', "\n")),
        Err(_) => Key::Ignore,
    })
}
