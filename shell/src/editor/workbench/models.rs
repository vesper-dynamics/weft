//! Only local configuration is browsable. No discovery calls or credential
//! lookups. The same profile validator guards both forms and textual controls.
#[cfg(feature = "ai")]
use super::{Action, Field, Setting, configuration::save_models};
use super::{Page, Row, Session};
#[cfg(feature = "ai")]
use crate::settings::{Destination, Endpoint};

#[cfg(feature = "ai")]
fn edit(name: &str, hint: &str, field: Field) -> Row {
    Row::new(
        name,
        "",
        hint,
        Action::Edit(field, name_static(field), String::new()),
    )
}

#[cfg(feature = "ai")]
fn name_static(field: Field) -> &'static str {
    match field {
        Field::Add => "Name URL model [KEY_ENV]",
        Field::Remove => "Provider name",
        _ => "Loopback URL and model",
    }
}

impl Session<'_> {
    #[cfg(not(feature = "ai"))]
    pub(super) fn model_rows(&self, _kind: Page) -> (&'static str, Vec<Row>) {
        (
            "Models",
            super::directory::lines("AI support is disabled in this standalone build"),
        )
    }

    #[cfg(feature = "ai")]
    pub(super) fn model_rows(&self, kind: Page) -> (&'static str, Vec<Row>) {
        let Some(m) = &self.models else {
            return (
                "Models",
                super::directory::lines("Inference locked for this launch"),
            );
        };
        let p = &m.profile;
        if kind == Page::Pick {
            // Switching providers changes the active entry. Keep physical row
            // order stable so the selection stays on the newly chosen model.
            let mut choices: Vec<_> = p.choices().collect();
            choices.sort_by_key(|(name, _)| *name);
            return (
                "Model picker",
                choices
                    .into_iter()
                    .map(|(name, e)| {
                        let scope = if e.external() { "CLOUD" } else { "local" };
                        let mark = if name == p.active() { " · active" } else { "" };
                        Row::new(
                            name,
                            &format!("{scope} · {}{mark}", e.model),
                            &format!("{scope} · {}", e.destination.url()),
                            Action::Choose(name.into()),
                        )
                    })
                    .collect(),
            );
        }
        let mut rows = vec![];
        if kind == Page::Worker {
            if let Some(worker) = &p.worker {
                endpoint(&mut rows, worker, true);
                rows.push(Row::new(
                    "Journal selection",
                    if m.journal { "on" } else { "off" },
                    "Share grouped journal observations with the local worker for this session.",
                    Action::Toggle(Setting::Journal),
                ));
                rows.push(Row::new(
                    "Remove worker",
                    "",
                    "Disable worker selection in this profile.",
                    Action::Toggle(Setting::RemoveWorker),
                ));
            } else {
                rows.push(edit(
                    "Add worker",
                    "Enter http://127.0.0.1:PORT/v1 MODEL. Only loopback is supported.",
                    Field::Worker,
                ));
            }
            rows.push(save_models());
            return ("Evidence worker", rows);
        }
        rows.push(Row::new(
            "Model picker",
            p.active(),
            "Select a configured provider. HTTPS requires --allow-cloud.",
            Action::Open(Page::Pick),
        ));
        endpoint(&mut rows, &p.primary, false);
        rows.push(edit(
            "Add provider",
            "Enter NAME URL MODEL [KEY_ENV]. Use an environment variable name. Never paste a secret.",
            Field::Add,
        ));
        rows.push(edit(
            "Remove provider",
            "Enter the name of an inactive provider.",
            Field::Remove,
        ));
        rows.push(save_models());
        ("Models", rows)
    }
}

#[cfg(feature = "ai")]
fn endpoint(rows: &mut Vec<Row>, e: &Endpoint, worker: bool) {
    let mut add = |label: &'static str, key, value: String, hint: &str| {
        rows.push(Row::new(
            label,
            &value,
            hint,
            Action::Edit(Field::Model(worker, key), label, value.clone()),
        ));
    };
    add(
        "Model",
        "model",
        e.model.clone(),
        "Enter a model name first. Ctrl+U clears a field.",
    );
    add(
        if e.external() {
            "CLOUD URL"
        } else {
            "Local URL"
        },
        "url",
        e.destination.url(),
        "Changing the endpoint clears any key environment setting.",
    );
    if let Destination::Https { key_env, .. } = &e.destination {
        add(
            "Key environment",
            "key_env",
            key_env.clone().unwrap_or_default(),
            "Environment variable name only. Never enter an API key.",
        );
    }
    add(
        "Context tokens",
        "context_tokens",
        e.budget.context_tokens.to_string(),
        "Total model context window.",
    );
    add(
        "Input bytes",
        "context_bytes",
        e.budget.max_bytes.to_string(),
        "Maximum serialized request size.",
    );
    add(
        "Output tokens",
        "output_tokens",
        e.budget.output_tokens.to_string(),
        "Reserve generation space inside the model context.",
    );
    add(
        "Reasoning effort",
        "reasoning_effort",
        e.budget
            .reasoning_effort
            .map_or("", |level| level.as_str())
            .to_owned(),
        "Blank uses the server default. Choose none, minimal, low, medium or high if supported.",
    );
    add(
        "Timeout seconds",
        "timeout_seconds",
        e.deadline.as_secs().to_string(),
        "Deadline for an individual request.",
    );
}
