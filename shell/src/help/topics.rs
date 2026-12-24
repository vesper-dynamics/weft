//! Command reference. Examples are static text, never input for the shell.
//! Keep the index short by putting arguments and workflow advice here.
use super::Page;

pub fn show(page: &mut Page, topic: &str) {
    match topic {
        "plan" => super::plan::show(page),
        "editor" => editor(page),
        "ask" => {
            page.title("Ask a question");
            page.rows(&[
                (
                    "/ask QUESTION",
                    "Ask the local model with host and workspace tools.",
                ),
                ("/ask", "Open a question at the prompt."),
                ("/ask @GUIDE QUESTION", "Pin a compiled guide up front."),
                ("/ask @task QUESTION", "Ask about the active plan locally."),
                ("/skills", "List the available guides."),
                ("/forget", "Clear session memory and search locations."),
            ]);
            page.group("Try it");
            page.note("/ask What is my CPU and RAM?");
            page.note("/ask Read Cargo.toml and summarize the workspace.");
            page.note("For local facts without a model, use /inspect network.");
        }
        "fix" => {
            page.title("Diagnose the last command");
            page.rows(&[
                (
                    "/fix",
                    "Send the last non-zero shell command and exit status to the local model.",
                ),
                (
                    "/fix NOTE",
                    "Request deeper investigation or add an error snippet (also works after exit 0).",
                ),
                ("Ctrl+X", "Stage a proposed fix for review before running."),
            ]);
            page.note("If cat NAME failed and NAME is absent, bare /fix explains it without tools or a proposal.");
            page.note("Foreground output is never sent automatically. Leading-space commands are excluded.");
        }
        "edit" => {
            page.title("Review a proposed command");
            page.rows(&[
                (
                    "/edit INTENT",
                    "Ask for a new command. Try /edit list files by size.",
                ),
                (
                    "Ctrl+G",
                    "On a draft, type an instruction. Enter sends the selection or the full draft.",
                ),
                ("Ctrl+C", "Cancel the instruction and return to your draft."),
                ("Ctrl+X", "Put the proposal in the editor for review."),
                ("Enter", "Run the command after reviewing it."),
                ("/cancel", "Discard a pending proposal."),
            ]);
            page.note("F1 shows shortcuts without expiring a proposal.");
        }
        "explain" => {
            page.title("Understand a command");
            page.rows(&[
                ("/explain COMMAND", "Send this command for an explanation."),
                (
                    "/explain",
                    "Use the pending proposal or the current plan step.",
                ),
            ]);
            page.note("Try /explain du -sh .");
            page.note("This opens a fresh prompt and retires any pending proposal.");
        }
        "forget" => {
            page.title("Clear recent context");
            page.row(
                "/forget",
                "Clear the last guided question and local search locations.",
            );
            page.note("Your plan and command history remain available.");
        }
        "apply" => {
            page.title("Apply a reviewed file patch");
            page.rows(&[
                (
                    "/apply",
                    "Write the pending file patch after verifying the file has not changed.",
                ),
                (
                    "/apply --exact JSON",
                    "Require root, path, before (null for new) and after for one cwd file.",
                ),
                ("/cancel", "Dismiss the pending patch without writing."),
            ]);
            page.note(
                "Model patches are scoped to cwd, refuse symlinks, and never write automatically.",
            );
        }
        "cancel" => {
            page.title("Cancel or dismiss");
            page.rows(&[
                ("Ctrl+C", "Stop the current request or cancel input."),
                ("/cancel", "Dismiss an unstaged proposal."),
                ("/plan cancel", "Discard the entire in-memory plan."),
            ]);
            page.note("Completed shell commands keep their effects.");
        }
        "adapt" => {
            page.title("Revise a plan");
            page.rows(&[
                (
                    "/plan context [REQUEST]",
                    "Preview the information that would be sent.",
                ),
                (
                    "/adapt [REQUEST]",
                    "Ask the model to revise remaining steps.",
                ),
                ("/plan diff", "Compare the previous and current steps."),
                (
                    "/plan undo",
                    "Restore the previous revision while available.",
                ),
            ]);
            page.note("The request can include commands you ran. Review the preview for secrets.");
            page.note("Try /adapt use only standard shell tools");
        }
        "skip" => {
            page.title("Skip a step");
            page.rows(&[
                ("/skip", "Leave the current step unresolved and move on."),
                ("/plan skip", "Same action as /skip."),
                ("/plan retry N", "Reopen step N and later steps."),
            ]);
        }
        "verify" => {
            page.title("Check a plan result locally");
            page.rows(&[
                (
                    "/verify [#ID]",
                    "Review the latest execution or a specific one.",
                ),
                (
                    "/verify [#ID] check",
                    "Repeat the declared check without running the command.",
                ),
                ("/verify [#ID] dir PATH", "Locate and check a directory."),
                (
                    "/verify [#ID] file PATH TEXT",
                    "Compare a file with the expected text.",
                ),
            ]);
            page.group("Examples");
            page.note("/verify #1 dir $WORK");
            page.note("/verify #2 file \"$WORK/hello world.txt\" Hello Weft");
            page.group("Next");
            page.note("Plan steps with declarative checks verify automatically on exit 0.");
            page.note("Quotes group spaces. Declared checks must still pass.");
        }
        "skills" => {
            page.title("Browse guides");
            page.row("/skills browse", "Read and filter the skill guides.");
            page.rows(&[
                ("/skills", "List guides and local inspection support."),
                ("/ask @ID QUESTION", "Choose a guide for a question."),
                ("/plan @ID GOAL", "Use this method when planning."),
                ("/adapt @ID REQUEST", "Choose a method for this revision."),
                (
                    "/edit @ID INTENT",
                    "Choose a method for a proposed command.",
                ),
                (
                    "/skills ID",
                    "Show the method and whether local inspection is available.",
                ),
                ("/skills bltth", "Look up a name by fuzzy match."),
            ]);
            page.note("Try /skills bluetooth and then /inspect bluetooth");
        }
        "inspect" => {
            page.title("Read local facts");
            page.row("/inspect ID", "Run a supported inspection without a model.");
            page.note("Try /inspect memory or /inspect packages");
            page.note("/inspect measure root, packages, boot or temperatures");
            page.note("/inspect measure cpu 5 or /inspect measure memory 3");
            page.note("Use /skills to find guides and /skills ID to check inspection support.");
        }
        "find" => {
            page.title("Search a file locally");
            page.note("/find MODE [--from=N] PATH QUERY");
            page.rows(&[
                ("literal", "Match text as written."),
                ("regex", "Match a regular expression."),
                ("fuzzy", "Match letters in order, allowing gaps."),
                (
                    "filter",
                    "Combine fuzzy terms, exclusions and alternatives.",
                ),
                ("--from=N", "Start at line N, counting from 1."),
            ]);
            page.group("Examples");
            page.note("Space requires both terms. Use | between alternatives and ! to exclude.");
            page.note("Use 'text, ^start, end$, re:pattern or ~80 word for 80% similarity.");
            page.note("/find filter ./build.log bltth !debug | 'btusb");
            page.note("/find regex ./build.log error|warning");
            page.note("/find literal --from=200 \"long log\" ERROR");
            page.note("Use /around with a displayed line number to read its neighbors.");
        }
        "around" => {
            page.title("Read nearby lines");
            page.row(
                "/around LINE [RADIUS]",
                "Use a line from the latest /find results.",
            );
            page.note("The default radius is 3 lines on either side. Choose 0 to 8.");
            page.note("Try /around 42 2 if your search matched line 42.");
        }
        "research" => {
            page.title("Ask about file excerpts");
            page.note("/research MODE PATH QUERY -- QUESTION");
            page.note("Choose literal, regex, fuzzy or filter. Separate the question with --.");
            page.note("This can send excerpts to both configured models. Use /find to stay local.");
            page.group("Example");
            page.note("/research literal build.log warning -- Which warnings repeat?");
        }
        _ => super::settings::show(page, topic),
    }
}

fn editor(page: &mut Page) {
    page.title("Editor settings");
    page.row(
        "/theme or /editor theme",
        "Preview panel colors and select a theme.",
    );
    page.note("Changes last for this session. Use /help keys to see the current shortcuts.");
    page.rows(&[
        ("/editor", "Show active settings and recall count."),
        ("/editor mode MODE", "Choose emacs, vi or helix."),
        (
            "/editor menu STYLE",
            "Choose columns, list, ide or description.",
        ),
        (
            "/editor pairs on|off",
            "Insert matching quotes and brackets.",
        ),
        (
            "/editor suggest on|off",
            "Show suggestions from successful commands.",
        ),
        (
            "/editor private on|off",
            "On clears recall and pauses history collection.",
        ),
        (
            "/editor transient on|off",
            "Shorten the prompt after submission.",
        ),
        (
            "/editor persist on|off",
            "Enable or pause private XDG history persistence.",
        ),
        (
            "/editor prompt shell|native",
            "Use Brush PS1 or the built-in fast Weft prompt.",
        ),
        (
            "/editor notify SECS|off",
            "Send an OSC 9 alert after commands exceeding SECS.",
        ),
    ]);
    page.group("Try it");
    page.note("/editor menu ide");
    page.note("Use /help vi and /help helix for modal keys.");
}
