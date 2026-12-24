//! Bounded process snapshots. Never collect command arguments. The two
//! sorted lists are independent samples and cannot be joined by PID alone.
use crate::inspect::run;
use serde_json::{Value, json};

const LIMIT: usize = 10;

pub(crate) async fn collect() -> Value {
    // Keep the usable half if only one sort is available. The host applies
    // the same byte ceiling and deadline as for every other inspection.
    let (rss, cpu) = tokio::join!(
        run("ps", &["-eo", "pid,rss,comm", "--sort=-rss"]),
        run("ps", &["-eo", "pid,pcpu,comm", "--sort=-pcpu"]),
    );
    fn sample(output: &str) -> Vec<&str> {
        output.lines().take(LIMIT + 1).collect()
    }
    json!({
        "rss_kib": rss.as_deref().ok().map(sample),
        "cpu_percent": cpu.as_deref().ok().map(sample)
    })
}

/// Require a ranking request. Other process questions may need interpretation
/// or a different measurement entirely, e.g. "how many processes are there?".
#[cfg(feature = "ai")]
pub(crate) fn summary(q: &str, observation: &Value) -> Option<String> {
    let words = || q.split_whitespace();
    let cpu = words().any(|w| w == "cpu");
    let rss = words().any(|w| matches!(w, "memory" | "ram" | "rss"));
    if cpu && rss
        || !words().any(|w| {
            matches!(
                w,
                "top" | "most" | "highest" | "hogs" | "list" | "show" | "by"
            )
        })
    {
        return None;
    }
    let count = words()
        .find_map(|w| w.parse::<usize>().ok())
        .unwrap_or(LIMIT);
    if count == 0 {
        return None;
    }
    let (key, metric, note) = if cpu {
        (
            "cpu_percent",
            "CPU %",
            "CPU is averaged over each process lifetime. A multithreaded process can exceed 100%.",
        )
    } else {
        (
            "rss_kib",
            "RSS MiB",
            "Resident memory includes shared pages. Adding rows can overstate usage.",
        )
    };
    let rows = observation["data"][key].as_array();
    let mut lines = vec![format!("{:>7}  {metric:>10}  Process", "PID")];
    let mut incomplete = false;
    for entry in rows.into_iter().flatten().skip(1).take(count.min(LIMIT)) {
        if let Some(line) = entry.as_str().and_then(|s| format_row(s, cpu)) {
            lines.push(line);
        } else {
            incomplete = true;
        }
    }
    if lines.len() == 1 {
        return Some(format!(
            "{metric} snapshot unavailable · try /inspect processes"
        ));
    }
    let scope = if incomplete {
        " · incomplete rows"
    } else {
        ""
    };
    lines.push(format!(
        "Top {} visible processes (limit {LIMIT}){scope} · {note}",
        lines.len() - 1
    ));
    Some(lines.join("\n"))
}

// The comm field may contain spaces. Split only the two numeric columns.
pub(super) fn parse_row(line: &str, cpu: bool) -> Option<Process<'_>> {
    let (pid, rest) = line.trim().split_once(char::is_whitespace)?;
    let pid = pid.parse::<u32>().ok()?;
    let (value, name) = rest.trim_start().split_once(char::is_whitespace)?;
    let metric = if cpu {
        let n = value.parse::<f64>().ok()?;
        if !n.is_finite() || n < 0.0 {
            return None;
        }
        Metric::CpuPercent(n)
    } else {
        Metric::RssKib(value.parse().ok()?)
    };
    Some(Process {
        pid,
        name: name.trim_start(),
        metric,
    })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum Metric {
    CpuPercent(f64),
    RssKib(u64),
}

#[derive(serde::Serialize)]
pub(super) struct Process<'a> {
    pid: u32,
    name: &'a str,
    #[serde(flatten)]
    metric: Metric,
}

#[cfg(feature = "ai")]
fn format_row(line: &str, cpu: bool) -> Option<String> {
    let Process { pid, name, metric } = parse_row(line, cpu)?;
    let amount = match metric {
        Metric::CpuPercent(n) => n,
        Metric::RssKib(n) => n as f64 / 1024.0,
    };
    Some(format!("{pid:>7}  {amount:>10.1}  {name}"))
}

#[cfg(all(test, feature = "ai"))]
mod tests {
    use crate::facts::summary;
    use serde_json::json;

    #[test]
    fn selection_units_and_scope() {
        let data = json!({"data":{"cpu_percent":["PID %CPU COMMAND"," 8 133.7 test app","9 0.2 other"],
            "rss_kib":["PID RSS COMMAND"," 9 1536 other","8 512 test app"]}});
        let answer = |q| summary("processes", q, &data);
        let cpu = answer("What is the top 1 process by CPU?").unwrap();
        assert!(
            cpu.contains("133.7  test app") && !cpu.contains("other") && cpu.contains("lifetime")
        );
        let rss = answer("List top 5 processes by memory").unwrap();
        assert!(
            rss.contains("1.5  other") && rss.contains("Top 2 visible") && rss.contains("shared")
        );
        assert!(answer("Why is Firefox using so much CPU?").is_none());
        assert!(answer("Which processes use the most CPU and RAM?").is_none());
        assert!(
            summary("processes", "Top CPU", &json!({}))
                .unwrap()
                .contains("unavailable")
        );
    }

    #[test]
    fn top_five_and_upper_bound() {
        let mut rows = vec!["PID %CPU COMMAND".to_owned()];
        rows.extend((1..=15).map(|pid| format!("{pid} 0.1 row-{pid}")));
        let data = json!({"data":{"cpu_percent":rows}});
        for n in [5, 10, 20] {
            let q = format!("What are the {n} processes using the most CPU?");
            assert_eq!(
                summary("processes", &q, &data)
                    .unwrap()
                    .matches("row-")
                    .count(),
                n.min(10)
            );
        }
    }
}
