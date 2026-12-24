//! The `padding-ops` feature (D-052, D-098) really fills the one-byte
//! opcode space with unused ops, so the dispatch gate
//! (`tools/dispatch-flat.sh`, which runs this first) compares the real op
//! count with the largest table one-byte opcodes allow. Without the
//! feature, nothing to check.

#[cfg(feature = "padding-ops")]
#[test]
fn padding_fills_the_opcode_space_and_dispatches_through_the_table() {
    use ferrojs_bytecode::testing::ToyCtx;
    use ferrojs_bytecode::{step, Assembler, Flow, Limits, Opcode, Reg, PREFIX_WIDE};
    use ferrojs_value::Value;

    let names: Vec<&str> = Opcode::ALL.iter().map(|op| op.name()).collect();
    let pads = names.iter().filter(|n| n.starts_with("Pad")).count();
    // Every opcode byte below the operand-width prefixes is used.
    assert_eq!(names.len(), usize::from(PREFIX_WIDE), "ops: {names:?}");
    // And the padded table is much bigger than the real one: when real
    // ops crowd the padding out, the opcode space itself has to grow.
    assert!(pads >= 100, "only {pads} padding ops");
    // The last padding op runs through `step` like any other.
    let mut a = Assembler::new();
    a.pad138(Reg(0));
    let code = a.finish().unwrap();
    let mut cx = ToyCtx::new(&Limits {
        registers: 1,
        ..Limits::default()
    });
    assert_eq!(step(&mut cx, &code, 0), (Flow::Next, code.len()));
    assert_eq!(cx.regs[0], Value::from_i32(138));
}
