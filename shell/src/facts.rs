//! Render inventory observations locally. Missing or partial evidence gets
//! an explicit boundary even if inference is enabled. Leave analysis to guides.
use serde_json::Value;

/// Only inventory questions can be answered by printing a snapshot. Check
/// normalized words so "good" and "goodies" do not share an intent.
pub(crate) fn is_analytical(q: &str) -> bool {
    let mut words = q.split_whitespace().peekable();
    while let Some(word) = words.next() {
        if matches!(
            word,
            "why"
                | "explain"
                | "fix"
                | "should"
                | "good"
                | "bad"
                | "worth"
                | "better"
                | "compare"
                | "recommend"
                | "upgrade"
                | "buy"
                | "slow"
                | "bottleneck"
                | "concerning"
                | "safe"
                | "normal"
                | "enough"
                | "worse"
                | "cause"
                | "suitable"
                | "support"
                | "advice"
                | "meaning"
        ) || word.starts_with("diagnos")
            || word.starts_with("troubleshoot")
            || matches!(
                (word, words.peek().copied()),
                ("how", Some("do" | "to" | "does" | "can")) | ("can" | "could", Some("i"))
            )
        {
            return true;
        }
    }
    false
}

pub(crate) fn inventory_query(question: &str) -> Option<String> {
    let q = weft::skills::normalize(question);
    (!is_analytical(&q)).then_some(q)
}

pub fn summary(id: &str, question: &str, observation: &Value) -> Option<String> {
    let q = inventory_query(question)?;
    if id == "processes" {
        return crate::processes::summary(&q, observation);
    }
    let label = match id {
        "kernel"
            if matches!(
                q.as_str(),
                "what kernel am i running"
                    | "which kernel am i running"
                    | "what kernel do i have"
                    | "kernel release"
                    | "what is my kernel release"
            ) =>
        {
            "Kernel"
        }
        "usb" if q.contains("usb") && (q.contains("device") || q.contains("connected")) => {
            "USB devices"
        }
        "thermal" if q.contains("temp") => "Temperatures",
        "layout" => "Block devices",
        "boot_time" => "Boot duration",
        "servers" => "Inference processes",
        "gamepad" => "Game controllers",
        _ => return None,
    };
    let data = &observation["data"];
    let mut out = vec![label.to_owned()];
    if !data.is_object() {
        return Some(format!(
            "{label} · measurement unavailable or incomplete · try /inspect {id}"
        ));
    }
    let entries = || data["entries"].as_array().into_iter().flatten();
    match id {
        "kernel" => out.push(
            data["release"]
                .as_str()
                .unwrap_or("Release unavailable")
                .to_owned(),
        ),
        "layout" => out.push(data["tree"].as_str().unwrap_or("").trim_end().into()),
        "boot_time" => out.push(data["time"].as_str().unwrap_or("").trim_end().into()),
        "usb" => {
            out.push(format!(
                "{} identified in sysfs including root hubs · {} unreadable",
                data["identified"], data["unreadable"]
            ));
            for e in entries() {
                out.push(format!(
                    "  {}  {}  {}",
                    e["port"].as_str()?,
                    e["id"].as_str()?,
                    e["name"].as_str().unwrap_or("name unavailable")
                ));
            }
        }
        "gamepad" => {
            for e in entries() {
                out.push(format!(
                    "  {} · {}",
                    e["name"].as_str()?,
                    e["bus"].as_str()?
                ));
            }
            if out.len() == 1 {
                out.push("No joystick identified by js nodes or udev tags. Unrecognized hardware may still be connected.".into())
            } else {
                out.push("Linux joystick interfaces can include virtual devices.".into())
            }
        }
        "servers" => {
            for e in entries() {
                out.push(format!(
                    "  {} · {} processes · visible listening TCP ports {}",
                    e["name"].as_str()?,
                    e["processes"],
                    e["visible_tcp_ports"]
                ));
            }
            if out.len() == 1 {
                out.push("No recognized process names visible.".into())
            }
            if data["socket_query"] != true {
                out.push("Socket list unavailable.".into())
            }
            out.push("Limited process snapshot. Listener ownership may be hidden. API health and loaded models are unknown.".into());
        }
        "thermal" => {
            for row in data["temperatures"].as_array()? {
                out.push(format!("  {}", row.as_str()?));
            }
            if out.len() == 1 {
                out.push("No readable hwmon temperature channels.".into())
            } else {
                out.push("Current hwmon samples. Some devices may lack readable channels.".into())
            }
        }
        _ => return None,
    }
    if data["partial"] == true {
        out.push("Partial inventory · some entries were unreadable or omitted.".into())
    }
    Some(out.join("\n"))
}

/// Plain decimal parameter counts only. A nominal bit width is a lower
/// bound for weight storage, never a promise about context or runtime fit.
pub fn capacity(question: &str, observation: &Value) -> Option<String> {
    let q = question.to_ascii_lowercase();
    if !q.contains("quantiz") || !q.contains("model") || !q.contains("enough") {
        return None;
    }
    let mut sizes = q
        .split_whitespace()
        .filter_map(|w| w.strip_suffix('b')?.parse::<u32>().ok());
    let n = sizes.next()?;
    if !(1..=1000).contains(&n) || sizes.next().is_some() {
        return None;
    }
    let available = observation["data"]["kernel"]["MemAvailable"].as_str()?;
    let host = available.strip_suffix(" GiB")?.parse::<f64>().ok()?;
    let size = |bits: u32| {
        let weights = f64::from(n) * 1e9 * f64::from(bits) / 8. / 1073741824.;
        let delta = host - weights;
        let margin = if delta.abs() < 0.01 {
            "no measurable headroom".into()
        } else if delta > 0. {
            format!("about {delta:.2} GiB left before overhead")
        } else {
            format!("short by about {:.2} GiB before overhead", -delta)
        };
        format!("  {bits} bits · {weights:.2} GiB weights · {margin}")
    };
    Some(format!(
        "Available host RAM · {available} · {n}B parameters\n{}\n{}\nAllow extra memory for quantization metadata, KV cache and runtime buffers. Fit depends on format, context length and GPU offload.",
        size(4),
        size(8)
    ))
}

#[test]
fn inventories_preserve_uncertainty() {
    use serde_json::json;
    let usb = json!({"data":{"identified":2,"unreadable":1,"partial":true,"entries":[{"port":"1-3","id":"abcd:0123"}]}});
    let answer = summary("usb", "list usb devices", &usb).unwrap();
    assert!(answer.contains("Partial") && answer.contains("abcd:0123"));
    assert!(summary("usb", "why are USB devices slow?", &usb).is_none());
    assert!(
        summary("gamepad", "gamepad?", &json!({"unavailable":"missing"}))
            .unwrap()
            .contains("unavailable")
    );
    let memory = json!({"data":{"kernel":{"MemAvailable":"12 GiB"}}});
    let answer = capacity("enough memory for a 32B quantized model?", &memory).unwrap();
    assert!(
        answer.contains("14.90 GiB") && answer.contains("29.80 GiB") && answer.contains("12 GiB")
    );
    assert!(answer.contains("short by about 2.90 GiB"));
    let memory = json!({"data":{"kernel":{"MemAvailable":"24 GiB"}}});
    let answer = capacity("enough memory for a 32B quantized model?", &memory).unwrap();
    assert!(answer.contains("9.10 GiB left") && answer.contains("short by about 5.80 GiB"));
    assert!(capacity("enough for a 7B or 32B quantized model?", &memory).is_none());
}
