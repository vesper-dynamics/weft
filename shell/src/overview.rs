//! Small system facts for broad overview questions. Keep an OS identity
//! lookup independent of hardware tools and never source /etc/os-release.
use crate::inspect::{read, run};
use serde_json::{Value, json};

fn distribution(contents: &str) -> Option<&str> {
    ["PRETTY_NAME=", "NAME=", "ID="].iter().find_map(|key| {
        contents.lines().find_map(|line| {
            let name = line.strip_prefix(key)?.trim();
            let clean = name
                .strip_prefix('"')
                .and_then(|n| n.strip_suffix('"'))
                .or_else(|| name.strip_prefix('\'').and_then(|n| n.strip_suffix('\'')))
                .unwrap_or(name);
            (!clean.is_empty()).then_some(clean)
        })
    })
}

fn identity() -> Value {
    let release = read("/etc/os-release").or_else(|| read("/usr/lib/os-release"));
    json!({"distribution":release.as_deref().and_then(distribution),
        "architecture":std::env::consts::ARCH, "kernel":read("/proc/sys/kernel/osrelease")})
}

pub async fn collect() -> Value {
    let mut data = identity();
    // Optional utilities should not cost us the OS and kernel observations.
    let (cpu, memory, root) = tokio::join!(
        run("lscpu", &[]),
        crate::hardware::memory(),
        run("df", &["-h", "--output=size,avail", "/"])
    );
    if let Ok(cpu) = cpu {
        for (prefix, key) in [("Model name:", "processor"), ("CPU(s):", "logical_cpus")] {
            data[key] = json!(
                cpu.lines()
                    .find_map(|l| l.strip_prefix(prefix))
                    .map(str::trim)
            );
        }
    }
    if let Ok(memory) = memory {
        for (key, path) in [
            ("kernel_total", "/kernel/MemTotal"),
            ("available", "/kernel/MemAvailable"),
            ("swap_total", "/kernel/SwapTotal"),
            ("observed_module_gib", "/physical/observed_gib"),
        ] {
            data[key] = json!(memory.pointer(path));
        }
    }
    if let Ok(root) = root
        && let Some(row) = root.lines().nth(1)
    {
        let mut fields = row.split_whitespace();
        data["root_size"] = json!(fields.next());
        data["root_available"] = json!(fields.next());
    }
    data
}

/// Only shortcut basic identification. Broader requests use the guide and
/// the actual overview, including follow-up relationships like "why?".
#[cfg(feature = "ai")]
pub fn direct(question: &str) -> Option<String> {
    let q = crate::facts::inventory_query(question)?;
    let mut words = q.split_whitespace();
    let identity_word = words
        .clone()
        .any(|w| matches!(w, "distribution" | "distro" | "os"))
        || q.contains("operating system");
    if !identity_word
        || q.contains("a distro")
        || q.contains("a distribution")
        || q.contains("an operating system")
        || words.clone().count() > 14
        || words.any(|word| {
            matches!(
                word,
                "specs"
                    | "info"
                    | "information"
                    | "overview"
                    | "hardware"
                    | "kernel"
                    | "ram"
                    | "memory"
                    | "cpu"
                    | "gpu"
                    | "packages"
                    | "install"
                    | "update"
                    | "updates"
                    | "and"
                    | "or"
            )
        })
    {
        return None;
    }
    let data = identity();
    Some(
        data["distribution"]
            .as_str()
            .map(|name| format!("{name} · from os-release"))
            .unwrap_or_else(|| "Distribution unavailable · no readable os-release identity".into()),
    )
}

#[cfg(feature = "ai")]
#[test]
fn identifies_only_declared_values() {
    assert_eq!(
        distribution("NAME=Linux\nPRETTY_NAME=\"Test Linux 42\""),
        Some("Test Linux 42")
    );
    assert_eq!(distribution("ID='sample'"), Some("sample"));
    assert_eq!(distribution("VERSION_ID=99"), None);
    assert!(direct("what distro am I running?").is_some());
    assert!(direct("what distro am I running and why?").is_none());
    assert!(direct("Is that a good distro?").is_none());
    assert!(direct("What is the distro and CPU?").is_none());
    assert!(direct("Which OS am I running?").is_some());
}

/// A broad inventory question needs a concise presentation of measured
/// values. Keep explanatory or diagnostic variants on the model path.
#[cfg(feature = "ai")]
pub fn summary(question: &str, observation: &Value) -> Option<String> {
    let q = crate::facts::inventory_query(question)?;
    let padded = format!(" {q} ");
    if !weft::skills::overview_request(&q)
        && ![
            "computer specs",
            "system info",
            "system information",
            "system overview",
            "system specs",
            "system summary",
            "system details",
            "system hardware",
            "hardware overview",
            "overview of my system",
            "overview of the system",
            "overview of this system",
            "kind of system",
            "what system am i running",
            "which system am i running",
            "what computer am i running",
            "specs of my system",
        ]
        .iter()
        .any(|phrase| padded.contains(&format!(" {phrase} ")))
    {
        return None;
    }
    if !observation["data"].is_object() {
        return Some("System overview incomplete · try /inspect system".into());
    }
    let data = observation.get("data")?;
    let field = |key: &str| data[key].as_str().unwrap_or("unknown");
    let capacity = data["observed_module_gib"]
        .as_f64()
        .filter(|n| *n > 0.)
        .map_or_else(String::new, |gb| format!("{gb} GiB observed · "));
    Some(format!(
        "{} · {} · Linux {}\nCPU   {} · {} logical CPUs\nRAM   {}{} kernel total · {} available\nSwap  {} total\nRoot  {} total · {} available",
        field("distribution"),
        field("architecture"),
        field("kernel"),
        field("processor"),
        field("logical_cpus"),
        capacity,
        field("kernel_total"),
        field("available"),
        field("swap_total"),
        field("root_size"),
        field("root_available")
    ))
}

#[cfg(feature = "ai")]
#[test]
fn scope_of_local_overview_is_explicit() {
    let data = json!({"data":{"distribution":"TestOS","kernel":"6.1","kernel_total":"31 GiB","observed_module_gib":32}});
    let answer = summary("Can you give me an overview of my system?", &data).unwrap();
    assert!(answer.contains("TestOS"));
    for question in [
        "tell me about my computer",
        "tell me about this computer",
        "tell me about my machine",
        "tell me about this machine",
        "tell me about my pc",
        "computer specs",
        "my computer specs",
    ] {
        assert_eq!(summary(question, &data), Some(answer.clone()));
    }
    assert!(summary("tell me about my computer logs", &data).is_none());
    assert_eq!(
        summary("What is my SYSTEM informATION?!", &data),
        Some(answer.clone())
    );
    assert!(summary("Is that a good distro?", &data).is_none());
    assert!(summary("Is my system information normal?", &data).is_none());
    assert!(answer.contains("32 GiB observed · 31 GiB kernel total"));
    assert!(!answer.contains("null"));
    assert!(summary("Explain why my system is slow", &data).is_none());
}
