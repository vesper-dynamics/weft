//! Command telemetry (signal decoding, duration formatting, opt-in OSC 9
//! long-job alerts) and optional built-in Weft prompt.
use bd_ui::Theme;
use std::path::Path;

/// Human-readable names for common signal exit statuses.
pub(super) fn signal_name(status: u8) -> Option<&'static str> {
    match status.checked_sub(128)? {
        1 => Some("SIGHUP"),
        2 => Some("SIGINT"),
        3 => Some("SIGQUIT"),
        4 => Some("SIGILL"),
        6 => Some("SIGABRT"),
        8 => Some("SIGFPE"),
        9 => Some("SIGKILL"),
        10 => Some("SIGUSR1"),
        11 => Some("SIGSEGV"),
        12 => Some("SIGUSR2"),
        13 => Some("SIGPIPE"),
        14 => Some("SIGALRM"),
        15 => Some("SIGTERM"),
        _ => None,
    }
}

/// Format an elapsed command duration compactly.
pub(super) fn format_duration(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        format!("{:.1}s", ms as f64 / 1000.0)
    } else if ms < 3_600_000 {
        let secs = ms / 1000;
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        let mins = ms / 60_000;
        format!("{}h {:02}m", mins / 60, mins % 60)
    }
}

/// Build an opt-in OSC 9 desktop notification for a long-running command.
/// Only the sanitized first program word, exit status and duration are sent.
pub(super) fn notify_sequence(command: &str, status: u8, elapsed_ms: u64) -> String {
    let prog = command
        .split_whitespace()
        .next()
        .filter(|name| {
            name.len() <= 32
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_+.-".contains(&b))
        })
        .unwrap_or("command");
    let dur = format_duration(elapsed_ms);
    let outcome = match signal_name(status) {
        Some(sig) => format!("{sig} ({status})"),
        None => format!("exit {status}"),
    };
    format!("\x1b]9;weft: {prog} finished ({outcome}, {dur})\x07")
}

/// Label conventional signal exit statuses except for ordinary Ctrl+C.
pub(super) fn telemetry_notice(status: u8, elapsed_ms: u64) -> Option<String> {
    if let Some(sig) = signal_name(status)
        && status != 130
    {
        return Some(format!(
            "exit {status} ({sig}) · {}",
            format_duration(elapsed_ms)
        ));
    }
    None
}

/// Native Weft prompt reading cwd and `.git/HEAD` directly
/// from disk with zero child process forks.
pub(super) fn render(cwd: &Path, status: u8, elapsed_ms: u64, jobs: usize, theme: Theme) -> String {
    let home = std::env::var("HOME").ok();
    let dir = crate::panel::safe(&compact_cwd(cwd, home.as_deref())).replace(['\r', '\n'], " ");
    let branch = crate::git::head_label(cwd).map(|s| crate::panel::safe(&s));
    let plain = theme == Theme::Mono || std::env::var_os("NO_COLOR").is_some();
    let (c_dir, c_git, c_ok, c_err, c_dim) = if plain {
        ("", "", "", "", "")
    } else {
        match theme {
            Theme::Vesper => (
                "\x1b[1;38;5;110m",
                "\x1b[38;5;183m",
                "\x1b[38;5;116m",
                "\x1b[1;38;5;203m",
                "\x1b[2;38;5;245m",
            ),
            Theme::Aurora => (
                "\x1b[1;38;5;115m",
                "\x1b[38;5;157m",
                "\x1b[38;5;115m",
                "\x1b[1;38;5;210m",
                "\x1b[2;38;5;245m",
            ),
            Theme::Ember => (
                "\x1b[1;38;5;215m",
                "\x1b[38;5;186m",
                "\x1b[38;5;215m",
                "\x1b[1;38;5;203m",
                "\x1b[2;38;5;245m",
            ),
            Theme::Matrix => (
                "\x1b[1;38;5;46m",
                "\x1b[38;5;83m",
                "\x1b[38;5;46m",
                "\x1b[1;38;5;222m",
                "\x1b[2;38;5;28m",
            ),
            Theme::Mono => ("", "", "", "", ""),
            other => {
                let cue = |role| crate::theme_ansi::cue(other, role);
                (
                    cue(bd_ui::Role::Accent),
                    cue(bd_ui::Role::Keyword),
                    cue(bd_ui::Role::Success),
                    cue(bd_ui::Role::Error),
                    cue(bd_ui::Role::Muted),
                )
            }
        }
    };
    let reset = if plain { "" } else { "\x1b[0m" };
    let mut out = format!("{c_dir}{dir}{reset}");
    if let Some(head) = branch {
        out.push_str(&format!(" {c_git}⎇ {head}{reset}"));
    }
    if jobs > 0 {
        out.push_str(&format!(" {c_dim}✦{jobs}{reset}"));
    }
    if elapsed_ms >= 1_000 {
        out.push_str(&format!(" {c_dim}{}{reset}", format_duration(elapsed_ms)));
    }
    if status != 0 {
        let label = signal_name(status)
            .map(|s| format!("✗ {s}"))
            .unwrap_or_else(|| format!("✗ {status}"));
        out.push_str(&format!(" {c_err}{label}{reset}"));
    }
    let glyph_color = if status == 0 { c_ok } else { c_err };
    out.push_str(&format!(" {glyph_color}❯{reset} "));
    out
}

fn compact_cwd(cwd: &Path, home: Option<&str>) -> String {
    let raw = cwd.to_string_lossy();
    let display = if let Some(h) = home
        && let Some(rest) = raw.strip_prefix(h)
        && (rest.is_empty() || rest.starts_with('/'))
    {
        format!("~{rest}")
    } else {
        raw.into_owned()
    };
    let parts: Vec<&str> = display.split('/').collect();
    if parts.len() <= 4 {
        return display;
    }
    let mut compact = Vec::with_capacity(parts.len());
    for (i, part) in parts.iter().enumerate() {
        if i == 0 || i + 2 >= parts.len() || part.len() <= 1 {
            compact.push(*part);
        } else {
            let take = part.chars().next().map_or(0, char::len_utf8);
            compact.push(&part[..take]);
        }
    }
    compact.join("/")
}

#[test]
fn telemetry_and_native_prompt_format_cleanly() {
    assert_eq!(signal_name(137), Some("SIGKILL"));
    assert_eq!(signal_name(139), Some("SIGSEGV"));
    assert_eq!(signal_name(0), None);
    assert_eq!(format_duration(450), "450ms");
    assert_eq!(format_duration(3_250), "3.2s");
    assert_eq!(format_duration(125_000), "2m 05s");
    assert_eq!(
        compact_cwd(Path::new("/home/u/src/org/proj/sub"), Some("/home/u")),
        "~/s/o/proj/sub"
    );
    let note = notify_sequence("cargo test --secret=abc", 137, 15_000);
    assert!(note.contains("weft: cargo finished (SIGKILL (137), 15.0s)"));
    assert!(!note.contains("secret"));
    assert!(!notify_sequence("KEY=private build", 0, 5000).contains("private"));
    let safe = render(Path::new("/a\x1b[2J\nline"), 0, 0, 0, Theme::Mono);
    assert!(!safe.contains(['\x1b', '\r', '\n']));
    let prompt = render(Path::new("/tmp"), 139, 2_500, 1, Theme::Mono);
    assert!(
        prompt.contains("/tmp")
            && prompt.contains("✦1")
            && prompt.contains("2.5s")
            && prompt.contains("SIGSEGV")
    );
}
