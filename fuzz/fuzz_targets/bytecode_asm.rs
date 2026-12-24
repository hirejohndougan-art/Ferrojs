//! The assembler against a plain model (side task): a random stream of
//! instructions (every op, every operand kind, values at and around each
//! width boundary), runs of repeated instructions long enough to push jump
//! offsets past 8 and 16 bits, and labels bound at random points (some
//! never, some after the last instruction) goes through
//! `Assembler::finish_with_labels`.
//!
//! If a jump names a label that was never bound, the result must be
//! `UnboundLabel` for the first such operand in instruction order.
//! Otherwise the code must decode to exactly the instructions emitted
//! (same ops, same operand values), every jump offset must land on the
//! first byte of the instruction its label was bound to (or on the end of
//! the code), the label table must hold those same offsets, and the code
//! must equal the narrowest encoding of the decoded instructions: widening
//! only makes distances longer, so the fixed point never leaves an
//! instruction wider than its final operands need.
#![no_main]

use arbitrary::{Result as ArbResult, Unstructured};
use ferrojs_bytecode::{
    instructions, label_offset, AsmError, AsmLabel, Assembler, Opcode, OperandKind, OperandValue,
    Unit,
};
use libfuzzer_sys::fuzz_target;

/// At most this many labels.
const MAX_LABELS: usize = 24;
/// At most this many steps (binds, instructions and runs).
const MAX_STEPS: usize = 512;
/// At most this many instructions in all.
const MAX_INSNS: usize = 12_000;
/// The longest run of one repeated instruction.
const MAX_RUN: usize = 4_000;

/// One operand unit as the model sees it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum MUnit {
    Unsigned(u32),
    Signed(i32),
    /// A label, by index into the label pool.
    Label(usize),
}

struct MInsn {
    op: Opcode,
    units: Vec<MUnit>,
}

/// Values at and next to each width boundary.
const UNSIGNED_EDGES: [u32; 10] = [
    0,
    1,
    0xff,
    0x100,
    0xffff,
    0x1_0000,
    0x7fff_ffff,
    0x8000_0000,
    0xffff_fffe,
    u32::MAX,
];
const SIGNED_EDGES: [i32; 12] = [
    0,
    -1,
    127,
    128,
    -128,
    -129,
    32_767,
    32_768,
    -32_768,
    -32_769,
    i32::MAX,
    i32::MIN,
];

fn unsigned(u: &mut Unstructured<'_>) -> ArbResult<u32> {
    Ok(match u.int_in_range(0u8..=3)? {
        0 => u32::from(u.arbitrary::<u8>()?),
        1 => u32::from(u.arbitrary::<u16>()?),
        2 => u.arbitrary()?,
        _ => *u.choose(&UNSIGNED_EDGES)?,
    })
}

fn signed(u: &mut Unstructured<'_>) -> ArbResult<i32> {
    Ok(match u.int_in_range(0u8..=3)? {
        0 => i32::from(u.arbitrary::<i8>()?),
        1 => i32::from(u.arbitrary::<i16>()?),
        2 => u.arbitrary()?,
        _ => *u.choose(&SIGNED_EDGES)?,
    })
}

/// A random instruction: an op and a unit for each of its operands.
fn insn(u: &mut Unstructured<'_>, labels: usize) -> ArbResult<MInsn> {
    let op = *u.choose(Opcode::ALL)?;
    let mut units = Vec::with_capacity(op.info().units);
    for &kind in op.info().operands {
        match kind {
            OperandKind::Reg
            | OperandKind::Const
            | OperandKind::Ic
            | OperandKind::Count
            | OperandKind::Func => units.push(MUnit::Unsigned(unsigned(u)?)),
            OperandKind::EnvSlot => {
                units.push(MUnit::Unsigned(unsigned(u)?));
                units.push(MUnit::Unsigned(unsigned(u)?));
            }
            OperandKind::Imm => units.push(MUnit::Signed(signed(u)?)),
            OperandKind::Label => units.push(MUnit::Label(u.choose_index(labels)?)),
        }
    }
    debug_assert_eq!(units.len(), op.info().units);
    Ok(MInsn { op, units })
}

fn emit(a: &mut Assembler, pool: &[AsmLabel], i: &MInsn) {
    a.begin(i.op);
    a.units_mut().extend(i.units.iter().map(|&m| match m {
        MUnit::Unsigned(v) => Unit::Unsigned(v),
        MUnit::Signed(v) => Unit::Signed(v),
        MUnit::Label(l) => Unit::Label(pool[l]),
    }));
    a.end();
}

/// The decoded operands of one instruction as units (an `EnvSlot` is two).
fn decoded_units(i: &ferrojs_bytecode::Instruction) -> Vec<OperandValue> {
    let mut out = Vec::with_capacity(4);
    i.for_each_operand(&mut |v| out.push(v));
    out
}

fn run(u: &mut Unstructured<'_>) -> ArbResult<()> {
    let mut a = Assembler::new();
    let nlabels = u.int_in_range(1..=MAX_LABELS)?;
    let pool: Vec<AsmLabel> = (0..nlabels).map(|_| a.new_label()).collect();
    // Instruction index each label is bound to.
    let mut bound: Vec<Option<usize>> = vec![None; nlabels];
    let mut model: Vec<MInsn> = Vec::new();

    for _ in 0..MAX_STEPS {
        if u.is_empty() || model.len() >= MAX_INSNS {
            break;
        }
        match u.int_in_range(0u8..=7)? {
            0 | 1 => {
                let l = u.choose_index(nlabels)?;
                if bound[l].is_none() {
                    a.bind(pool[l]);
                    bound[l] = Some(model.len());
                }
            }
            2 => {
                // A run of one instruction, to stretch distances.
                let i = insn(u, nlabels)?;
                let n = u.int_in_range(1..=MAX_RUN)?.min(MAX_INSNS - model.len());
                for _ in 0..n {
                    emit(&mut a, &pool, &i);
                    model.push(MInsn {
                        op: i.op,
                        units: i.units.clone(),
                    });
                }
            }
            _ => {
                let i = insn(u, nlabels)?;
                emit(&mut a, &pool, &i);
                model.push(i);
            }
        }
    }
    assert_eq!(a.len(), model.len());

    let first_unbound = model
        .iter()
        .flat_map(|i| i.units.iter())
        .find_map(|&m| match m {
            MUnit::Label(l) if bound[l].is_none() => Some(l),
            _ => None,
        });
    let result = a.finish_with_labels();
    if let Some(l) = first_unbound {
        assert_eq!(result.unwrap_err(), AsmError::UnboundLabel(pool[l]));
        return Ok(());
    }
    let (code, table) = result.expect("every used label is bound");

    // Decode everything; record where each instruction starts.
    let mut starts = Vec::with_capacity(model.len() + 1);
    let mut decoded = Vec::with_capacity(model.len());
    for item in instructions(&code) {
        let (pc, i) = item.expect("assembled code decodes");
        starts.push(pc);
        decoded.push(i);
    }
    assert_eq!(decoded.len(), model.len(), "instruction count");
    starts.push(code.len());

    let target = |l: usize| starts[bound[l].expect("checked above")];
    for (n, (m, d)) in model.iter().zip(&decoded).enumerate() {
        assert_eq!(d.opcode(), m.op, "op of instruction {n}");
        let mut got = Vec::with_capacity(m.units.len());
        for v in decoded_units(d) {
            match v {
                OperandValue::Reg(x) => got.push(MUnit::Unsigned(x.0)),
                OperandValue::Const(x) => got.push(MUnit::Unsigned(x.0)),
                OperandValue::Ic(x) => got.push(MUnit::Unsigned(x.0)),
                OperandValue::Count(x) => got.push(MUnit::Unsigned(x.0)),
                OperandValue::Func(x) => got.push(MUnit::Unsigned(x.0)),
                OperandValue::EnvSlot(x) => {
                    got.push(MUnit::Unsigned(x.depth));
                    got.push(MUnit::Unsigned(x.slot));
                }
                OperandValue::Imm(x) => got.push(MUnit::Signed(x.0)),
                OperandValue::Label(x) => {
                    // Matched against the model's label below.
                    got.push(MUnit::Signed(x.0));
                }
            }
        }
        assert_eq!(got.len(), m.units.len(), "operand units of instruction {n}");
        for (k, (&want, &have)) in m.units.iter().zip(&got).enumerate() {
            match want {
                MUnit::Label(l) => {
                    let MUnit::Signed(off) = have else {
                        panic!("instruction {n} unit {k}: label decoded as {have:?}");
                    };
                    let lands = starts[n] as i64 + i64::from(off);
                    assert_eq!(
                        lands,
                        target(l) as i64,
                        "instruction {n} unit {k}: jump to L{l} lands off target"
                    );
                }
                _ => assert_eq!(have, want, "instruction {n} unit {k}"),
            }
        }
    }

    // The label table: bound labels at their instruction's offset.
    assert_eq!(table.len(), nlabels);
    for (l, &b) in bound.iter().enumerate() {
        let want = b.map(|i| u32::try_from(starts[i]).expect("code under 4 GiB"));
        assert_eq!(table[l], want, "label table entry L{l}");
        assert_eq!(label_offset(&table, pool[l]), want, "label_offset L{l}");
    }

    // Every instruction is at its narrowest width.
    let mut again = Vec::with_capacity(code.len());
    for d in &decoded {
        let before = again.len();
        d.encode(&mut again);
        assert_eq!(again.len() - before, d.encoded_len());
    }
    assert!(
        again == code,
        "assembled code is not the narrowest encoding"
    );
    Ok(())
}

fuzz_target!(|data: &[u8]| {
    let mut u = Unstructured::new(data);
    let _ = run(&mut u);
});
