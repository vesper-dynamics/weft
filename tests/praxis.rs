//! Cross-crate budget tests also protect the original weft::praxis import.
use weft::{
    context::Budget,
    praxis::{Step, Task},
};

fn step() -> Step {
    Step {
        title: "Check".into(),
        command: "echo intended".into(),
        verify: "Inspect output".into(),
        check: Default::default(),
    }
}

#[test]
fn hundred_operations_have_bounded_wire_context() {
    let mut task = Task::new("demo", vec![step()]).unwrap();
    task.constrain("stay local").unwrap();
    let mut budget = Budget {
        max_bytes: 2400,
        ..Budget::default()
    };
    for index in 0..100 {
        task.record(format!("echo {index} {}", r#"\""#.repeat(30)), 0)
            .unwrap();
        task.revise(vec![step()]).unwrap();
        let packet = budget
            .build("fixture", "test", "next", Some(&task), &[])
            .unwrap();
        assert!(packet.body.len() <= 2400);
        let wire = String::from_utf8(packet.body).unwrap();
        assert!(wire.contains("stay local") && wire.contains(&format!("echo {index} ")));
        if index > 8 {
            assert!(packet.dropped > 0)
        }
    }
    budget.context_tokens = budget.output_tokens;
    assert!(
        budget
            .build("fixture", "test", "next", Some(&task), &[])
            .is_err()
    );
}

#[test]
fn required_constraints_survive_multiple_context_limits_and_model_switches() {
    let mut t = Task::new("keep the goal", vec![step()]).unwrap();
    t.constrain("never lose the constraint").unwrap();
    for i in 0..100 {
        t.record(format!("operation {i}"), 0).unwrap();
        t.revise(vec![step()]).unwrap();
        for (name, limit) in [("small", 1500), ("middle", 4000), ("large", 16000)] {
            let budget = Budget {
                max_bytes: limit,
                ..Budget::default()
            };
            let packet = budget
                .build(name, "stay focused", "next", Some(&t), &[])
                .unwrap();
            assert!(packet.body.len() <= limit);
            let wire: serde_json::Value = serde_json::from_slice(&packet.body).unwrap();
            let input: serde_json::Value =
                serde_json::from_str(wire["messages"][1]["content"].as_str().unwrap()).unwrap();
            assert_eq!(wire["model"], name);
            assert_eq!(input["task"]["constraints"][0], "never lose the constraint");
            assert_eq!(
                input["latest_execution"]["submitted"],
                format!("operation {i}")
            );
            assert_eq!(
                input["receipts"].as_array().unwrap().len() + packet.dropped,
                i
            );
        }
    }
}
