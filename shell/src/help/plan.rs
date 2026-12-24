//! Planning guide. Keep review, execution and verification separate.
use super::Page;

pub(super) fn show(page: &mut Page) {
    page.title("Plans   /plan");
    page.rows(&[
        (
            "/plan [@GUIDE] GOAL",
            "Try /plan Create a greeting script hello.sh",
        ),
        (
            "/plan local COMMAND",
            "Start offline with one command. Try /plan local pwd.",
        ),
        ("/plan add COMMAND", "Append a step to the current plan."),
        (
            "/plan show",
            "See the goal, steps and results. /plan also works.",
        ),
        ("Ctrl+X", "Place the next command in the editor for review."),
        (
            "Enter",
            "Run it after review. Check the result with /verify.",
        ),
    ]);
    page.group("Manage steps");
    page.rows(&[
        ("/plan pause", "Pause staging."),
        ("/plan resume", "Resume a paused plan."),
        ("/plan skip", "Leave this step unresolved and move on."),
        ("/plan retry N", "Reopen step N and all later steps."),
        ("/plan cancel", "Discard the plan. Shell changes remain."),
    ]);
    page.group("Revise");
    page.rows(&[
        ("/plan constraint RULE", "Keep a rule for future revisions."),
        ("/plan finding NOTE", "Record something you observed."),
        (
            "/plan context [REQUEST]",
            "Preview locally. /plan inspect opens a panel.",
        ),
        (
            "/adapt [REQUEST]",
            "Ask the model to revise the remaining steps.",
        ),
        ("/plan diff", "Compare the latest revision."),
        ("/plan undo", "Restore the previous steps while available."),
    ]);
}
