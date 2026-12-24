//! Only the active control token is replaced. Filenames use Brush's file
//! generator directly, never programmable commands or the question suffix.
use super::{Candidate, Draft, Menu, ShellExtensions, ShellRef};
use bd_editor::matching::fuzzy_cost;
use brush_core::completion::{CompleteAction, Spec};

const PLAN: &[&str] = &[
    "show",
    "pause",
    "resume",
    "skip",
    "retry ",
    "constraint ",
    "finding ",
    "context",
    "diff",
    "undo",
    "cancel",
    "local ",
    "add ",
    "inspect",
];
const MODES: &[&str] = &["literal ", "regex ", "fuzzy ", "filter "];
const EDITOR: &[&str] = &[
    "mode emacs",
    "mode vi",
    "mode helix",
    "menu columns",
    "menu list",
    "menu ide",
    "menu description",
    "pairs on",
    "pairs off",
    "suggest on",
    "suggest off",
    "private on",
    "private off",
    "transient on",
    "transient off",
    "persist on",
    "persist off",
    "prompt native",
    "prompt shell",
    "notify off",
    "notify 10",
    "theme",
];

fn choices(verb: &str) -> &'static [&'static str] {
    match verb {
        "/editor" => EDITOR,
        "/configure" => &[
            "list", "use ", "add ", "remove ", "save ", "off", "on", "ui",
        ],
        "/worker" => &["test", "journal on", "journal off"],
        "/plan" => PLAN,
        "/find" | "/research" => MODES,
        "/verify" => &["dir ", "file "],
        "/status" => &["ui"],
        "/model" => &["pick", "list"],
        _ => &[],
    }
}

fn offer(d: &Draft, start: usize, items: impl IntoIterator<Item = Candidate>) -> Option<Menu> {
    let tail = &d.text()[d.cursor()..];
    let end = d.cursor() + tail.find(char::is_whitespace).unwrap_or(tail.len());
    let space = end < d.text().len();
    Menu::offer(
        d,
        start..end,
        items.into_iter().map(|mut item| {
            if space && item.text.ends_with(' ') {
                item.text.pop();
            }
            item
        }),
    )
}

/// Outer None leaves the entire line to Brush. A recognized control with
/// no matches returns Some(None) so it cannot run a shell completion hook.
pub(super) async fn complete(
    shell: &ShellRef<impl ShellExtensions>,
    d: &Draft,
    control: &crate::control::Control,
) -> Option<Option<Menu>> {
    let left = d.text().get(..d.cursor())?;
    if !left.starts_with('/') {
        return None;
    }
    let Some((verb, mut arg)) = left.split_once(' ') else {
        if left.len() < 2 {
            return None;
        }
        let menu = offer(
            d,
            0,
            crate::help::commands()
                .filter(|(s, _)| s.starts_with(left))
                .map(|(s, desc)| Candidate::new(format!("{s} "), desc)),
        );
        return menu.map(Some);
    };
    if !crate::help::commands().any(|(name, _)| name == verb) {
        return None;
    }
    if verb == "/help" {
        arg = arg.trim_start_matches('/');
        return Some(offer(
            d,
            d.cursor() - arg.len(),
            crate::help::subjects()
                .chain([("browse", "Browse help in a panel")])
                .filter(|(name, _)| arg.is_empty() || fuzzy_cost(arg, name).is_some())
                .map(|(name, desc)| Candidate::new(name, desc)),
        ));
    }
    if verb == "/configure"
        && let Some(("use" | "remove", part)) = arg.split_once(' ')
    {
        return Some(offer(
            d,
            d.cursor() - part.len(),
            control
                .providers()
                .filter(|s| part.is_empty() || fuzzy_cost(part, s).is_some())
                .map(|s| Candidate::new(s, "provider")),
        ));
    }
    if matches!(verb, "/inspect" | "/skills")
        || (matches!(verb, "/ask" | "/plan" | "/adapt" | "/edit") && arg.starts_with('@'))
    {
        let mut items: Vec<_> = weft::skills::ALL
            .iter()
            .filter(|s| verb != "/inspect" || crate::inspect::supports(s.id))
            .filter(|s| s.id.starts_with(arg.trim_start_matches('@')))
            .map(|s| {
                Candidate::new(
                    if arg.starts_with('@') {
                        format!("@{} ", s.id)
                    } else {
                        s.id.into()
                    },
                    s.summary,
                )
            })
            .collect();
        if verb == "/skills" && "browse".starts_with(arg) {
            items.push(Candidate::new("browse", "Read skill guides in a panel"));
        }
        return Some(offer(d, d.cursor() - arg.len(), items));
    }
    if verb == "/verify"
        && arg.starts_with('#')
        && let Some((_, rest)) = arg.split_once(' ')
    {
        arg = rest;
    }
    let options = choices(verb);
    if matches!(verb, "/find" | "/research" | "/verify")
        && let Some((mode, mut path)) = arg.split_once(' ')
        && options.iter().any(|v| v.trim_end() == mode)
    {
        if path.starts_with("--from=")
            && let Some((_, rest)) = path.split_once(' ')
        {
            path = rest;
        }
        return Some(files(shell, d, path, mode == "dir").await);
    }
    Some(offer(
        d,
        d.cursor() - arg.len(),
        options
            .iter()
            .filter(|s| s.starts_with(arg))
            .map(|s| Candidate::new(*s, "control")),
    ))
}

async fn files(
    shell: &ShellRef<impl ShellExtensions>,
    d: &Draft,
    path: &str,
    dir: bool,
) -> Option<Menu> {
    let start = d.cursor() - path.len();
    let token = path.strip_prefix(['\'', '"']).unwrap_or(path);
    // Control paths are literal. Do not let the generator expand variables,
    // glob metacharacters or command substitutions from a user's question.
    if (token == path && path.contains(' '))
        || token.contains(['$', '`', '*', '?', '[', '\'', '"', '\\'])
    {
        return None;
    }
    let mut shell = shell.lock().await;
    let spec = Spec {
        actions: vec![if dir {
            CompleteAction::Directory
        } else {
            CompleteAction::File
        }],
        ..Default::default()
    };
    let names = spec.generate(&mut *shell, token).await.ok()?;
    let items = names.into_iter().take(512).filter_map(|name| {
        let full = super::filename(&shell, &name);
        let folder = full.is_dir();
        let mut name = if name.starts_with("~/") {
            full.to_str()?.to_owned()
        } else {
            name
        };
        if folder && !name.ends_with('/') {
            name.push('/');
        }
        if name.contains(char::is_whitespace) || name.starts_with(['\'', '"']) {
            let quote = if !name.contains('\'') {
                "'"
            } else if !name.contains('"') {
                "\""
            } else {
                return None;
            };
            name = format!("{quote}{name}{quote}");
        }
        if !folder {
            name.push(' ');
        }
        Some(Candidate::new(
            name,
            if folder { "directory" } else { "file" },
        ))
    });
    offer(d, start, items)
}
