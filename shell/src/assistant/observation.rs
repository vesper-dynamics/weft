//! Resolve a no-model local `/ask` question directly from host observers
//! without contacting any model endpoint.
use crate::{diagnostics::Metrics, inquiry::Inquiry, inspect, packages, panel};
use anyhow::{Context, Result};
use serde_json::{Value, json};

pub(super) async fn local_answer(request: &str, metrics: &mut Metrics) -> Result<Option<String>> {
    let sources = weft::skills::inventory(request);
    if sources.len() > 1 || sources == ["cpu"] {
        metrics.inspection = true;
        metrics.inventory_sources = sources.len();
        metrics.guide = Some(if sources.len() == 1 {
            "cpu"
        } else {
            "hardware"
        });
        metrics.guide_route = Some("match");
        for id in sources {
            panel::heading(&format!("Inspecting {id}"))?;
            let data = inspect::observe_for(id, Some(request))
                .await
                .unwrap_or(Value::Null);
            panel::line(&inventory_line(id, &data))?;
        }
        return Ok(Some("local hardware inventory · 0 wire bytes".into()));
    }
    let route = Inquiry::route(request, None)?;
    let Some(skill) = route.skill else {
        return Ok(None);
    };
    metrics.guide = Some(skill.id);
    metrics.guide_route = Some(if request.starts_with('@') {
        "explicit"
    } else {
        "match"
    });
    if !inspect::supports(skill.id) {
        return Ok(None);
    }
    metrics.inspection = true;
    panel::heading(&format!("Inspecting {}", skill.id))?;
    if skill.id == "system"
        && let Some(text) = crate::overview::direct(route.question)
    {
        panel::line(&text)?;
        return Ok(Some("local system identity · 0 wire bytes".into()));
    }
    let data = inspect::collect_source(skill.id)
        .await
        .unwrap_or_else(|e| json!({"source":skill.id,"unavailable":e.to_string()}));
    if let Some(text) = summarize(skill.id, route.question, &data)? {
        panel::line(&text)?;
        return Ok(Some(format!("local {} inventory · 0 wire bytes", skill.id)));
    }
    if skill.id == "boot"
        && let Some(report) = data.get("data")
    {
        panel::line(&crate::journal::headline(report))?;
    }
    Ok(None)
}

/// A failed inventory cannot support a fabricated package count.
fn summarize(id: &str, question: &str, data: &Value) -> Result<Option<String>> {
    Ok(match id {
        "system" => crate::overview::summary(question, data),
        "memory" => crate::inventory::memory(question, data)
            .or_else(|| crate::facts::capacity(question, data)),
        "graphics" => crate::inventory::graphics(question, data),
        "boot" => crate::journal::counts(question, data),
        "bluetooth" => crate::peripherals::bluetooth_summary(question, data),
        "packages" if packages::totals_request(question) => Some(
            packages::summarize(data)
                .context("package totals unavailable · try /inspect packages")?,
        ),
        _ => crate::facts::summary(id, question, data),
    })
}

#[test]
fn missing_totals_stop_before_inference() {
    let result = summarize(
        "packages",
        "How many packages are installed?",
        &json!({"unavailable":"missing"}),
    );
    assert!(result.is_err());
}

/// Describe each part independently. A missing tool must not conceal the
/// other observations or turn a partial slot inventory into a complete one.
fn inventory_line(id: &str, observation: &Value) -> String {
    let data = &observation["data"];
    match id {
        "cpu" => {
            let model = data["model"].as_str().unwrap_or("model unavailable");
            let count = data["logical_cpus"]
                .as_u64()
                .map_or("unknown".into(), |n| n.to_string());
            format!("CPU · {model} · logical CPUs {count}")
        }
        "memory" => {
            let physical = &data["physical"];
            let modules = physical["observed_gib"]
                .as_f64()
                .map_or("unavailable".into(), |n| format!("{n} GiB"));
            let scope = if physical["observed_slots_resolved"] == true {
                ""
            } else {
                " (incomplete)"
            };
            let kernel = data["kernel"]["MemTotal"].as_str().unwrap_or("unknown");
            format!("RAM · observed modules {modules}{scope} · kernel total {kernel}")
        }
        "graphics" => crate::inventory::graphics("What GPUs do I have?", observation)
            .unwrap_or_else(|| "DRM GPU inventory unavailable".into()),
        _ => format!("{id} unavailable"),
    }
}
