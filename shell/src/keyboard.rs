//! Decode disambiguated CSI-u key presses. Reject release reports and
//! unsupported modifiers. A plain text event cannot contain control bytes.
use bd_editor::Key;

pub fn decode(seq: &[u8]) -> Option<Key> {
    let mut fields = std::str::from_utf8(seq.strip_suffix(b"u")?)
        .ok()?
        .split(';');
    let code = fields.next()?.split(':').next()?.parse::<u32>().ok()?;
    let mut state = fields.next().unwrap_or("1").split(':');
    let mods = state.next()?.parse::<u16>().ok()?.checked_sub(1)? & !192;
    if !matches!(state.next(), None | Some("1" | "2")) || state.next().is_some() {
        return None;
    }
    let c = char::from_u32(code)?;
    match (code, mods) {
        (57364, 0) => Some(Key::F1),
        (57354, 0) => Some(Key::PageUp),
        (57355, 0) => Some(Key::PageDown),
        (57349, 4) => Some(Key::CtrlDelete),
        (127, 4 | 2) => Some(Key::Control(23)),
        (57365, 0) => Some(Key::F2),
        (27, 0) => Some(Key::Escape),
        (9 | 13 | 127, 0) => Some(Key::Control(code as u8)),
        (9, 1) => Some(Key::BackTab),
        (13, 1 | 2) => Some(Key::Control(10)),
        (32, 4) => Some(Key::Control(0)),
        (_, 4) if c.is_ascii_alphabetic() => {
            Some(Key::Control(c.to_ascii_lowercase() as u8 - b'a' + 1))
        }
        (_, 2) if c.is_ascii_graphic() || c == ' ' => Some(Key::Alt(c)),
        (_, 0) if !c.is_control() && !(57344..=63743).contains(&code) => {
            Some(Key::Text(c.to_string()))
        }
        _ => None,
    }
}

#[test]
fn enhanced_keys_ignore_releases_and_private_codes() {
    for (seq, key) in [
        ("57364u", Key::F1),
        ("57354u", Key::PageUp),
        ("57355u", Key::PageDown),
        ("13;3u", Key::Control(10)),
        ("127;5u", Key::Control(23)),
        ("127;3u", Key::Control(23)),
        ("46;3u", Key::Alt('.')),
        ("57349;5u", Key::CtrlDelete),
    ] {
        assert_eq!(decode(seq.as_bytes()), Some(key));
    }
    assert_eq!(decode(b"103;5u"), Some(Key::Control(7)));
    assert_eq!(decode(b"13;2u"), Some(Key::Control(10)));
    assert_eq!(decode(b"13;1:3u"), None);
    assert_eq!(decode(b"57365u"), Some(Key::F2));
    assert_eq!(decode(b"57365;1:3u"), None);
    assert_eq!(decode(b"57399u"), None);
    assert_eq!(decode(b"13;0u"), None);
}
