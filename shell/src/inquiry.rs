//! The only conversational state is one bounded human question and its guide.
//! Never use model text or shell history to choose an inspection. Refresh facts
//! on every follow-up, even when the wording refers to an earlier observation.
#[cfg(feature = "ai")]
mod reference;
#[cfg(feature = "ai")]
use anyhow::{Context, bail};
use anyhow::{Result, ensure};
#[cfg(feature = "ai")]
use reference::refers_back;
use weft::skills;
#[cfg(feature = "ai")]
use weft::skills::Skill;

pub fn browse(input: &str) -> Result<()> {
    use crate::panel::line;
    let mut page = crate::help::Page::default();
    if input.is_empty() {
        page.title("Weft skills");
        page.note("Read /skills ID or choose one with /ask @ID QUESTION.");
        for (local, label) in [(true, "Local inspection"), (false, "Guidance only")] {
            page.group(label);
            for skill in skills::ALL
                .iter()
                .filter(|s| crate::inspect::supports(s.id) == local)
            {
                page.row(skill.id, skill.summary);
            }
        }
        return line(&page.render(crate::terminal::size().0, false));
    }
    if let Some(skill) = skills::named(input) {
        page.title(format!("{} · {}", skill.id, skill.summary));
        page.note(skill.guide.trim());
        page.group("Usage");
        if crate::inspect::supports(skill.id) {
            page.row(
                format!("/inspect {}", skill.id),
                "Read current local evidence.",
            );
        } else {
            page.note("Guidance only. This skill has no automatic inspection.");
        }
        page.row(
            format!("/ask @{} QUESTION", skill.id),
            "Select this guide explicitly.",
        );
        page.row(
            format!("/plan @{} GOAL", skill.id),
            "Apply this method to a plan.",
        );
        return line(&page.render(crate::terminal::size().0, false));
    }
    let choices: Vec<_> = skills::suggest(input).iter().map(|s| s.id).collect();
    ensure!(!choices.is_empty(), "unknown guide · see /skills");
    line(&format!("Related guides  {}", choices.join("  ")))
}

#[cfg(feature = "ai")]
pub fn explicit(input: &str) -> Result<Option<(&'static Skill, &str)>> {
    let Some(rest) = input.strip_prefix('@') else {
        return Ok(None);
    };
    let (id, request) = rest
        .split_once(char::is_whitespace)
        .context("add a request after @GUIDE")?;
    let question = request.trim();
    ensure!(!question.is_empty(), "add a request after @GUIDE");
    let skill = skills::named(id.strip_prefix("skill:").unwrap_or(id))
        .context("unknown guide · see /skills")?;
    Ok(Some((skill, question)))
}

#[cfg(feature = "ai")]
pub struct Topic {
    pub(crate) skill: &'static Skill,
    question: String,
}

#[cfg(feature = "ai")]
pub struct Inquiry<'a> {
    pub question: &'a str,
    pub skill: Option<&'static Skill>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub prior: Option<&'a str>,
}

#[cfg(feature = "ai")]
impl<'a> Inquiry<'a> {
    pub fn route(input: &'a str, previous: Option<&'a Topic>) -> Result<Self> {
        if let Some((skill, question)) = explicit(input)? {
            return Ok(Self {
                question,
                skill: Some(skill),
                prior: None,
            });
        }
        let candidates = skills::candidates(input);
        if candidates.len() > 1 {
            let options = candidates
                .iter()
                .map(|s| format!("@{}", s.id))
                .collect::<Vec<_>>();
            bail!(
                "choose a guide with /ask @GUIDE QUESTION · {}",
                options.join(" or ")
            );
        }
        let mut skill = candidates.first().copied();
        let mut prior = None;
        if let Some(topic) = previous
            && skill.is_none_or(|matched| matched.id == topic.skill.id)
            && refers_back(input, topic.skill.id)
        {
            skill = Some(topic.skill);
            prior = Some(topic.question.as_str());
        }
        Ok(Self {
            question: input,
            skill,
            prior,
        })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn remember(&self) -> Option<Topic> {
        let skill = self.skill?;
        // Keep the original subject through a chain of short follow-ups.
        // A long request is never retained as a misleading fragment.
        let question = self.prior.unwrap_or(self.question);
        (question.len() <= 512).then(|| Topic {
            skill,
            question: question.to_owned(),
        })
    }
}

#[cfg(all(test, feature = "ai"))]
mod tests {
    use super::*;

    #[test]
    fn follows_the_user_subject_without_replaying_an_answer() {
        let topic = Inquiry::route("Identify my Wi-Fi card", None)
            .unwrap()
            .remember();
        let follow = Inquiry::route("Which driver?", topic.as_ref()).unwrap();
        assert_eq!(follow.skill.unwrap().id, "network");
        assert_eq!(follow.prior, Some("Identify my Wi-Fi card"));
        let change = Inquiry::route("Is that my BIOS version?", topic.as_ref()).unwrap();
        assert_eq!(change.skill.unwrap().id, "firmware");
        assert!(change.prior.is_none());
        assert!(
            Inquiry::route("Explain that Rust syntax", topic.as_ref())
                .unwrap()
                .prior
                .is_none()
        );
    }

    #[test]
    fn plural_follow_up_refreshes_the_correct_subject() {
        let q = "What graphics cards are in this system?";
        let topic = Inquiry::route(q, None).unwrap().remember();
        let follow = Inquiry::route("Are they both being used?", topic.as_ref()).unwrap();
        assert_eq!(follow.skill.unwrap().id, "graphics");
        assert_eq!(follow.prior, Some(q));
        assert!(
            Inquiry::route("Are they both being used?", None)
                .unwrap()
                .skill
                .is_none()
        );
        let changed = Inquiry::route("Are any language models loaded?", topic.as_ref()).unwrap();
        assert_eq!(changed.skill.unwrap().id, "inference");
        assert!(changed.prior.is_none());
        assert!(!crate::inspect::supports("inference"));
        assert!(!crate::inspect::supports("project"));
        assert!(!refers_back("Are they both being used?", "boot"));
        assert!(!refers_back("How many errors?", "network"));
    }

    #[test]
    fn short_references_refresh_only_compatible_subjects() {
        for (subject, question, guide) in [
            ("What GPU do I have?", "Are they good?", "graphics"),
            (
                "Any errors in my system logs?",
                "Are any of those concerning?",
                "boot",
            ),
            (
                "What distro am I running?",
                "Is that a good distro?",
                "system",
            ),
            ("What Wi-Fi card?", "Is it fast?", "network"),
            (
                "What RAM do I have?",
                "Is that enough for gaming?",
                "memory",
            ),
        ] {
            let first = Inquiry::route(subject, None).unwrap().remember();
            let next = Inquiry::route(question, first.as_ref()).unwrap();
            assert_eq!(next.prior, Some(subject));
            assert_eq!(next.skill.unwrap().id, guide);
            assert_eq!(next.remember().unwrap().question, subject);
        }
        for (subject, question) in [
            ("GPU", "Is the moon pretty?"),
            ("distro", "What shell am I running?"),
            ("distro", "What is my username?"),
            ("RAM", "Tell me about the RAM in this computer."),
            ("network card", "Is that my BIOS version?"),
            ("system logs", "What is this file?"),
            ("GPU", "@graphics are they good?"),
            ("RAM", "Explain that Rust syntax"),
        ] {
            let topic = Inquiry::route(subject, None).unwrap().remember().unwrap();
            assert!(
                Inquiry::route(question, Some(&topic))
                    .unwrap()
                    .prior
                    .is_none(),
                "{question}"
            );
        }
        assert!(!refers_back(
            &format!("is it {}", "x".repeat(120)),
            "network"
        ));
        assert!(!refers_back(
            &format!("is it {}", "a ".repeat(15)),
            "graphics"
        ));
    }

    #[test]
    fn ambiguous_guide_requires_a_choice() {
        assert!(Inquiry::route("RAM and CPU", None).is_err());
        assert!(Inquiry::route("@unknown hi", None).is_err());
        let pin = Inquiry::route("@memory RAM and CPU", None).unwrap();
        assert_eq!(pin.skill.unwrap().id, "memory");
        assert_eq!(pin.question, "RAM and CPU");
        let long = format!("BIOS {}", "x".repeat(512));
        assert!(Inquiry::route(&long, None).unwrap().remember().is_none());
    }
}
