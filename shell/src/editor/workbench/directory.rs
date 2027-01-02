//! Menu contents are projections of the live help, skill and task sources.
//! Selecting a guide or command always opens documentation.
use super::{Action, Editor, Page, Row, Session};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

pub(super) fn open(name: &str, value: &str, description: &str, page: Page) -> Row {
    Row::new(name, value, description, Action::Open(page))
}

pub(super) fn lines(text: &str) -> Vec<Row> {
    // Keep extreme packets bounded and visibly partial. The textual preview
    // remains available at full size via /plan context.
    let mut rows = vec![];
    let width = crate::terminal::size().0.saturating_sub(8).clamp(24, 78);
    for line in text.lines() {
        let mut chunk = String::new();
        let mut cells = 0;
        for g in line.graphemes(true) {
            if cells + g.width() > width {
                rows.push(Row::new(&chunk, "", "", Action::Info));
                chunk.clear();
                cells = 0;
                if rows.len() == 511 {
                    break;
                }
            }
            chunk.push_str(g);
            cells += g.width();
        }
        if rows.len() < 511 {
            rows.push(Row::new(&chunk, "", "", Action::Info));
        }
        if rows.len() == 511 {
            rows.push(Row::new(
                "Preview limit reached",
                "",
                "For the full plan preview use /plan context.",
                Action::Info,
            ));
            break;
        }
    }
    rows
}

impl Session<'_> {
    pub(super) fn rows(&self, kind: Page, editor: &Editor) -> (&'static str, Vec<Row>) {
        let prefs = &self.options.editing;
        use Page::*;
        match kind {
            Palette => (
                "Workspace",
                vec![
                    open(
                        "Configuration",
                        "/configure",
                        "Edit a copy of the settings. Ctrl+S applies the draft.",
                        Config,
                    ),
                    open(
                        "Model picker",
                        "/model pick",
                        "Choose a configured provider and model.",
                        Pick,
                    ),
                    open(
                        "Keyboard shortcuts",
                        "F1",
                        "Look up keys for the current editing mode.",
                        Keys,
                    ),
                    open(
                        "Help",
                        "/help browse",
                        "Read a command or keyboard guide.",
                        Help,
                    ),
                    open(
                        "Skills",
                        "/skills browse",
                        "Read a guide without running an inspection.",
                        Skills,
                    ),
                    open(
                        "Plan and receipts",
                        "/plan show",
                        "Review the goal, commands and attempts.",
                        Plan,
                    ),
                    open(
                        "Context preview",
                        "/plan inspect",
                        "Check what a default /adapt request would include.",
                        Context,
                    ),
                    open(
                        "Diagnostics",
                        "/status ui",
                        "View applied budgets and worker state without probing.",
                        Diagnostics,
                    ),
                    open(
                        "Appearance",
                        "/editor theme",
                        "Preview colors on this screen.",
                        Theme,
                    ),
                ],
            ),
            Config => ("Configuration", self.configuration()),
            Models | Worker | Pick => self.model_rows(kind),
            Editing => ("Editor", self.editing()),
            Theme => (
                "Appearance",
                super::Theme::ALL
                    .into_iter()
                    .map(|t| {
                        Row::new(
                            &format!("{t:?}"),
                            if t == self.options.theme {
                                "selected"
                            } else {
                                ""
                            },
                            "Move to preview. Enter selects this theme for transient panels.",
                            Action::Theme(t),
                        )
                    })
                    .collect(),
            ),
            Skills => (
                "Skill guides",
                weft::skills::ALL
                    .iter()
                    .map(|s| {
                        Row::new(
                            s.id,
                            s.summary,
                            s.summary,
                            Action::Detail(s.id.into(), s.guide.into()),
                        )
                    })
                    .collect(),
            ),
            Help => (
                "Help",
                crate::help::subjects()
                    .map(|(name, desc)| {
                        Row::new(
                            name,
                            desc,
                            desc,
                            Action::Detail(
                                name.into(),
                                crate::help::page(name, prefs).render(70, false),
                            ),
                        )
                    })
                    .collect(),
            ),
            Keys => (
                "Keyboard shortcuts",
                lines(&crate::help::page("keys", prefs).render(70, false)),
            ),
            Diagnostics => (
                "Diagnostics · applied settings",
                lines(&format!(
                    "{}\nRecall entries  {}\nSensitive trace  {}",
                    editor.control.dashboard(),
                    editor.engine.history.entries().len(),
                    editor.diagnostics.tracing()
                )),
            ),
            Context => (
                "Context · applied settings",
                lines(&match editor.control.preview_context() {
                    Ok((heading, body)) => format!("{heading}\n{body}"),
                    Err(e) => e.to_string(),
                }),
            ),
            Plan => ("Plan and receipts", plan(editor)),
            Detail => ("Detail", vec![]),
        }
    }
}

fn plan(editor: &Editor) -> Vec<Row> {
    let Some(task) = editor.control.current_task() else {
        return lines("No active plan");
    };
    let mut rows = vec![Row::new(
        "Goal",
        task.goal(),
        task.goal(),
        Action::Detail("Goal".into(), task.goal().into()),
    )];
    for (i, step) in task.steps().iter().enumerate() {
        rows.push(Row::new(
            &format!("{} · {}", i + 1, task.outcome(i)),
            &step.title,
            &step.command,
            Action::Detail(
                step.title.clone(),
                format!("{}\nCheck  {}", step.command, step.verify),
            ),
        ));
    }
    // A receipt may contain a 64 KiB command. Search only a short preview
    // and materialize the full command for the one selected receipt.
    for (index, r) in task.receipts().iter().enumerate().rev() {
        let name = format!("#{} · step {} · exit {}", r.execution, r.step + 1, r.exit);
        let excerpt = weft::evidence::excerpt(&r.submitted, 0);
        let status = if task.current(r) {
            "current"
        } else {
            "superseded"
        };
        rows.push(Row::new(
            &name,
            &excerpt,
            &format!("{status} · {}", crate::task_ui::verdict(&r.verdict)),
            Action::Receipt(index),
        ));
    }
    rows
}
