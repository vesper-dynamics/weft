//! Extract CPU fields by exact label from LC_ALL=C lscpu. A missing
//! counter stays unknown. Memory clocks never participate in CPU identity.
use serde_json::{Value, json};

pub(crate) fn topology(text: &str) -> Value {
    let field = |key| {
        text.lines()
            .filter_map(|line| line.split_once(':'))
            .find_map(|(label, value)| (label.trim() == key).then(|| value.trim()))
            .filter(|value| !value.is_empty())
    };
    let count = |key| field(key)?.parse::<u32>().ok().filter(|n| *n > 0);
    let logical = count("CPU(s)");
    let cores = count("Core(s) per socket");
    let sockets = count("Socket(s)");
    let threads = count("Thread(s) per core");

    // Hybrid CPUs and restricted environments can disagree with a simple
    // product. Keep the reported topology and omit an unsupported total.
    let physical = cores.zip(sockets).and_then(|(c, s)| c.checked_mul(s));
    let consistent = physical
        .zip(threads)
        .zip(logical)
        .map(|((c, t), l)| c.checked_mul(t) == Some(l));

    json!({
        "model":field("Model name"), "logical_cpus":logical,
        "cores_per_socket":cores, "sockets":sockets, "threads_per_core":threads,
        "topology_consistent":consistent,
        "physical_cores":physical.filter(|_| consistent == Some(true))
    })
}

#[test]
fn topology_needs_consistent_counts_and_an_exact_model_field() {
    let text = "CPU(s): 12\nModel: 9\nModel name: Example Core\nSocket(s): 1\nCore(s) per socket: 6\nThread(s) per core: 2";
    let cpu = topology(text);
    assert_eq!(cpu["model"], "Example Core");
    assert_eq!(cpu["logical_cpus"], 12);
    assert_eq!(cpu["physical_cores"], 6);
    let mixed = topology(&text.replace("12", "10"));
    assert_eq!(mixed["topology_consistent"], false);
    assert!(mixed["physical_cores"].is_null());
    let missing = topology("Model: 9\nCPU(s): unknown\nCPU max MHz: 3000");
    assert!(missing["model"].is_null() && missing["logical_cpus"].is_null());
}
