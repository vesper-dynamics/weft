//! Settings and temporary surfaces, available without inference.
use super::Page;

pub(super) fn show(page: &mut Page, topic: &str) {
    match topic {
        "theme" => {
            page.title("Panel colors");
            page.row("/theme", "Open Appearance. /editor theme also works.");
            page.row("Up or Down", "Preview a theme. Type to filter the choices.");
            page.row("Ctrl+S", "Apply the preview to this session.");
            page.row("Ctrl+C", "Close without changing the theme.");
            page.note(
                "Use /configure → Save editor to write a new profile. NO_COLOR forces monochrome.",
            );
        }
        "ui" => {
            page.title("Workspace");
            page.rows(&[
                ("F2 or /ui", "Open panels. F2 keeps your draft."),
                ("Type", "Filter rows. Try bltth or ~80 bluetoth."),
                ("Up, Down", "Move through matches. Enter opens a row."),
                ("Ctrl+U", "Clear a filter or field."),
                ("Esc", "Leave a field, clear a filter, go back or close."),
                ("Ctrl+S", "Apply settings for this session from a list."),
                ("Ctrl+C", "Discard changes and close all panels."),
                (
                    "/plan inspect",
                    "Preview the default revision request locally.",
                ),
                ("/help browse", "Read command and keyboard guides."),
                (
                    "/skills browse",
                    "Read skills without inspecting your system.",
                ),
            ]);
            page.note(
                "Use /help find for filter syntax. Saving a new file also applies the draft.",
            );
        }
        "configure" => {
            page.title("Providers and privacy");
            page.row(
                "/configure",
                "Open settings. Ctrl+S applies all changes until exit without saving.",
            );
            page.note("Save editor or Save providers creates just that profile in a new file and applies all changes now.");
            page.note("In Models, edit Output tokens or Reasoning effort. Leave effort blank to use the provider default.");
            page.rows(&[
                (
                    "/configure list",
                    "List providers. The asterisk marks the active one.",
                ),
                (
                    "/configure add NAME URL MODEL [KEY_ENV]",
                    "Register a provider for this session.",
                ),
                (
                    "/configure use NAME",
                    "Switch providers and clear the recent subject.",
                ),
                ("/configure remove NAME", "Remove an inactive provider."),
                (
                    "/configure save NEW_FILE",
                    "Save a private profile. Load with --config FILE.",
                ),
                (
                    "/configure off",
                    "Pause inference. Use /configure on to resume.",
                ),
            ]);
            page.group("Try a local provider");
            page.note("/configure add home http://127.0.0.1:11434/v1 my-model");
            page.note("/configure use home");
            page.group("External models");
            page.note("Use --allow-cloud and an HTTPS /v1 URL. Give a launch environment variable name only. Never paste a key.");
            page.note("Only explicit /ask, /plan, /edit and /explain text can leave with system instructions. Drafts, files, history and inspections stay local.");
            page.note("--offline disables inference for the whole session.");
        }
        "model" => {
            page.title("Choose a model");
            page.row("/model pick", "Filter configured models and providers.");
            page.row(
                "/model list",
                "Query the local server for available models.",
            );
            page.row("/model", "Show the current model and request settings.");
            page.row(
                "/model NAME",
                "Switch the primary model and clear the follow-up topic.",
            );
            page.note("Use a name available on the active provider. See /help configure.");
            page.note("At launch, set WEFT_MODEL or use --config with a profile.");
            page.note("The example profile is examples/local.json. It also enables a worker.");
        }
        "worker" => {
            page.title("Evidence worker");
            page.rows(&[
                (
                    "/worker",
                    "Show the configured worker and last routing decision.",
                ),
                (
                    "/worker test",
                    "Send a synthetic selection test to the worker.",
                ),
                (
                    "/worker journal on",
                    "Allow grouped journal messages for this session.",
                ),
                (
                    "/worker journal off",
                    "Stop sending journal data to the worker.",
                ),
            ]);
            page.note("Use /inspect boot to keep journal observations local.");
        }
        "status" => {
            page.title("Session status");
            page.row("/status ui", "Open the diagnostics panel.");
            page.row(
                "/status",
                "Show version, provider, request budget and current task hint.",
            );
            page.row("/editor", "Show editing mode and history settings.");
            page.row("/plan show", "Review the active plan.");
        }
        _ => page.title("No matching help topic"),
    }
}
