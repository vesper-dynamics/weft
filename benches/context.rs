//! Measure request assembly separately from terminal handling or inference.
use std::{hint::black_box, time::Instant};
use weft::{
    context::Budget,
    praxis::{Step, Task},
};

fn main() -> Result<(), &'static str> {
    const SAMPLES: usize = 1_000;
    let step = Step {
        title: "Inspect".into(),
        command: "pwd".into(),
        verify: "Observe the directory".into(),
        check: Default::default(),
    };
    let budget = Budget {
        max_bytes: 2400,
        ..Budget::default()
    };
    for count in [0, 8, 100] {
        let mut task = Task::new("Keep a short record", vec![step.clone()])?;
        for number in 0..count {
            task.record(format!("echo {number}"), 0)?;
            task.revise(vec![step.clone()])?;
        }
        let build = || budget.build("fixture", "Review", "Next", Some(black_box(&task)), &[]);
        let packet = build()?;
        let start = Instant::now();
        for _ in 0..SAMPLES {
            black_box(build()?);
        }
        let elapsed = start.elapsed().as_nanos();
        println!(
            "{}",
            serde_json::json!({
                "receipts":count, "omitted":packet.dropped, "bytes":packet.body.len(),
                "samples":SAMPLES, "mean_ns":elapsed / SAMPLES as u128
            })
        );
    }
    noisy_chat()
}

/// Equal question, tool schema and generation budget. Move the sole
/// diagnostic line through the file to catch prefix-only selection.
fn noisy_chat() -> Result<(), &'static str> {
    use serde_json::json;
    use weft::context::ChatRequest;
    let budget = Budget {
        max_bytes: 3200,
        ..Budget::default()
    };
    let mut samples = Vec::new();
    let mut hits = 0;
    let mut max_wire = 0;
    for marker in 1..=100 {
        let text = (1..=100)
            .map(|i| {
                if i == marker {
                    format!("{i}: bluetooth firmware timeout\n")
                } else {
                    format!("{i}: routine service update complete\n")
                }
            })
            .collect::<String>();
        let messages = [
            json!({"role":"assistant","tool_calls":[{"id":"r","type":"function","function":{"name":"read_file","arguments":"{}"}}]}),
            json!({"role":"tool","tool_call_id":"r","content":json!({"path":"sample","start_line":1,"end_line":100,"content":text}).to_string()}),
        ];
        let request = ChatRequest {
            model: "fixture",
            system: "Answer from evidence.",
            history: &[],
            question: "why did bluetooth fail?",
            observations: &[],
            tool_messages: &messages,
            tools: None,
        };
        let start = Instant::now();
        let packet = budget.build_chat(black_box(&request))?;
        samples.push(start.elapsed().as_nanos());
        max_wire = max_wire.max(packet.body.len());
        if String::from_utf8_lossy(&packet.body)
            .contains(&format!("{marker}: bluetooth firmware timeout"))
        {
            hits += 1;
        }
    }
    samples.sort_unstable();
    println!(
        "{}",
        json!({"scenario":"numbered_file","samples":100,"hits":hits,"max_wire_bytes":max_wire,
        "p95_ns":samples[94],"p99_ns":samples[98]})
    );
    if hits != 100 || max_wire > budget.input_limit() {
        return Err("evidence lost or limit exceeded");
    }
    Ok(())
}
