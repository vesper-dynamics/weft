//! Collect one bounded answer before local inference. Model text never
//! selects argv. Share the projection between real and synthetic samples.
use crate::inspect::run;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::time::Duration;
use weft::skills::{Diagnostic, Ranking};

/// Explicit local form available in the standalone shell. Map only fixed
/// names and bounded counts to collectors, never user-provided arguments.
pub(super) fn parse(args: &str) -> Result<Diagnostic> {
    let words = args.split_whitespace().collect::<Vec<_>>();
    Ok(match words.as_slice() {
        ["packages"] => Diagnostic::Packages,
        ["root"] => Diagnostic::RootSpace,
        ["boot"] => Diagnostic::BootCounts,
        ["temperatures"] => Diagnostic::Temperatures,
        [metric @ ("cpu" | "memory"), rest @ ..] if rest.len() <= 1 => {
            let limit = rest.first().unwrap_or(&"5").parse::<u8>()?;
            ensure!((1..=10).contains(&limit), "expected 1–10 processes");
            Diagnostic::Processes {
                by: if *metric == "cpu" {
                    Ranking::Cpu
                } else {
                    Ranking::Resident
                },
                limit,
            }
        }
        _ => {
            anyhow::bail!("use /inspect measure packages|root|boot|temperatures|cpu [N]|memory [N]")
        }
    })
}

/// Display the complete local result before inference. The model may add
/// interpretation, but a provider failure cannot erase a valid measurement.
pub(super) async fn collect(query: Diagnostic) -> Result<Value> {
    let data = observe(query).await?;
    for line in rows(query, &data)? {
        crate::panel::line(&format!("  • {line}"))?;
    }
    Ok(data)
}

async fn observe(query: Diagnostic) -> Result<Value> {
    #[cfg(all(test, feature = "ai"))]
    if let Some(raw) = crate::replay::observation(query.source()) {
        return project(query, &raw);
    }
    let raw = tokio::time::timeout(Duration::from_secs(5), sample(query)).await??;
    project(query, &raw)
}

async fn sample(query: Diagnostic) -> Result<Value> {
    Ok(match query {
        Diagnostic::Packages => crate::packages::inventory().await?,
        Diagnostic::Temperatures => {
            tokio::task::spawn_blocking(crate::devices::temperatures).await??
        }
        Diagnostic::RootSpace => {
            Value::String(run("df", &["-B1", "--output=size,used,avail,pcent", "/"]).await?)
        }
        Diagnostic::BootCounts => Value::String(
            run(
                "journalctl",
                &[
                    "--boot=0",
                    "--priority=warning",
                    "--lines=41",
                    "--no-pager",
                    "--output=json",
                    "--output-fields=PRIORITY",
                ],
            )
            .await?,
        ),
        Diagnostic::Processes { by, .. } => {
            let columns = match by {
                Ranking::Cpu => ["-eo", "pid,pcpu,comm", "--sort=-pcpu"],
                Ranking::Resident => ["-eo", "pid,rss,comm", "--sort=-rss"],
            };
            Value::String(run("ps", &columns).await?)
        }
    })
}

fn project(query: Diagnostic, raw: &Value) -> Result<Value> {
    let text = || raw.as_str().context("expected text sample");
    match query {
        Diagnostic::RootSpace => root_space(text()?),
        Diagnostic::BootCounts => boot_counts(text()?),
        Diagnostic::Processes { by, limit } => ranking(text()?, by, limit),
        Diagnostic::Packages => {
            let installed = raw["installed"].as_u64().context("missing package count")?;
            let manager = raw["manager"].as_str().context("missing package manager")?;
            let mut data = json!({"manager": manager, "installed": installed});
            if let (Some(explicit), Some(deps)) =
                (raw["explicit"].as_u64(), raw["dependencies"].as_u64())
            {
                ensure!(
                    explicit.checked_add(deps) == Some(installed),
                    "inconsistent package totals"
                );
                data["explicit"] = json!(explicit);
                data["dependencies"] = json!(deps);
            }
            Ok(data)
        }
        Diagnostic::Temperatures => {
            let rows = raw["temperatures"].as_array().context("missing sensors")?;
            ensure!(!rows.is_empty(), "no readable temperature sensors");
            Ok(json!({
                "temperatures": &rows[..rows.len().min(12)],
                "partial": rows.len() > 12 || raw["partial"] != false,
            }))
        }
    }
}

/// Binary units, rounded half-up to a hundredth without floating-point
/// conversions. Widen before multiplication, including for u64::MAX.
fn hundredths(amount: u64, divisor: u128) -> String {
    let scaled = (u128::from(amount) * 100 + divisor / 2) / divisor;
    format!("{}.{:02}", scaled / 100, scaled % 100)
}

fn root_space(sample: &str) -> Result<Value> {
    let mut lines = sample.lines().skip(1);
    let fields: Vec<_> = lines
        .next()
        .context("missing root usage")?
        .split_whitespace()
        .collect();
    ensure!(
        fields.len() == 4 && lines.next().is_none(),
        "invalid root usage"
    );
    // Filesystem reservations mean available space can differ from size minus used.
    let total = fields[0].parse::<u64>()?;
    let used = fields[1].parse::<u64>()?;
    let available = fields[2].parse::<u64>()?;
    let percent = fields[3]
        .strip_suffix('%')
        .context("missing percent")?
        .parse::<u64>()?;
    Ok(json!({
        "mount": "/",
        "total_bytes": total, "used_bytes": used, "available_bytes": available,
        "total_gib": hundredths(total, 1 << 30),
        "used_gib": hundredths(used, 1 << 30),
        "available_gib": hundredths(available, 1 << 30),
        "used_percent": percent,
    }))
}

fn boot_counts(sample: &str) -> Result<Value> {
    let mut errors = 0;
    let mut warnings = 0;
    let mut unreadable = 0;
    for line in sample.lines().rev().take(40) {
        let record: Value = serde_json::from_str(line)?;
        match record["PRIORITY"].as_str() {
            Some("0" | "1" | "2" | "3") => errors += 1,
            Some("4") => warnings += 1,
            _ => unreadable += 1,
        }
    }
    let older = sample.lines().count() > 40;
    Ok(json!({
        "scope": "current boot, visible priority 0–4, latest 40 entries",
        "sampled": errors + warnings + unreadable,
        "error_or_higher": errors,
        "warning_only": warnings,
        "unreadable": unreadable,
        "older_entries_exist": older,
        "partial": older || unreadable > 0,
    }))
}

fn ranking(sample: &str, by: Ranking, limit: u8) -> Result<Value> {
    ensure!((1..=10).contains(&limit), "invalid process limit");
    let mut ranked = Vec::new();
    let mut partial = false;
    for line in sample.lines().skip(1).take(usize::from(limit)) {
        if let Some(row) = crate::processes::parse_row(line, by == Ranking::Cpu) {
            let mut item = json!(row);
            if let Some(kib) = item["rss_kib"].as_u64() {
                item["rss_mib"] = json!(hundredths(kib, 1024));
            }
            ranked.push(item);
        } else {
            partial = true;
        }
    }
    ensure!(!ranked.is_empty(), "process ranking unavailable");
    // Keep equal readings in sample order. Compare original values, since
    // distinct RSS readings can have the same two-decimal representation.
    ranked.sort_by(|a, b| match by {
        Ranking::Cpu => b["cpu_percent"]
            .as_f64()
            .partial_cmp(&a["cpu_percent"].as_f64())
            .unwrap_or(std::cmp::Ordering::Equal),
        Ranking::Resident => b["rss_kib"].as_u64().cmp(&a["rss_kib"].as_u64()),
    });
    Ok(json!({
        "scope": "visible processes",
        "limit": limit,
        "ranked": ranked,
        "partial": partial,
    }))
}

fn rows(query: Diagnostic, data: &Value) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    match query {
        Diagnostic::Packages => {
            let manager = data["manager"].as_str().context("missing manager")?;
            lines.push(format!(
                "{manager} · {} installed packages",
                data["installed"]
            ));
            if data.get("explicit").is_some() {
                lines.push(format!(
                    "{} explicit · {} dependencies",
                    data["explicit"], data["dependencies"]
                ));
            }
        }
        Diagnostic::RootSpace => {
            for field in ["total", "used", "available"] {
                let number = data[format!("{field}_gib")]
                    .as_str()
                    .context("missing size")?;
                lines.push(format!("/ · {field} {number} GiB"));
            }
            // Preserve df's percentage, which takes reserved space into account.
            lines.push(format!("/ · {}% used", data["used_percent"]));
        }
        Diagnostic::Processes { by, .. } => {
            for row in data["ranked"].as_array().context("missing process rows")? {
                let value = match by {
                    Ranking::Cpu => format!(
                        "{:.1}% CPU",
                        row["cpu_percent"].as_f64().context("missing CPU")?
                    ),
                    Ranking::Resident => format!(
                        "{} MiB RSS",
                        row["rss_mib"].as_str().context("missing RSS")?
                    ),
                };
                let name = row["name"].as_str().context("missing process name")?;
                lines.push(format!("PID {} · {value} · {name}", row["pid"]));
            }
        }
        Diagnostic::BootCounts => {
            lines.push(format!(
                "Current boot · {} visible entries sampled",
                data["sampled"]
            ));
            lines.push(format!(
                "{} error or higher · {} warning · {} unreadable",
                data["error_or_higher"], data["warning_only"], data["unreadable"]
            ));
            if data["older_entries_exist"] == true {
                lines.push("Older entries excluded".into());
            }
        }
        Diagnostic::Temperatures => {
            for row in data["temperatures"]
                .as_array()
                .context("missing readings")?
            {
                lines.push(row.as_str().context("missing sensor label")?.to_owned());
            }
        }
    }
    if data["partial"] == true {
        lines.push("Partial sample".into());
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_space_and_unavailable_samples() {
        let root = root_space("header\n10737418240 1073741824 8589934592 12%").unwrap();
        assert_eq!(root["available_gib"], "8.00");
        assert_eq!(root["used_percent"], 12);
        assert!(root_space("header\n1 1 - 100%").is_err());
        assert!(project(Diagnostic::Temperatures, &json!({"temperatures":[]})).is_err());
        let inconsistent = json!({
            "manager": "pacman", "installed": 1, "explicit": 1, "dependencies": 1
        });
        assert!(project(Diagnostic::Packages, &inconsistent).is_err());
    }

    #[test]
    fn counts_only_the_latest_visible_priorities() {
        let sample = "{\"PRIORITY\":\"1\"}\n".repeat(40)
            + "{\"PRIORITY\":\"4\",\"MESSAGE\":\"private\"}\n{}\n";
        let data = boot_counts(&sample).unwrap();
        assert_eq!(data["error_or_higher"], 38);
        assert_eq!(data["warning_only"], 1);
        assert_eq!(data["unreadable"], 1);
        assert_eq!(data["older_entries_exist"], true);
        assert!(!data.to_string().contains("private"));
        assert!(boot_counts("invalid").is_err());
    }

    #[test]
    fn binary_units_and_comparisons_use_raw_numbers() {
        assert_eq!(hundredths(128, 1024), "0.13");
        assert_eq!(hundredths(u64::MAX, 1024), "18014398509481984.00");
        let data = ranking("header\n9 1000 small\n8 1001 larger", Ranking::Resident, 2).unwrap();
        assert_eq!(data["ranked"][0]["pid"], 8);
        assert_eq!(data["ranked"][0]["rss_mib"], "0.98");
        assert_eq!(data["ranked"][1]["rss_mib"], "0.98");
    }

    #[test]
    fn ranking_preserves_spaces_units_and_requested_bound() {
        let sample = "header\n9 NaN missing\n1 234.5 test app\n3 1.0 other";
        let data = ranking(sample, Ranking::Cpu, 2).unwrap();
        assert_eq!(
            data["ranked"],
            json!([{"pid": 1, "name": "test app", "cpu_percent": 234.5}])
        );
        assert_eq!(data["partial"], true);
        assert!(ranking(sample, Ranking::Cpu, 11).is_err());
    }
}
