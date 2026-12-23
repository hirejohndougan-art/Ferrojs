//! In-place string comparison (`string::equal`, `string::compare`): the
//! results match comparing copies of the code units for flat Latin-1 and
//! two-byte strings, mixed widths, ropes that haven't been flattened,
//! flattened ropes, every length around the 64-unit read chunk, and a
//! first difference at every position. Script-level checks (`===`, `==`,
//! `<` and friends) are also in the Node.js-checked
//! `tests/diff/basics/string-compare.js`.

use std::cmp::Ordering;

use ferrojs_compiler::compile_function_source;
use ferrojs_core::gc::{CxOptions, Root, Scope};
use ferrojs_core::heap::HeapOptions;
use ferrojs_value::Value;
use ferrojs_vm::interp::Outcome;
use ferrojs_vm::string::{self, JsString};
use ferrojs_vm::{Vm, VmOptions};

fn vm(stress: bool) -> Vm {
    Vm::new(VmOptions {
        heap_size: 64 * ferrojs_core::cage::CHUNK_SIZE as u64,
        heap: HeapOptions {
            poison: true,
            verify: true,
        },
        cx: CxOptions { gc_stress: stress },
        stack_slots: 1 << 16,
    })
    .unwrap()
}

/// The ways one sequence of units can be stored.
#[derive(Clone, Copy, Debug)]
enum Shape {
    /// One flat cell.
    Flat,
    /// A rope split after the first unit (needs two units or more).
    Rope,
    /// The same rope, flattened.
    Flattened,
}

const SHAPES: [Shape; 3] = [Shape::Flat, Shape::Rope, Shape::Flattened];

/// A string cell holding `units` in `shape` (a flat string for fewer
/// than two units, which can't be a rope).
fn make<'s>(s: &mut Scope<'s>, units: &[u16], shape: Shape) -> Root<'s, JsString> {
    if units.len() < 2 || matches!(shape, Shape::Flat) {
        let g = string::alloc_units(s, units).unwrap().bind(s.nogc());
        return s.root(g);
    }
    let l = string::alloc_units(s, &units[..1]).unwrap().bind(s.nogc());
    let l = s.root(l);
    let r = string::alloc_units(s, &units[1..]).unwrap().bind(s.nogc());
    let r = s.root(r);
    // `concat` copies results shorter than MIN_ROPE; those stay flat.
    let g = string::concat(s, l, r).unwrap().bind(s.nogc());
    let g = s.root(g);
    if matches!(shape, Shape::Flattened) {
        string::flatten(s, g).unwrap();
    }
    g
}

/// Checks both comparisons of `a` and `b` in every pair of shapes against
/// comparing the unit slices.
fn check(s: &mut Scope<'_>, a: &[u16], b: &[u16]) {
    let want = a.cmp(b);
    for sa in SHAPES {
        for sb in SHAPES {
            let x = make(s, a, sa);
            let y = make(s, b, sb);
            let nogc = s.nogc();
            let (x, y) = (x.get(nogc), y.get(nogc));
            assert_eq!(
                string::compare(nogc, x, y),
                want,
                "compare {a:?} ({sa:?}) with {b:?} ({sb:?})"
            );
            assert_eq!(
                string::compare(nogc, y, x),
                want.reverse(),
                "compare {b:?} ({sb:?}) with {a:?} ({sa:?})"
            );
            assert_eq!(
                string::equal(nogc, x, y),
                want == Ordering::Equal,
                "equal {a:?} ({sa:?}) and {b:?} ({sb:?})"
            );
            assert!(string::equal(nogc, x, x));
            assert_eq!(string::compare(nogc, x, x), Ordering::Equal);
        }
    }
}

/// `n` Latin-1 units, or units above 0xff too when `wide`.
fn text(n: usize, wide: bool, seed: u32) -> Vec<u16> {
    (0..n as u32)
        .map(|i| {
            let k = (i.wrapping_mul(2_654_435_761) ^ seed) % 23;
            if wide && k % 5 == 0 {
                0x3b1 + k as u16
            } else {
                0x61 + k as u16
            }
        })
        .collect()
}

#[test]
fn every_length_around_the_chunk_size_in_every_shape() {
    let mut vm = vm(false);
    vm.with(|s, _| {
        for n in (0..=3).chain(60..=70).chain(126..=130) {
            for wide in [false, true] {
                let a = text(n, wide, 7);
                check(s, &a, &a);
                // One unit longer: a proper prefix is less.
                let mut longer = a.clone();
                longer.push(0x61);
                check(s, &a, &longer);
            }
        }
    });
}

#[test]
fn a_first_difference_at_every_position() {
    let mut vm = vm(false);
    vm.with(|s, _| {
        let n = 140;
        for wide in [false, true] {
            let a = text(n, wide, 3);
            for i in 0..n {
                let mut b = a.clone();
                b[i] = b[i].wrapping_add(1);
                check(s, &a, &b);
                // A higher unit early wins over a longer tail.
                check(s, &a, &b[..=i]);
            }
        }
    });
}

#[test]
fn mixed_widths_compare_by_code_unit() {
    let mut vm = vm(false);
    vm.with(|s, _| {
        let latin = text(100, false, 1);
        // The same text stored two bytes per unit is equal.
        let mut wide = latin.clone();
        wide.push(0x3b1);
        check(s, &latin, &wide);
        check(s, &latin, &wide[..100]);
        // 0xff (Latin-1) sorts below 0x100 (two-byte) and above 0xfe.
        check(s, &[0x61, 0xff], &[0x61, 0x100]);
        check(s, &[0x61, 0xff], &[0x61, 0xfe]);
        // Code-unit order, not code-point order: a surrogate (0xd83d)
        // sorts below U+FFFD.
        let emoji: Vec<u16> = "a\u{1F600}".encode_utf16().collect();
        let repl: Vec<u16> = "a\u{FFFD}".encode_utf16().collect();
        assert_eq!(emoji.cmp(&repl), Ordering::Less);
        check(s, &emoji, &repl);
        // Lone surrogates compare like any other unit.
        check(s, &[0xd800], &[0xdc00]);
        check(s, &[], &[0xd800]);
    });
}

#[test]
fn comparisons_under_gc_stress_match_the_copies() {
    // Ropes and flattened ropes survive the collections `make` triggers;
    // the comparisons themselves never allocate.
    let mut vm = vm(true);
    vm.with(|s, _| {
        for n in [13, 64, 65, 200] {
            let a = text(n, true, 11);
            let mut b = a.clone();
            b[n / 2] = 0x7a;
            check(s, &a, &b);
            check(s, &a, &a);
        }
    });
    vm.cx.collect();
}

#[test]
fn the_interpreter_compares_long_strings_in_place() {
    // `===` on ropes before and after `<` flattened them, `==`, and the
    // relational operators on two-byte text; built by appending, so every
    // string starts as a rope.
    let mut vm = vm(true);
    let f = compile_function_source(
        "function f(n) { let a = ''; let b = ''; let w = ''; \
         for (let i = 0; i < n; i++) { a += 'ab'; b += 'ab'; w += '\\u4e2d' + i % 3; } \
         let c = 0; \
         if (a === b) c += 1; \
         if (!(a < b) && !(a > b) && a <= b && a >= b) c += 2; \
         if (a === b && a == b) c += 4; \
         if (a + 'a' < a + 'b' && a < a + 'a' && !(a + 'a' < a)) c += 8; \
         if (w > a && a < w && w !== w + '') c += 16; \
         if (w === w + '' ) c += 32; \
         if (a + 'x' !== b + 'y' && (a + 'x' != b + 'y')) c += 64; \
         return c; }",
    )
    .unwrap();
    let Outcome::Returned(v) = vm.run_function(&f, &[Value::from_i32(100)]).unwrap() else {
        panic!("threw");
    };
    // `w !== w + ''` is false (same contents), so 16 isn't added.
    assert_eq!(v.as_number(), Some(f64::from(1 + 2 + 4 + 8 + 32 + 64)));
}
