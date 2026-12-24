//! The public Weft API must keep the same type identities across repositories.
#[test]
fn facade_accepts_native_packets() {
    let budget: weft::context::Budget = bd_context::context::Budget::default();
    let request = budget
        .build("local", "review", "status", None, &[])
        .unwrap();
    assert!(request.body.len() <= budget.input_limit());
}
