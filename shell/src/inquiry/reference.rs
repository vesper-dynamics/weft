//! Is the current question pointing back? This test never selects a guide.
//! The caller has already checked explicit pins, ambiguity and topic changes.
use weft::skills;

pub(super) fn refers_back(question: &str, previous: &str) -> bool {
    let normalized = skills::normalize(question);
    if normalized.len() > 120 || normalized.split_whitespace().count() > 16 {
        return false;
    }
    match normalized.as_str() {
        "how many errors" | "how many warnings" => return previous == "boot",
        "are they both being used"
        | "are they both in use"
        | "are both being used"
        | "are they being used"
        | "are they in use"
        | "which one is being used"
        | "is it being used" => return previous == "graphics",
        "which driver" | "what driver" | "what version" | "what model" | "how fast"
        | "how many" | "check again" | "and the driver" | "how many are there" => return true,
        _ => {}
    }

    let words: Vec<_> = normalized.split_whitespace().collect();
    words.iter().enumerate().any(|(i, &word)| {
        let next = words.get(i + 1).copied();
        let before = i.checked_sub(1).map(|n| words[n]);
        match word {
            "same" => next == Some("one"),
            "which" => next == Some("one"),
            "it" => !matches!(
                next,
                Some("raining" | "snowing" | "true" | "possible" | "time")
            ),
            "its" | "they" | "them" | "their" | "those" | "these" | "both" | "either" => true,
            // Reject new objects ("on this system", "explain that Rust
            // syntax"). A standalone subject after an auxiliary is stronger
            // evidence than maintaining a list of possible adjectives.
            "this" | "that" => {
                !matches!(
                    next,
                    Some(
                        "computer"
                            | "machine"
                            | "system"
                            | "host"
                            | "pc"
                            | "laptop"
                            | "directory"
                            | "folder"
                            | "repo"
                            | "file"
                            | "shell"
                            | "command"
                            | "user"
                            | "username"
                            | "model"
                    )
                ) && (next.is_none()
                    || matches!(
                        before,
                        Some(
                            "is" | "was"
                                | "does"
                                | "did"
                                | "can"
                                | "could"
                                | "should"
                                | "would"
                                | "will"
                                | "has"
                                | "might"
                        )
                    )
                    || matches!(next, Some("means" | "is" | "was" | "for" | "with")))
            }
            _ => false,
        }
    })
}

#[test]
fn unrelated_comparison_does_not_reuse_graphics() {
    assert!(!refers_back("are cats and dogs the same?", "graphics"));
    assert!(refers_back("are they the same?", "graphics"));
}
