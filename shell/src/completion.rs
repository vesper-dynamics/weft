//! Brush resolves candidates. Only the draft owns insertion and cycling.
use brush_core::{
    ShellExtensions,
    escape::{QuoteMode, quote_if_needed},
};
use brush_interactive::ShellRef;
mod controls;
mod providers;
mod sources;
use bd_editor::{Candidate, Draft, Menu};

pub async fn complete(
    shell: &ShellRef<impl ShellExtensions>,
    d: &Draft,
    control: &crate::control::Control,
) -> Option<Menu> {
    if let Some(result) = controls::complete(shell, d, control).await {
        return result;
    }
    let mut shell = shell.lock().await;
    if let Some(menu) = providers::contextual(&shell, d) {
        return Some(menu);
    }
    let c = shell.complete(d.text(), d.cursor()).await.ok()?;
    let start = c.insertion_index;
    let end = start.checked_add(c.delete_count)?;
    d.text().get(start..end)?;
    let mut items = Vec::new();
    for raw in c.candidates.into_iter().take(512) {
        let (description, directory) = if c.options.treat_as_filenames {
            providers::describe_path(&filename(&shell, &raw))
        } else {
            ("shell completion".into(), false)
        };
        let mut candidate = if c.options.treat_as_filenames && !c.options.no_autoquote_filenames {
            quote_if_needed(&raw, QuoteMode::BackslashEscape).into_owned()
        } else {
            raw
        };
        if directory {
            if !candidate.ends_with('/') {
                candidate.push('/')
            }
        } else if !c.options.no_trailing_space_at_end_of_line && end == d.text().len() {
            candidate.push(' ');
        }
        items.push(Candidate::new(candidate, description));
    }
    Menu::offer(d, start..end, items).or_else(|| providers::fuzzy_files(&shell, d))
}

fn filename(shell: &brush_core::Shell<impl ShellExtensions>, raw: &str) -> std::path::PathBuf {
    if let Some(relative) = raw.strip_prefix("~/")
        && let Some(home) = shell.env_str("HOME")
    {
        return std::path::Path::new(home.as_ref()).join(relative);
    }
    shell.working_dir().join(raw)
}
