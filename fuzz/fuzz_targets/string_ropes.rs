//! Ropes (task 1.17, D-067) against a model: a random sequence of string
//! allocations, atoms, concatenations, flattenings and reads on a real
//! VM heap, with every string also kept as a plain `Vec<u16>`. Each read
//! (`units`, `len`, `unit_at`, `is_rope`) must agree with the model, and
//! `concat` must keep its shape rules (an empty side gives the other side,
//! results under `MIN_ROPE` are flat, longer ones are ropes). The input
//! picks GC stress mode, so ropes, flattened ropes and the halves they
//! hold are traced and moved by a collection at every allocation, with
//! the heap verifier and poisoning on; a full collection at the end
//! sweeps them all. Running out of heap ends the input, nothing else may.
#![no_main]

use arbitrary::Arbitrary;
use ferrojs_core::gc::CxOptions;
use ferrojs_core::heap::HeapOptions;
use ferrojs_vm::{string, Vm, VmOptions};
use libfuzzer_sys::fuzz_target;

/// Longest string the model lets `concat` build: enough for deep ropes
/// over many halves, small enough that reading one back stays cheap.
const MAX_UNITS: usize = 4096;
/// Most strings alive at once (older ones are replaced round-robin).
const MAX_STRINGS: usize = 64;

#[derive(Arbitrary, Debug)]
enum Op {
    /// A flat string from Latin-1 units (one byte each).
    Latin1(Vec<u8>),
    /// A flat string from arbitrary UTF-16 units (lone surrogates too).
    Units(Vec<u16>),
    /// The interned atom for these units.
    Atom(Vec<u16>),
    /// `strings[a] + strings[b]`, added as a new string.
    Concat(u8, u8),
    /// Appends `strings[b]` to `strings[a]` in place (`a += b`).
    Append(u8, u8),
    /// Prepends `strings[b]` to `strings[a]` in place (`a = b + a`).
    Prepend(u8, u8),
    /// Flattens `strings[a]` (a no-op unless it is an unflattened rope).
    Flatten(u8),
    /// Reads unit `i` of `strings[a]` (also past the end).
    UnitAt(u8, u16),
    /// Reads `strings[a]` in full.
    Check(u8),
}

#[derive(Arbitrary, Debug)]
struct Input {
    stress: bool,
    ops: Vec<Op>,
}

fuzz_target!(|input: Input| {
    let mut vm = Vm::new(VmOptions {
        heap_size: 16 * u64::from(ferrojs_core::cage::CHUNK_SIZE),
        heap: HeapOptions {
            poison: true,
            verify: true,
        },
        cx: CxOptions {
            gc_stress: input.stress,
        },
        stack_slots: 1 << 10,
    })
    .expect("vm");
    // Stress mode collects at every allocation; keep those inputs short.
    let limit = if input.stress { 64 } else { 1024 };
    vm.with(|s, t| {
        let mut roots = Vec::new();
        let mut model: Vec<Vec<u16>> = Vec::new();
        let mut next = 0usize;
        for op in input.ops.iter().take(limit) {
            let pick = |i: u8, n: usize| usize::from(i) % n;
            // A new string `(units, result)`, or `None` to end the input.
            let made = match op {
                Op::Latin1(bytes) => {
                    let u: Vec<u16> = bytes.iter().map(|&b| u16::from(b)).collect();
                    let Ok(g) = string::alloc_units(s, &u) else {
                        return;
                    };
                    Some((u, g, None))
                }
                Op::Units(u) | Op::Atom(u) => {
                    let r = if let Op::Atom(_) = op {
                        string::atom_units(s, t, u)
                    } else {
                        string::alloc_units(s, u)
                    };
                    let Ok(g) = r else {
                        return;
                    };
                    let g = g.bind(s.nogc());
                    if let Op::Atom(_) = op {
                        assert!(string::is_atom(s.nogc(), g));
                    }
                    Some((u.clone(), g.unbind(), None))
                }
                Op::Concat(a, b) | Op::Append(a, b) | Op::Prepend(a, b) => {
                    if model.is_empty() {
                        continue;
                    }
                    let (a, b) = (pick(*a, model.len()), pick(*b, model.len()));
                    let (left, right) = if let Op::Prepend(..) = op {
                        (b, a)
                    } else {
                        (a, b)
                    };
                    if model[left].len() + model[right].len() > MAX_UNITS {
                        continue;
                    }
                    let Ok(g) = string::concat(s, roots[left], roots[right]) else {
                        return;
                    };
                    let mut u = model[left].clone();
                    u.extend_from_slice(&model[right]);
                    let nogc = s.nogc();
                    let g = g.bind(nogc);
                    // The shape rules of `concat`.
                    if model[right].is_empty() {
                        assert_eq!(g.offset(), roots[left].get(nogc).offset());
                    } else if model[left].is_empty() {
                        assert_eq!(g.offset(), roots[right].get(nogc).offset());
                    } else {
                        let long = u.len() >= string::MIN_ROPE as usize;
                        assert_eq!(string::is_rope(nogc, g), long, "rope iff long");
                        assert_eq!(string::needs_flatten(nogc, g), long);
                    }
                    let replace = match op {
                        Op::Concat(..) => None,
                        _ => Some(a),
                    };
                    Some((u, g.unbind(), replace))
                }
                Op::Flatten(a) => {
                    if model.is_empty() {
                        continue;
                    }
                    let a = pick(*a, model.len());
                    let was_rope = string::is_rope(s.nogc(), roots[a].get(s.nogc()));
                    if string::flatten(s, roots[a]).is_err() {
                        return;
                    }
                    let nogc = s.nogc();
                    let g = roots[a].get(nogc);
                    assert!(!string::needs_flatten(nogc, g));
                    assert_eq!(string::is_rope(nogc, g), was_rope, "stays a rope cell");
                    assert_eq!(string::units(nogc, g), model[a]);
                    None
                }
                Op::UnitAt(a, i) => {
                    if model.is_empty() {
                        continue;
                    }
                    let a = pick(*a, model.len());
                    let nogc = s.nogc();
                    let got = string::unit_at(nogc, roots[a].get(nogc), u32::from(*i));
                    assert_eq!(got, model[a].get(usize::from(*i)).copied());
                    None
                }
                Op::Check(a) => {
                    if model.is_empty() {
                        continue;
                    }
                    let a = pick(*a, model.len());
                    let nogc = s.nogc();
                    let g = roots[a].get(nogc);
                    assert_eq!(string::len(nogc, g) as usize, model[a].len());
                    assert_eq!(string::units(nogc, g), model[a]);
                    None
                }
            };
            if let Some((u, g, replace)) = made {
                let g = g.bind(s.nogc());
                assert_eq!(string::len(s.nogc(), g) as usize, u.len());
                let r = s.root(g);
                match replace {
                    Some(i) => {
                        roots[i] = r;
                        model[i] = u;
                    }
                    None if model.len() < MAX_STRINGS => {
                        roots.push(r);
                        model.push(u);
                    }
                    None => {
                        roots[next] = r;
                        model[next] = u;
                        next = (next + 1) % MAX_STRINGS;
                    }
                }
            }
        }
        // Everything still reads back after the last allocation.
        let nogc = s.nogc();
        for (r, u) in roots.iter().zip(&model) {
            assert_eq!(&string::units(nogc, r.get(nogc)), u);
        }
    });
    // The strings die with the scope: a verified full collection.
    vm.cx.collect();
});
