//! Fixed, local observations. No shell expansion, model-specified argv, home
//! directory or inherited pager. Summarize inventories before model transport.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeMap, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};

pub(crate) async fn run(program: &str, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(format!("/usr/bin/{program}"));
    cmd.args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut child = cmd.spawn()?;
    let mut result = String::new();
    let limit = 1 << 20;
    child
        .stdout
        .take()
        .context("no pipe")?
        .take(limit + 1)
        .read_to_string(&mut result)
        .await?;
    ensure!(
        result.len() <= limit as usize,
        "{program} inventory incomplete"
    );
    ensure!(child.wait().await?.success(), "{program} query failed");
    Ok(result)
}

fn service_join(enabled: &str, running: &str) -> Value {
    let states: BTreeMap<_, _> = running
        .lines()
        .filter_map(|line| {
            let mut cols = line.split_whitespace();
            Some((cols.next()?, cols.nth(1)?))
        })
        .collect();
    let mut inactive = Vec::new();
    let mut unknown = Vec::new();
    let mut active = 0;
    for name in enabled.lines().filter_map(|l| l.split_whitespace().next()) {
        match states.get(name) {
            Some(&"active") => active += 1,
            Some(status) => inactive.push(format!("{name} {status}")),
            None => unknown.push(name),
        }
    }
    json!({"scope":"enabled services","active":active,"not_active":inactive,"unknown":unknown})
}

async fn services() -> Result<Value> {
    let files = run(
        "systemctl",
        &[
            "list-unit-files",
            "--type=service",
            "--state=enabled,enabled-runtime",
            "--no-legend",
            "--no-pager",
            "--full",
        ],
    )
    .await?;
    let runtime = run(
        "systemctl",
        &[
            "list-units",
            "--type=service",
            "--all",
            "--plain",
            "--no-legend",
            "--no-pager",
            "--full",
        ],
    )
    .await?;
    Ok(service_join(&files, &runtime))
}

pub(crate) fn read(path: &str) -> Option<String> {
    use std::io::Read;
    let mut s = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(32769)
        .read_to_string(&mut s)
        .ok()?;
    (s.len() <= 32768).then(|| s.trim().to_owned())
}

async fn collect(id: &str, question: Option<&str>) -> Result<Value> {
    match id {
        "packages" => crate::packages::inventory().await,
        "services" => services().await,
        "memory" => crate::hardware::memory().await,
        "desktop" => Ok(crate::hardware::environment()),
        "filesystem" => Ok(json!({"root":run("df",&["-hT","/"]).await?})),
        "audio" => Ok(json!({"cards":read("/proc/asound/cards")})),
        "governor" => Ok(
            json!({"cpu0":read("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor"),"driver":read("/sys/devices/system/cpu/cpu0/cpufreq/scaling_driver")}),
        ),
        "power" => Ok(
            json!({"power_sources":std::fs::read_dir("/sys/class/power_supply")?.take(32).flatten().filter_map(|e|e.file_name().into_string().ok()).collect::<Vec<_>>()}),
        ),
        "thermal" => crate::devices::temperatures(),
        "layout" => crate::devices::layout().await,
        "gamepad" => crate::devices::gamepads(),
        "servers" => crate::devices::servers().await,
        "boot_time" => Ok(json!({"time":run("systemd-analyze", &["time","--no-pager"]).await?})),
        "displays" => crate::hardware::devices("drm").await,
        "kernel" => Ok(
            json!({"release":read("/proc/sys/kernel/osrelease"),"loaded_module_count":read("/proc/modules").map(|s|s.lines().count())}),
        ),
        "bluetooth" => crate::peripherals::bluetooth().await,
        "network" => crate::hardware::devices("net").await,
        "graphics" => crate::hardware::devices("drm").await,
        "firmware" => Ok([
            "board_vendor",
            "board_name",
            "bios_version",
            "bios_vendor",
            "bios_date",
        ]
        .into_iter()
        .map(|k| (k.to_owned(), json!(read(&format!("/sys/class/dmi/id/{k}")))))
        .collect()),
        "cpu" => Ok(crate::processor::topology(&run("lscpu", &[]).await?)),
        "system" => Ok(crate::overview::collect().await),
        "storage" => {
            Ok(json!({"disks":run("lsblk",&["-b","-d","-n","-o","NAME,SIZE,TYPE,MODEL"]).await?}))
        }
        "usb" => crate::peripherals::usb().await,
        "processes" => Ok(crate::processes::collect().await),
        "boot" => crate::journal::warnings(question).await,
        _ => bail!("no automatic inspection for this guide"),
    }
}

/// Built-in read-only host observers explicitly granted by the shell host.
pub const SUPPORTED: &[&str] = &[
    "packages",
    "services",
    "memory",
    "desktop",
    "filesystem",
    "audio",
    "governor",
    "power",
    "thermal",
    "layout",
    "gamepad",
    "servers",
    "boot_time",
    "displays",
    "kernel",
    "bluetooth",
    "network",
    "graphics",
    "firmware",
    "cpu",
    "system",
    "storage",
    "usb",
    "processes",
    "boot",
];

pub fn supports(id: &str) -> bool {
    // New guide files are inert until the host explicitly grants an observer.
    SUPPORTED.contains(&id)
}

#[cfg(feature = "ai")]
pub async fn collect_source(id: &str) -> Result<Value> {
    snapshot(id, None).await
}

async fn snapshot(id: &str, question: Option<&str>) -> Result<Value> {
    #[cfg(all(test, feature = "ai"))]
    if let Some(data) = crate::replay::observation(id) {
        return Ok(json!({"source":id,"data":data}));
    }
    let data = timeout(Duration::from_secs(5), collect(id, question)).await??;
    Ok(json!({"source":id,"data":data}))
}

pub async fn observe(id: &str) -> Result<Value> {
    observe_for(id, None).await
}

pub async fn observe_for(id: &str, question: Option<&str>) -> Result<Value> {
    let mut data = snapshot(id, question).await?;
    if let Some(query) = question
        && id == "services"
    {
        weft::context::EvidenceFocus::new(query, "").select(&mut data, 12);
    }
    if id == "memory"
        && let Some(query) = question
        && (weft::skills::inventory(query).contains(&"memory")
            || weft::skills::refresh_inventory(query, &["memory"]))
    {
        data["data"] = crate::hardware::capacity(&data["data"]);
    }
    let (value, _) = weft::context::compact_observation(&data, 5600).map_err(anyhow::Error::msg)?;
    Ok(value)
}

#[test]
fn preset_is_not_runtime_state() {
    let value = service_join(
        "a.service enabled disabled\nb.service enabled enabled\nc.service enabled disabled",
        "a.service loaded active running\nb.service loaded failed failed",
    );
    assert_eq!(value["active"], 1);
    assert_eq!(value["not_active"], json!(["b.service failed"]));
    assert_eq!(value["unknown"], json!(["c.service"]));
}
