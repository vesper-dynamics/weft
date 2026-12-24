//! Bounded local snapshots. Project only relevant names and counters. Never
//! open input event streams, connect to listeners or read process arguments.
use crate::inspect::{read, run};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};

fn attribute(device: &Path, name: &str) -> Option<String> {
    read(device.join(name).to_str()?)
}

fn joystick(device: &Path) -> Option<bool> {
    let dev = attribute(device, "dev")?;
    let (major, minor) = dev.split_once(':')?;
    let (major, minor) = (major.parse::<u32>().ok()?, minor.parse::<u32>().ok()?);
    let data = read(&format!("/run/udev/data/c{major}:{minor}"))?;
    Some(data.lines().any(|l| l == "E:ID_INPUT_JOYSTICK=1"))
}

pub fn gamepads() -> Result<Value> {
    let mut devices = BTreeMap::new();
    let mut unknown = 0;
    for (i, item) in fs::read_dir("/sys/class/input")?.enumerate() {
        ensure!(i < 2048, "input scan limit");
        let path = item?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with("event") {
            match joystick(&path) {
                Some(true) => (),
                Some(false) => continue,
                None => {
                    unknown += 1;
                    continue;
                }
            }
        } else if !name
            .strip_prefix("js")
            .is_some_and(|s| s.parse::<u16>().is_ok())
        {
            continue;
        }
        // A legacy js node and an event node can represent the same input.
        let Ok(device) = path.join("device").canonicalize() else {
            unknown += 1;
            continue;
        };
        let bus = match attribute(&device, "id/bustype").as_deref() {
            Some("0003") => "USB",
            Some("0005") => "Bluetooth",
            _ => "other/unknown",
        };
        let product = attribute(&device, "name").unwrap_or_default();
        devices.insert(
            device,
            json!({"name":product.chars().take(64).collect::<String>(),"bus":bus}),
        );
    }
    Ok(
        json!({"partial":unknown>0 || devices.len()>16,"unclassified":unknown,
        "entries":devices.into_values().take(16).collect::<Vec<_>>()}),
    )
}

pub async fn layout() -> Result<Value> {
    let tree = run(
        "lsblk",
        &["--ascii", "--output", "NAME,TYPE,SIZE,FSTYPE,MOUNTPOINTS"],
    )
    .await?;
    let mut lines = String::new();
    for line in tree.lines().take(64) {
        if lines.len() + line.len() > 3500 {
            break;
        }
        lines.push_str(line);
        lines.push('\n');
    }
    Ok(json!({"partial":lines.lines().count()<tree.lines().count(),"tree":lines}))
}

/// Temperatures in hwmon are millidegrees Celsius. Ignore alarms, limits and
/// calibration fields. Preserve device and channel names even when unfamiliar.
pub fn temperatures() -> Result<Value> {
    let mut rows = vec![];
    let mut partial = false;
    let mut fans = vec![];
    for (i, chip) in fs::read_dir("/sys/class/hwmon")?.enumerate() {
        ensure!(i < 128, "hwmon scan limit");
        let path = chip?.path();
        let name = attribute(&path, "name").unwrap_or_else(|| "unknown".into());
        let mut channels = vec![];
        for (j, file) in fs::read_dir(&path)?.enumerate() {
            ensure!(j < 2048, "hwmon channel limit");
            let file = file?.file_name().to_string_lossy().into_owned();
            if let Some(fan) = file.strip_suffix("_input")
                && fan
                    .strip_prefix("fan")
                    .is_some_and(|n| n.parse::<u16>().is_ok())
                && fans.len() < 12
                && let Some(rpm) = attribute(&path, &file).and_then(|v| v.parse::<u32>().ok())
            {
                fans.push(format!("{name:.24} · {fan}  {rpm} RPM"));
            }
            if let Some(channel) = file.strip_suffix("_input")
                && channel
                    .strip_prefix("temp")
                    .is_some_and(|n| n.parse::<u16>().is_ok())
            {
                channels.push(channel.to_owned());
            }
        }
        channels.sort();
        for ch in channels {
            if rows.len() >= 48 {
                partial = true;
                break;
            }
            let Some(temp) =
                attribute(&path, &format!("{ch}_input")).and_then(|s| s.parse::<i32>().ok())
            else {
                partial = true;
                continue;
            };
            let label = attribute(&path, &format!("{ch}_label")).unwrap_or(ch);
            rows.push(format!(
                "{name:.24} · {label:.28}  {:.1} °C",
                f64::from(temp) / 1000.0
            ));
        }
    }
    Ok(json!({"partial":partial,"temperatures":rows,"fans":fans}))
}

fn listeners(names: &str, sockets: Option<&str>) -> Value {
    let mut entries = vec![];
    for name in [
        "ollama",
        "llama-server",
        "vllm",
        "lm-studio",
        "local-ai",
        "localai",
        "text-generation",
        "llamafile",
    ] {
        let processes = names
            .lines()
            .filter(|p| p.trim().eq_ignore_ascii_case(name))
            .count();
        if processes == 0 {
            continue;
        }
        let needle = format!("\"{name}\",");
        let ports: std::collections::BTreeSet<u16> = sockets
            .unwrap_or("")
            .lines()
            .filter(|l| l.to_ascii_lowercase().contains(&needle))
            .filter_map(|l| {
                l.split_whitespace()
                    .nth(3)?
                    .rsplit_once(':')?
                    .1
                    .parse()
                    .ok()
            })
            .take(32)
            .collect();
        entries.push(json!({"name":name,"processes":processes,"visible_tcp_ports":ports}));
    }
    json!({"entries":entries,"socket_query":sockets.is_some()})
}

pub async fn servers() -> Result<Value> {
    let (names, sockets) = tokio::join!(run("ps", &["-eo", "comm="]), run("ss", &["-H", "-ltnp"]));
    Ok(listeners(&names?, sockets.ok().as_deref()))
}

#[test]
fn no_addresses_unrelated_process_names_or_guessed_ports() {
    let data = listeners(
        "ollama\nollama\nprivate-app\n",
        Some("LISTEN 0 40 127.0.0.1:1234 *:* users:((\"ollama\",pid=4,fd=7))\nLISTEN 0 40 *:9 *:*"),
    );
    assert_eq!(
        data["entries"],
        json!([{"name":"ollama","processes":2,"visible_tcp_ports":[1234]}])
    );
    assert_eq!(listeners("ollama", None)["socket_query"], false);
}
