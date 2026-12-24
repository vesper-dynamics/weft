//! Installed-package statistics are a counting problem. Never send a list
//! of package names to the model or derive executable names from packages.
use crate::inspect::run;
use anyhow::{Result, ensure};
use serde_json::{Value, json};

fn arch(all: &str, explicit: &str) -> Result<Value> {
    let mut names = all.lines().collect::<std::collections::BTreeSet<_>>();
    ensure!(
        names.len() == all.lines().count() && explicit.lines().all(|s| names.remove(s)),
        "inconsistent package data"
    );
    Ok(
        json!({"manager":"pacman","installed":all.lines().count(),"explicit":explicit.lines().count(),"dependencies":names.len()}),
    )
}

pub async fn inventory() -> Result<Value> {
    if std::path::Path::new("/usr/bin/pacman").exists() {
        let all = run("pacman", &["-Qq"]).await?;
        let explicit = run("pacman", &["-Qqe"]).await?;
        arch(&all, &explicit)
    } else if std::path::Path::new("/usr/bin/dpkg-query").exists() {
        let states = run("dpkg-query", &["-W", "--showformat=${db:Status-Status}\\n"]).await?;
        Ok(json!({"manager":"dpkg","installed":states.lines().filter(|s|*s=="installed").count()}))
    } else {
        let all = run("rpm", &["-qa", "--qf", "%{NAME}\\n"]).await?;
        Ok(json!({"manager":"rpm","installed":all.lines().count()}))
    }
}

/// Only answer an aggregate inventory intent locally. Queries about specific
/// packages or a subset require evidence beyond these totals.
#[cfg(feature = "ai")]
pub fn totals_request(question: &str) -> bool {
    let q = question
        .trim_end_matches(['?', '.', '!'])
        .to_ascii_lowercase();
    let aggregate = q.contains("basic stats")
        || q.contains("package stats")
        || q.contains("package count")
        || q.contains("how many packages")
        || q.contains("how many installed packages");
    // Refuse narrower questions such as "how many packages are orphaned?".
    aggregate
        && q.split_whitespace().all(|word| {
            matches!(
                word,
                "what"
                    | "is"
                    | "are"
                    | "can"
                    | "you"
                    | "give"
                    | "show"
                    | "me"
                    | "some"
                    | "basic"
                    | "stats"
                    | "about"
                    | "of"
                    | "all"
                    | "the"
                    | "package"
                    | "packages"
                    | "in"
                    | "my"
                    | "this"
                    | "system"
                    | "how"
                    | "many"
                    | "installed"
                    | "on"
                    | "there"
                    | "do"
                    | "i"
                    | "have"
                    | "count"
                    | "total"
                    | "please"
            )
        })
}

#[cfg(feature = "ai")]
pub fn summarize(observation: &Value) -> Option<String> {
    let data = &observation["data"];
    let manager = data["manager"].as_str()?;
    let installed = data["installed"].as_u64()?;
    let mut out = format!("{manager} · {installed} installed packages");
    if let (Some(explicit), Some(deps)) = (data["explicit"].as_u64(), data["dependencies"].as_u64())
    {
        out.push_str(&format!(
            "\n{explicit} explicitly installed · {deps} installed as dependencies"
        ));
        if installed > 0 {
            let share = 100.0 * deps as f64 / installed as f64;
            out.push_str(&format!(" ({share:.1}%)"));
        }
        out.push_str("\nInstallation reason alone cannot identify unused dependencies.");
    }
    Some(out)
}

#[cfg(feature = "ai")]
#[test]
fn evidence_drives_the_answer() {
    assert!(totals_request(
        "Can you give me some basic stats about the packages in my system?"
    ));
    assert!(!totals_request("How many packages are orphaned?"));
    let data = arch("one\ntwo\nthree\n", "two\n").unwrap();
    let answer = summarize(&json!({"data":data})).unwrap();
    assert!(
        answer.contains("3 installed") && answer.contains("2 installed as dependencies (66.7%)")
    );
    assert!(arch("one\n", "two\n").is_err());
    assert!(arch("one\none\n", "one\n").is_err());
    assert!(summarize(&json!({"unavailable":"inventory incomplete"})).is_none());
}
