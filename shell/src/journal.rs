//! Fixed scope, bounded sample and exact duplicate counts. Never interpret
//! unreadable journal records as evidence of a clean boot.
use crate::inspect::run;
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub async fn warnings(question: Option<&str>) -> Result<Value> {
    let sample = run(
        "journalctl",
        &[
            "--boot=0",
            "--priority=warning",
            "--lines=41",
            "--no-pager",
            "--output=json",
            "--output-fields=PRIORITY,MESSAGE",
        ],
    )
    .await?;
    summarize_for(&sample, question)
}

#[cfg(test)]
fn summarize(sample: &str) -> Result<Value> {
    summarize_for(sample, None)
}

fn summarize_for(sample: &str, question: Option<&str>) -> Result<Value> {
    let mut groups = BTreeMap::new();
    let mut unreadable = 0;
    let mut seen = 0;
    let mut errors = 0;
    let mut warnings = 0;
    for line in sample.lines().rev().take(40) {
        let record: Value = serde_json::from_str(line)?;
        seen += 1;
        let (Some(priority), Some(message)) =
            (record["PRIORITY"].as_str(), record["MESSAGE"].as_str())
        else {
            unreadable += 1;
            continue;
        };
        match priority {
            "0" | "1" | "2" | "3" => errors += 1,
            "4" => warnings += 1,
            _ => {
                unreadable += 1;
                continue;
            }
        }
        let entry = groups
            .entry((priority.to_owned(), message.to_owned()))
            .or_insert((0, seen));
        entry.0 += 1;
    }
    let mut rows: Vec<_> = groups.into_iter().collect();
    // Lower numeric priority means greater severity. Break ties by frequency,
    // then recency so repeated issues and a recent singleton are both visible.
    rows.sort_by_key(|((p, _), (count, order))| (p.clone(), std::cmp::Reverse(*count), *order));
    let events: Vec<_> = rows.iter().take(if question.is_some(){40}else{12}).map(|((priority,message),(count,_))| {
        json!({"priority":priority,"count":count,"message":message.chars().take(160).collect::<String>(),
            "clipped":message.chars().count()>160})
    }).collect();
    let mut report = json!({"scope":"current boot, visible priority 0–4, latest 40 entries",
        "sampled":seen,"error_or_higher":errors,"warning_only":warnings,"unreadable":unreadable,"distinct_messages":rows.len(),
        "older_entries_exist":sample.lines().count()>40,
        "partial":unreadable>0 || rows.len()>events.len() || sample.lines().count()>40,
        "events":events});
    if let Some(q) = question {
        weft::context::EvidenceFocus::new(q, "").select(&mut report, 12);
    }
    Ok(report)
}

#[test]
fn aggregation_respects_window_and_unavailable_messages() {
    let raw = "{\"PRIORITY\":\"4\",\"MESSAGE\":\"same\"}\n".repeat(39)
        + "{\"PRIORITY\":\"2\",\"MESSAGE\":\"critical\"}\n{\"MESSAGE\":null}\n";
    let result = summarize(&raw).unwrap();
    assert_eq!(result["sampled"], 40);
    assert_eq!(result["error_or_higher"], 1);
    assert_eq!(result["warning_only"], 38);
    assert_eq!(result["events"][0]["message"], "critical");
    assert_eq!(result["events"][1]["count"], 38);
    assert_eq!(result["unreadable"], 1);
    assert_eq!(result["partial"], true);
}

/// Keep a count tied to the sampled window. A scoped or explanatory
/// request needs additional interpretation and must not take this shortcut.
#[cfg(feature = "ai")]
pub fn counts(question: &str, observation: &Value) -> Option<String> {
    let q = question
        .trim_end_matches(['?', '.', '!'])
        .to_ascii_lowercase();
    if !matches!(
        q.as_str(),
        "how many errors are in my system logs"
            | "how many warnings are in my system logs"
            | "how many errors in my system logs"
            | "how many errors are in the journal"
            | "how many boot errors"
            | "how many warnings"
            | "how many errors"
    ) {
        return None;
    }
    let data = observation.get("data")?;
    Some(headline(data))
}

/// The locally measured answer survives an interrupted or truncated stream.
#[cfg(feature = "ai")]
pub fn headline(data: &Value) -> String {
    let scope = if data["older_entries_exist"] == true {
        "latest "
    } else {
        ""
    };
    let unreadable = data["unreadable"].as_u64().unwrap_or_default();
    let gaps = if unreadable > 0 {
        format!(" · {unreadable} unreadable")
    } else {
        String::new()
    };
    format!(
        "Current boot · {scope}{} visible entries (priority 0–4) · Errors or higher {} · Warnings {} · Groups {}{gaps}",
        data["sampled"], data["error_or_higher"], data["warning_only"], data["distinct_messages"]
    )
}

/// Preserve the most severe and the most frequent incident independently
/// of the model. Only original observations, counts and coverage leave here.
#[cfg(feature = "ai")]
pub fn focus(data: &mut Value, chosen: Option<&std::collections::BTreeSet<u64>>) {
    let Some(events) = data["events"].as_array_mut() else {
        return;
    };
    let most_frequent = events
        .iter()
        .enumerate()
        .max_by_key(|(i, row)| (row["count"].as_u64(), std::cmp::Reverse(*i)))
        .map(|(i, _)| i);
    let mut index = 0;
    let before = events.len();
    events.retain(|_| {
        let i = index;
        index += 1;
        i == 0
            || most_frequent == Some(i)
            || chosen.map_or(i < 4, |ids| ids.contains(&(i as u64 + 1)))
    });
    let omitted = before - events.len();
    if omitted > 0 {
        data["partial"] = json!(true);
    }
    data["selected_by_worker"] = json!(chosen.is_some());
}

#[cfg(feature = "ai")]
#[test]
fn a_selector_cannot_hide_the_most_severe_or_most_frequent_incident() {
    let mut report = json!({"sampled":15,"distinct_messages":5,"partial":false,
        "events":[{"count":1},{"count":2},{"count":3},{"count":1},{"count":8}]});
    assert!(headline(&report).contains("15 visible entries"));
    focus(&mut report, Some(&[3].into()));
    assert_eq!(
        report["events"],
        json!([{"count":1},{"count":3},{"count":8}])
    );
    assert_eq!(report["partial"], true);
}

#[cfg(feature = "ai")]
#[test]
fn local_count_names_the_window_without_claiming_a_full_log_total() {
    let rows = "{\"PRIORITY\":\"3\",\"MESSAGE\":\"repeated\"}\n".repeat(45);
    let observation = json!({"source":"boot","data":summarize(&rows).unwrap()});
    let answer = counts("How many errors are in my system logs?", &observation).unwrap();
    assert!(answer.contains("Current boot · latest 40 visible"));
    assert!(answer.contains("Errors or higher 40"));
    assert!(answer.contains("Groups 1"));
    assert!(counts("How many errors last week?", &observation).is_none());
    assert!(counts("How many errors?", &json!({"unavailable":true})).is_none());
}

#[test]
fn rank_before_cutting_the_boot_window() {
    let entries = (0..40)
        .map(|i| {
            let message = if i == 0 {
                "bluetooth firmware".to_string()
            } else {
                format!("other {i}")
            };
            json!({"PRIORITY":if i==39{"2"}else{"4"},"MESSAGE":message}).to_string()
        })
        .collect::<Vec<_>>()
        .join("\n");
    let raw = summarize(&entries).unwrap();
    assert!(!raw.to_string().contains("bluetooth"));
    let focused = summarize_for(&entries, Some("bluetooth")).unwrap();
    assert_eq!(focused["sampled"], 40);
    assert_eq!(focused["omitted_entries"], 28);
    assert_eq!(focused["events"][0]["priority"], "2");
    assert!(focused.to_string().contains("bluetooth firmware"));
}
