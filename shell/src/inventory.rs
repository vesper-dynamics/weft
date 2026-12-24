//! Answer narrow questions from the current observation, without a model
//! doing arithmetic or inferring usage from allocated memory. A broader
//! question still goes to the selected guide with the observed fields.
use serde_json::Value;

fn gib(bytes: u64) -> String {
    let value = bytes as f64 / 1_073_741_824.0;
    if bytes > 0 && value < 0.01 {
        return "<0.01 GiB".into();
    }
    let rounded = format!("{value:.2}");
    format!(
        "{} GiB",
        rounded.trim_end_matches('0').trim_end_matches('.')
    )
}

fn number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_str()?.parse().ok())
}

pub fn memory(question: &str, observation: &Value) -> Option<String> {
    let q = crate::facts::inventory_query(question)?;
    let words = || q.split_whitespace();
    let local_scope = words().any(|w| {
        matches!(
            w,
            "my" | "this" | "i" | "installed" | "here" | "local" | "host" | "machine"
        )
    }) || words().count() <= 4;
    if !local_scope
        || matches!(
            q.as_str(),
            "what is ram" | "what is memory" | "what is a dimm" | "what is a memory module"
        )
        || !words().any(|w| {
            matches!(
                w,
                "ram" | "memory" | "dimm" | "dimms" | "memtotal" | "memavailable"
            )
        })
        || !words().any(|w| {
            matches!(
                w,
                "what" | "which" | "show" | "list" | "tell" | "much" | "many"
            )
        })
        || words().any(|w| {
            matches!(
                w,
                "speed"
                    | "swap"
                    | "overclock"
                    | "tune"
                    | "timings"
                    | "process"
                    | "processes"
                    | "model"
                    | "leak"
                    | "cache"
                    | "percent"
                    | "application"
                    | "uses"
                    | "macbook"
                    | "iphone"
                    | "ipad"
                    | "ps5"
                    | "xbox"
                    | "windows"
            )
        })
    {
        return None;
    }
    if !observation["data"].is_object() {
        return Some("RAM inventory unavailable or incomplete · try /inspect memory".into());
    }
    let data = observation.get("data")?;
    let physical = &data["physical"];
    let kernel = &data["kernel"];
    let field = |key: &str| kernel[key].as_str().unwrap_or("unknown");
    let mut rows = vec![];
    if let Some(modules) = physical["modules"].as_array().filter(|v| !v.is_empty()) {
        let size = physical["observed_gib"].as_f64()?;
        rows.push(format!(
            "Observed modules · {size} GiB across {} slots",
            modules.len()
        ));
        for module in modules {
            let text = |key: &str| module[key].as_str().unwrap_or("unknown");
            rows.push(format!(
                "  {} · {} · {} · {} · configured {} MT/s · SMBIOS {} MT/s",
                text("locator"),
                gib(number(&module["capacity_bytes"])?),
                text("type"),
                text("part"),
                text("configured_MT_s"),
                text("smbios_speed_MT_s")
            ));
        }
        if physical["observed_slots_resolved"] != true {
            rows.push("Some slot information is incomplete.".into());
        }
    } else {
        rows.push("Module inventory unavailable.".into());
    }
    rows.push(format!(
        "RAM   {} kernel total · {} available",
        field("MemTotal"),
        field("MemAvailable")
    ));
    rows.push(format!(
        "Swap  {} total · {} free",
        field("SwapTotal"),
        field("SwapFree")
    ));
    Some(rows.join("\n"))
}

pub fn graphics(question: &str, observation: &Value) -> Option<String> {
    let q = crate::facts::inventory_query(question)?;
    let words = || q.split_whitespace();
    let identity = (words().any(|w| matches!(w, "gpu" | "gpus"))
        || q.contains("graphics card")
        || q.contains("video card"))
        && (q.contains("do i have")
            || q.contains("in this computer")
            || q.contains("in my computer")
            || q.contains("in this system")
            || q.contains("installed")
            || q.starts_with("list ")
            || q.starts_with("show "))
        && !words().any(|w| {
            matches!(
                w,
                "vram" | "uses" | "using" | "inference" | "temperature" | "workload" | "programs"
            )
        });
    let capacity = matches!(
        q.as_str(),
        "how much vram does my gpu have"
            | "how much vram do i have"
            | "how much vram does each gpu have"
    );
    if !capacity
        && !identity
        && !matches!(
            q.as_str(),
            "are they both being used"
                | "are both being used"
                | "are they both in use"
                | "are they being used"
                | "are they in use"
                | "which one is being used"
                | "is it being used"
                | "are both gpus being used"
                | "are both gpus in use"
                | "gpu usage"
                | "gpu utilization"
        )
    {
        return None;
    }
    let Some(cards) = observation["data"]["entries"].as_array() else {
        return Some("DRM GPU inventory unavailable or incomplete · try /inspect graphics".into());
    };
    if cards.is_empty() {
        return Some("No DRM cards observed. GPU activity and capacity are unknown.".into());
    }
    let mut rows = vec![];
    for card in cards {
        let name = card["name"].as_str()?;
        let slot = card["hardware"]["PCI_SLOT_NAME"]
            .as_str()
            .unwrap_or("slot unknown");
        let size = |key: &str| number(&card[key]).map_or_else(|| "unknown".to_owned(), gib);
        let total = size("mem_info_vram_total");
        let used = size("mem_info_vram_used");
        if identity {
            let label = card["pci"]
                .as_str()
                .and_then(|line| line.strip_prefix(slot))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| card["hardware"]["PCI_ID"].as_str())
                .unwrap_or("product unknown");
            let driver = card["hardware"]["DRIVER"].as_str().unwrap_or("unknown");
            rows.push(format!(
                "{name} · {slot} · {label} · driver {driver} · VRAM {total}"
            ));
            continue;
        }
        let busy = number(&card["gpu_busy_percent"])
            .filter(|v| *v <= 100)
            .map_or_else(|| "activity unknown".into(), |n| format!("{n}% busy"));
        rows.push(format!(
            "{name} · {slot} · {busy} · VRAM {total} total · {used} allocated"
        ));
    }
    if !capacity && !identity {
        rows.push("One sample only. A zero reading can miss bursts. These counters cannot identify a workload.".into());
    }
    if identity {
        rows.push("Visible DRM cards only. A PCI family may cover multiple models.".into());
    }
    Some(rows.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_physical_kernel_and_available_memory_separate() {
        let data = json!({"data":{"physical":{"observed_gib":32, "modules":[
            {"locator":"A2","capacity_bytes":34359738368_u64,"configured_MT_s":"6000","smbios_speed_MT_s":"4800"}]},
            "kernel":{"MemTotal":"30 GiB","MemAvailable":"18 GiB"}}});
        let text = memory("What RAM is in my computer?", &data).unwrap();
        assert!(text.contains("A2 · 32 GiB"));
        assert_eq!(
            memory("tell me about the ram in this computer.", &data),
            Some(text.clone())
        );
        assert!(memory("What RAM speed should I use?", &data).is_none());
        assert!(text.contains("configured 6000 MT/s · SMBIOS 4800 MT/s"));
        assert!(text.contains("30 GiB kernel total · 18 GiB available"));
        assert!(text.contains("incomplete"));
        assert!(memory("What RAM should I buy?", &data).is_none());
        assert!(memory("What is RAM?", &data).is_none());
    }

    #[test]
    fn graphics_identity_uses_the_observed_family() {
        let data = json!({"data":{"entries":[{"name":"card7", "hardware":{"PCI_SLOT_NAME":"0000:04:00.0", "DRIVER":"driver-x"},
            "pci":"0000:04:00.0 Test Graphics Family"}]}});
        let answer = graphics("Which GPUs do I have?", &data).unwrap();
        assert!(answer.contains("Test Graphics Family · driver driver-x"));
        assert!(graphics("Are my GPUs good?", &data).is_none());
    }

    #[test]
    fn missing_counters_are_distinct_from_zero() {
        let data = json!({"data":{"entries":[
            {"name":"card0","mem_info_vram_total":"25769803776","gpu_busy_percent":"0"},
            {"name":"card1","mem_info_vram_total":"2147483648","gpu_busy_percent":null}]}});
        let text = graphics("Are they both being used?", &data).unwrap();
        assert!(text.contains("0% busy · VRAM 24 GiB total"));
        assert!(text.contains("activity unknown · VRAM 2 GiB total"));
        assert!(graphics("Which GPU runs inference?", &data).is_none());
    }
}
