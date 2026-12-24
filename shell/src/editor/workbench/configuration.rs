//! Draft settings are independent of the running editor and provider profile.
use super::{Action, Field, Page, Row, Session, Setting, directory::open};

impl Session<'_> {
    pub(super) fn configuration(&self) -> Vec<Row> {
        let mut rows = vec![];
        #[cfg(feature = "ai")]
        if let Some(m) = &self.models {
            rows.push(open(
                "Models",
                m.profile.active(),
                "Change a provider, model or budget.",
                Page::Models,
            ));
            rows.push(open(
                "Evidence worker",
                m.profile
                    .worker
                    .as_ref()
                    .map_or("off", |w| w.model.as_str()),
                "Review local evidence selection.",
                Page::Worker,
            ));
            rows.push(Row::new(
                "Inference",
                if m.paused { "paused" } else { "enabled" },
                "Pause or resume model requests.",
                Action::Toggle(Setting::Inference),
            ));
        } else {
            rows.push(Row::new(
                "Inference locked",
                "offline",
                "This launch cannot enable model requests.",
                Action::Info,
            ));
        }
        #[cfg(not(feature = "ai"))]
        rows.push(Row::new(
            "Standalone build",
            "no AI",
            "Built without the ai feature. Rebuild with --features ai for models.",
            Action::Info,
        ));
        rows.extend([
            open(
                "Editor",
                &format!("{:?}", self.options.editing.mode),
                "Edit keys, menus, suggestions and privacy.",
                Page::Editing,
            ),
            open(
                "Appearance",
                &format!("{:?}", self.options.theme),
                "Preview a theme for transient panels.",
                Page::Theme,
            ),
            open(
                "Diagnostics",
                "/status ui",
                "Review applied settings and worker activity.",
                Page::Diagnostics,
            ),
        ]);
        #[cfg(feature = "ai")]
        if self.models.is_some() {
            rows.push(save_models());
        }
        rows.extend([
            save_editor(),
            Row::new(
                "Apply session",
                "No file · Ctrl+S",
                "Use all changes until exit. Nothing is saved.",
                Action::Apply,
            ),
            Row::new(
                "Cancel",
                "Ctrl+C",
                "Discard all changes and return to the prompt.",
                Action::Cancel,
            ),
        ]);
        rows
    }

    pub(super) fn editing(&self) -> Vec<Row> {
        let p = &self.options.editing;
        let mut rows = vec![
            Row::new(
                "Mode",
                &format!("{:?}", p.mode),
                "Cycle Emacs, Vi and Helix.",
                Action::Toggle(Setting::Mode),
            ),
            Row::new(
                "Menu",
                &format!("{:?}", p.menu),
                "Cycle completion layouts.",
                Action::Toggle(Setting::Menu),
            ),
        ];
        for (label, key, value, hint) in [
            (
                "Suggestions",
                Setting::Suggestions,
                p.suggestions,
                "Suggest successful commands.",
            ),
            (
                "Auto pairs",
                Setting::Pairs,
                p.pairs,
                "Insert matching brackets and quotes.",
            ),
            (
                "Private recall",
                Setting::Private,
                self.options.private,
                "Enabling clears Weft recall and pauses collection. Shell history is independent.",
            ),
            (
                "Transient prompt",
                Setting::Transient,
                self.options.transient,
                "Shorten the prompt after submission.",
            ),
        ] {
            rows.push(Row::new(
                label,
                if value { "on" } else { "off" },
                hint,
                Action::Toggle(key),
            ));
        }
        rows.extend([
            Row::new(
                "Key binding",
                &p.bindings.len().to_string(),
                "Use KEY ACTION to assign a shortcut or KEY - to remove it.",
                Action::Edit(Field::Binding, "Key and action", String::new()),
            ),
            Row::new(
                "Abbreviation",
                &p.abbreviations.len().to_string(),
                "Use NAME EXPANSION to define an abbreviation or NAME - to remove it.",
                Action::Edit(Field::Abbreviation, "Name and expansion", String::new()),
            ),
            open(
                "Keyboard shortcuts",
                "F1",
                "Read the draft keymap.",
                Page::Keys,
            ),
            save_editor(),
        ]);
        rows
    }
}

#[cfg(feature = "ai")]
pub(super) fn save_models() -> Row {
    Row::new(
        "Save providers",
        "New file + apply all",
        "New provider file only. Apply all changes now.",
        Action::Edit(Field::SaveModels, "New provider file", String::new()),
    )
}

fn save_editor() -> Row {
    Row::new(
        "Save editor",
        "New file + apply all",
        "New editor file only. Apply all changes now.",
        Action::Edit(Field::SaveEditor, "New editor file", String::new()),
    )
}
