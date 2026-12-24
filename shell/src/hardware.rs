//! Project attribute allowlists only. Raw DMI and udev data can include
//! serial numbers, UUIDs and hardware addresses unrelated to the question.
use crate::inspect::{read, run};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn dimms(properties: &str) -> Value {
    let mut slots = BTreeMap::<usize, BTreeMap<&str, &str>>::new();
    for line in properties.lines() {
        let Some((slot, pair)) = line
            .strip_prefix("MEMORY_DEVICE_")
            .and_then(|s| s.split_once('_'))
        else {
            continue;
        };
        let (Ok(index), Some((field, value))) = (slot.parse(), pair.split_once('=')) else {
            continue;
        };
        if matches!(
            field,
            "PRESENT"
                | "SIZE"
                | "SPEED_MTS"
                | "CONFIGURED_SPEED_MTS"
                | "TYPE"
                | "LOCATOR"
                | "PART_NUMBER"
        ) {
            slots.entry(index).or_default().insert(field, value);
        }
    }
    let mut modules = Vec::new();
    let mut empty = 0;
    let mut total = 0u64;
    for (&index, slot) in &slots {
        if slot.get("PRESENT") == Some(&"0") {
            empty += 1;
            continue;
        }
        let Some(size) = slot
            .get("SIZE")
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|b| *b > 0)
        else {
            continue;
        };
        let Some(sum) = total.checked_add(size) else {
            return Value::Null;
        };
        total = sum;
        modules.push(json!({
            "slot_index":index,"locator":slot.get("LOCATOR"),"type":slot.get("TYPE"),
            "part":slot.get("PART_NUMBER"),"capacity_bytes":size,
            "smbios_speed_MT_s":slot.get("SPEED_MTS"),
            "configured_MT_s":slot.get("CONFIGURED_SPEED_MTS")
        }));
    }
    let covered = slots.len() == modules.len() + empty && slots.keys().copied().eq(0..slots.len());
    json!({"source":"SMBIOS via udev","observed_slots":slots.len(),"empty":empty,
        "observed_gib":total as f64/1073741824.,"modules":modules,"observed_slots_resolved":covered && !slots.is_empty()})
}

/// Capacity questions need no device identifiers, rates or per-slot dumps.
/// Empty and partial inventories must never be reported as zero installed RAM.
pub(crate) fn capacity(memory: &Value) -> Value {
    let physical = &memory["physical"];
    let observed = physical["observed_gib"].as_f64().filter(|n| *n > 0.0);
    json!({
        "kernel":{"MemTotal":memory["kernel"]["MemTotal"]},
        "physical":{
            "source":physical["source"],
            "observed_gib":observed,
            "observed_slots_resolved":observed.is_some() && physical["observed_slots_resolved"] == true
        }
    })
}

#[test]
fn capacity_omits_transfer_rates_and_preserves_gaps() {
    let memory = json!({
        "physical":{"observed_gib":32,"observed_slots_resolved":false,
                    "modules":[{"configured_MT_s":"4800","part":"private"}]},
        "kernel":{"MemTotal":"30 GiB","MemAvailable":"10 GiB"}
    });
    let data = capacity(&memory);
    assert_eq!(data["physical"]["observed_gib"], 32.0);
    assert_eq!(data["physical"]["observed_slots_resolved"], false);
    assert_eq!(data["kernel"]["MemTotal"], "30 GiB");
    assert!(!data.to_string().contains("4800"));
    assert!(capacity(&json!({}))["physical"]["observed_gib"].is_null());
}

pub async fn memory() -> Result<Value> {
    let s = read("/proc/meminfo").context("no memory counters")?;
    let mut result = BTreeMap::new();
    for line in s.lines() {
        let mut fields = line.split_whitespace();
        if let Some(key @ ("MemTotal:" | "MemAvailable:" | "SwapTotal:" | "SwapFree:")) =
            fields.next()
        {
            let kb: f64 = fields.next().context("missing value")?.parse()?;
            result.insert(
                key.trim_end_matches(':'),
                format!("{:.2} GiB", kb / 1048576.),
            );
        }
    }
    let physical = run(
        "udevadm",
        &[
            "info",
            "--query=property",
            "--path=/sys/devices/virtual/dmi/id",
        ],
    )
    .await
    .ok()
    .map(|s| dimms(&s));
    Ok(json!({"kernel":result,"physical":physical}))
}

pub async fn devices(class: &str) -> Result<Value> {
    let mut list = Vec::new();
    let entries = match std::fs::read_dir(format!("/sys/class/{class}")) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(json!({"class":class,"present":false}));
        }
        Err(e) => return Err(e.into()),
    };
    let pci = if matches!(class, "drm" | "net") {
        run("lspci", &["-Dnn"]).await.ok()
    } else {
        None
    };
    for (index, entry) in entries.enumerate() {
        ensure!(index < 128, "device inventory incomplete");
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if class == "drm"
            && !name
                .strip_prefix("card")
                .is_some_and(|n| n.parse::<u32>().is_ok())
        {
            continue;
        }
        let path = format!("/sys/class/{class}/{name}");
        let properties = read(&format!("{path}/device/uevent")).unwrap_or_default();
        let fields: BTreeMap<_, _> = properties
            .lines()
            .filter_map(|l| l.split_once('='))
            .filter(|(k, _)| matches!(*k, "PCI_ID" | "DRIVER" | "PCI_SLOT_NAME"))
            .collect();
        let identity = fields.get("PCI_SLOT_NAME").and_then(|bus| {
            pci.as_ref()?
                .lines()
                .find(|l| l.split_whitespace().next() == Some(*bus))
        });
        let mut record = json!({"name":name,"hardware":fields,"pci":identity});
        if class == "drm" {
            for attr in [
                "mem_info_vram_total",
                "mem_info_vram_used",
                "gpu_busy_percent",
            ] {
                record[attr] = json!(read(&format!("{path}/device/{attr}")));
            }
            record["connected_outputs"] = json!(
                std::fs::read_dir("/sys/class/drm")?
                    .flatten()
                    .filter_map(|e| e.file_name().into_string().ok())
                    .filter(|s| s.starts_with(&format!("{name}-"))
                        && read(&format!("/sys/class/drm/{s}/status")).as_deref()
                            == Some("connected"))
                    .collect::<Vec<_>>()
            );
        }
        if class == "net" {
            record["link"] = json!(read(&format!("{path}/operstate")));
        }
        list.push(record);
    }
    Ok(json!({"class":class,"present":true,"entries":list}))
}

pub fn environment() -> Value {
    let keys = ["XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP", "DESKTOP_SESSION"];
    let data: BTreeMap<_, _> = keys
        .into_iter()
        .filter_map(|k| Some((k, std::env::var(k).ok()?)))
        .collect();
    json!({"launch_environment":data})
}

#[test]
fn reports_speed_fields_separately_without_serials() {
    let v = dimms(
        "MEMORY_DEVICE_0_SIZE=8589934592\nMEMORY_DEVICE_0_SPEED_MTS=4200\nMEMORY_DEVICE_0_CONFIGURED_SPEED_MTS=5200\nMEMORY_DEVICE_0_SERIAL_NUMBER=private\nMEMORY_DEVICE_1_PRESENT=0",
    );
    assert_eq!(v["modules"][0]["configured_MT_s"], "5200");
    assert_eq!(v["modules"][0]["smbios_speed_MT_s"], "4200");
    assert_eq!(v["observed_gib"], 8.);
    assert!(!v.to_string().contains("private"));
}
