//! Read kernel and BlueZ observations separately. A missing interface can
//! explain an unavailable query, but cannot diagnose a firmware regression.
//! Do not send serial numbers, device addresses, or paired names to a model.
use crate::inspect::{read, run};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{fs, time::Duration};
use tokio::time::timeout;

fn attribute(entry: &fs::DirEntry, name: &str) -> Option<String> {
    read(entry.path().join(name).to_str()?)
}

pub async fn usb() -> Result<Value> {
    let mut entries = Vec::new();
    let mut unreadable = 0;
    // One device can expose many interfaces. Entries with ":" are interfaces
    // and must never be added to the device count.
    for (index, item) in fs::read_dir("/sys/bus/usb/devices")?.enumerate() {
        ensure!(index < 4096, "USB inventory exceeds scan limit");
        let entry = item?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.contains(':') {
            continue;
        }
        let (Some(vendor), Some(product)) = (
            attribute(&entry, "idVendor"),
            attribute(&entry, "idProduct"),
        ) else {
            unreadable += 1;
            continue;
        };
        let id = format!("{vendor}:{product}");
        entries.push((name, id));
    }
    entries.sort_unstable();
    // A failed name lookup does not erase identities already read from sysfs.
    let labels = run("lsusb", &[]).await.ok();
    let list: Vec<_> = entries
        .iter()
        .take(32)
        .map(|(port, id)| {
            let label = labels.as_ref().and_then(|s| {
                s.lines().find_map(|line| {
                    let (_, info) = line.split_once(" ID ")?;
                    let (found, label) = info.split_once(' ')?;
                    (found == id).then(|| label.chars().take(70).collect::<String>())
                })
            });
            json!({"port":port,"id":id,"name":label})
        })
        .collect();
    Ok(
        json!({"scope":"USB devices visible in sysfs including root hubs",
        "identified":entries.len(), "unreadable":unreadable,
        "partial":unreadable > 0 || entries.len() > list.len(),
        "entries":list}),
    )
}

fn controllers() -> Result<Value> {
    let dir = match fs::read_dir("/sys/class/bluetooth") {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(json!({"class_present":false,"hci":null}));
        }
        Err(e) => return Err(e.into()),
    };
    let mut names = Vec::new();
    for item in dir {
        let name = item?.file_name().to_string_lossy().into_owned();
        if name
            .strip_prefix("hci")
            .is_some_and(|n| n.parse::<u16>().is_ok())
        {
            names.push(name);
        }
    }
    names.sort_unstable();
    Ok(json!({"class_present":true,"hci":names}))
}

fn radio_states() -> Result<Value> {
    let mut radios = Vec::new();
    for item in fs::read_dir("/sys/class/rfkill")? {
        let entry = item?;
        if attribute(&entry, "type").as_deref() == Some("bluetooth") {
            let blocked = |key| match attribute(&entry, key).as_deref() {
                Some("0") => Some(false),
                Some("1") => Some(true),
                _ => None,
            };
            radios.push(json!({"soft_blocked":blocked("soft"), "hard_blocked":blocked("hard")}));
        }
    }
    Ok(json!(radios))
}

fn count_rows(output: &str, prefix: &str) -> Option<usize> {
    let mut count = 0;
    for line in output.lines().filter(|line| !line.trim().is_empty()) {
        // Diagnostic prose can accompany a zero exit. Do not count it as a
        // record or treat an unexpected reply as a valid empty enumeration.
        let address = line.strip_prefix(prefix)?.split_whitespace().next()?;
        if address.len() != 17
            || !address
                .split(':')
                .all(|s| s.len() == 2 && u8::from_str_radix(s, 16).is_ok())
        {
            return None;
        }
        count += 1;
    }
    Some(count)
}

async fn query(program: &str, args: &[&str]) -> Option<String> {
    timeout(Duration::from_millis(1200), run(program, args))
        .await
        .ok()?
        .ok()
}

pub async fn bluetooth() -> Result<Value> {
    let kernel = controllers()?;
    let service = query(
        "systemctl",
        &[
            "show",
            "--property=ActiveState",
            "--value",
            "bluetooth.service",
        ],
    )
    .await;
    let state = service.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let mut adapters = None;
    let mut connected = None;
    // Do not request BlueZ activation as a side effect of inspecting a host.
    if state == Some("active") {
        adapters = query("bluetoothctl", &["list"])
            .await
            .and_then(|s| count_rows(&s, "Controller "));
        if adapters.is_some_and(|n| n > 0) {
            connected = query("bluetoothctl", &["devices", "Connected"])
                .await
                .and_then(|s| count_rows(&s, "Device "));
        }
    }
    Ok(
        json!({"kernel":kernel, "rfkill":radio_states().ok(), "service_active_state":state,
        "bluez_controller_count":adapters,"connected_on_default_controller":connected,
        "scope":"visible interfaces only; null is unavailable or not queried"}),
    )
}

#[cfg(feature = "ai")]
#[test]
fn bluez_errors_are_unknown_and_names_stay_private() {
    assert_eq!(
        count_rows(
            "Controller 11:22:33:44:55:66 name [default]\n",
            "Controller "
        ),
        Some(1)
    );
    assert_eq!(count_rows("", "Controller "), Some(0));
    assert_eq!(
        count_rows("No default controller available", "Device "),
        None
    );
    assert_eq!(count_rows("Device bad address", "Device "), None);
}

/// Report what each layer could observe. A missing kernel class is not a
/// successful enumeration of zero devices on the default controller.
#[cfg(feature = "ai")]
pub fn bluetooth_summary(question: &str, observation: &Value) -> Option<String> {
    let q = question
        .trim_end_matches(['?', '.', '!'])
        .to_ascii_lowercase();
    if !q.split_whitespace().all(|word| {
        matches!(
            word,
            "tell"
                | "me"
                | "about"
                | "my"
                | "bluetooth"
                | "status"
                | "the"
                | "of"
                | "what"
                | "is"
                | "show"
                | "can"
                | "you"
                | "please"
                | "give"
                | "an"
                | "overview"
                | "adapter"
                | "controller"
        )
    }) {
        return None;
    }
    let data = observation.get("data")?;
    let kernel = &data["kernel"];
    let controllers = match kernel["class_present"].as_bool() {
        Some(false) => "kernel Bluetooth class absent".into(),
        Some(true) => kernel["hci"]
            .as_array()
            .map(|list| format!("visible HCI controllers  {}", list.len()))
            .unwrap_or_else(|| "HCI count unknown".into()),
        None => "kernel state unknown".into(),
    };
    let number = |key: &str| {
        data[key]
            .as_u64()
            .map_or_else(|| "unknown".to_owned(), |n| n.to_string())
    };
    let mut out = format!(
        "Bluetooth · {controllers}\nService  {} · BlueZ controllers  {}\nConnected on the default controller  {}",
        data["service_active_state"].as_str().unwrap_or("unknown"),
        number("bluez_controller_count"),
        number("connected_on_default_controller")
    );
    if let Some(radios) = data["rfkill"].as_array() {
        for (i, radio) in radios.iter().enumerate() {
            let flag = |name: &str| match radio[name].as_bool() {
                Some(true) => "blocked",
                Some(false) => "clear",
                None => "unknown",
            };
            out.push_str(&format!(
                "\nRadio {} · hardware {} · software {}",
                i + 1,
                flag("hard_blocked"),
                flag("soft_blocked")
            ));
        }
    }
    if kernel["class_present"] == false {
        out.push_str(
            "\nNo kernel interface is visible. These observations cannot establish the cause.",
        );
    }
    Some(out)
}

#[cfg(feature = "ai")]
#[test]
fn missing_bluetooth_interfaces_do_not_imply_zero_connections() {
    let mut observation =
        json!({"data":{"kernel":{"class_present":false},"service_active_state":"inactive"}});
    let q = "tell me about my bluetooth";
    let summary = bluetooth_summary(q, &observation).unwrap();
    assert!(summary.contains("controller  unknown"));
    assert!(summary.contains("class absent"));
    assert!(bluetooth_summary("Why is my Bluetooth broken?", &observation).is_none());
    observation["data"]["connected_on_default_controller"] = json!(0);
    assert!(
        bluetooth_summary(q, &observation)
            .unwrap()
            .contains("controller  0")
    );
}
