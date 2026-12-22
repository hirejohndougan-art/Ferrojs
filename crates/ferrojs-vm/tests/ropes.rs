//! Ropes (task 1.17, D-067): `string::concat` makes flat strings for short
//! results and ropes for long ones; ropes read back as the concatenation
//! of their halves however deep they are, survive collections through
//! nothing but other ropes, and `+=` in a loop builds one cell per step.
//! The Node.js-checked rope cases are in the compiler's `STRING_CASES`.

use ferrojs_compiler::compile_function_source;
use ferrojs_core::gc::CxOptions;
use ferrojs_core::heap::HeapOptions;
use ferrojs_value::Value;
use ferrojs_vm::interp::Outcome;
use ferrojs_vm::{string, Vm, VmOptions};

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

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn short_results_are_flat_and_long_ones_are_ropes() {
    let mut vm = vm(true);
    vm.with(|s, _| {
        let a = string::alloc_str(s, "abcdef").unwrap().bind(s.nogc());
        let a = s.root(a);
        let b = string::alloc_str(s, "ghijkl").unwrap().bind(s.nogc());
        let b = s.root(b);
        let empty = string::alloc_str(s, "").unwrap().bind(s.nogc());
        let empty = s.root(empty);

        // 12 units: below MIN_ROPE, a flat copy.
        let ab = string::concat(s, a, b).unwrap().bind(s.nogc());
        assert!(!string::is_rope(s.nogc(), ab));
        assert_eq!(string::to_rust(s.nogc(), ab), "abcdefghijkl");
        let ab = s.root(ab);

        // 18 units: a rope over both halves.
        let aba = string::concat(s, ab, a).unwrap().bind(s.nogc());
        assert!(string::is_rope(s.nogc(), aba));
        assert_eq!(string::len(s.nogc(), aba), 18);
        assert_eq!(string::to_rust(s.nogc(), aba), "abcdefghijklabcdef");
        let aba = s.root(aba);

        // An empty side gives the other side itself.
        let same = string::concat(s, aba, empty).unwrap().bind(s.nogc());
        assert_eq!(same.offset(), aba.get(s.nogc()).offset());
        let same = string::concat(s, empty, a).unwrap().bind(s.nogc());
        assert_eq!(same.offset(), a.get(s.nogc()).offset());

        // A two-byte half inside a Latin-1 rope, and a rope of ropes.
        let wide = string::alloc_units(s, &utf16("\u{e9}\u{1F600}\u{3b1}"))
            .unwrap()
            .bind(s.nogc());
        let wide = s.root(wide);
        let r1 = string::concat(s, aba, wide).unwrap().bind(s.nogc());
        let r1 = s.root(r1);
        let r2 = string::concat(s, wide, aba).unwrap().bind(s.nogc());
        let r2 = s.root(r2);
        let r3 = string::concat(s, r1, r2).unwrap().bind(s.nogc());
        let want =
            "abcdefghijklabcdef\u{e9}\u{1F600}\u{3b1}\u{e9}\u{1F600}\u{3b1}abcdefghijklabcdef";
        assert_eq!(string::units(s.nogc(), r3), utf16(want));
        assert_eq!(string::len(s.nogc(), r3) as usize, utf16(want).len());
        assert!(!string::is_atom(s.nogc(), r3));
    });
}

#[test]
fn deep_ropes_read_back_without_recursion_and_survive_collections() {
    // 100,000 levels on the left (appending) and on the right
    // (prepending): a recursive reader would overflow the stack.
    let mut vm = vm(false);
    let n = 100_000;
    vm.with(|s, _| {
        let start = string::alloc_str(s, "0123456789abc")
            .unwrap()
            .bind(s.nogc());
        let mut left = s.root(start);
        let mut right = left;
        for i in 0..n {
            let c = string::alloc_str(s, &((i % 10).to_string()))
                .unwrap()
                .bind(s.nogc());
            let c = s.root(c);
            let l = string::concat(s, left, c).unwrap().bind(s.nogc());
            left = s.root(l);
            let r = string::concat(s, c, right).unwrap().bind(s.nogc());
            right = s.root(r);
        }
        let mut want_left = String::from("0123456789abc");
        let mut want_right = String::new();
        for i in 0..n {
            want_left.push(char::from(b'0' + (i % 10) as u8));
            want_right.push(char::from(b'0' + ((n - 1 - i) % 10) as u8));
        }
        want_right.push_str("0123456789abc");
        assert_eq!(string::to_rust(s.nogc(), left.get(s.nogc())), want_left);
        assert_eq!(string::to_rust(s.nogc(), right.get(s.nogc())), want_right);
    });
    // The ropes die with the scope; a full collection with the heap
    // verifier on sweeps all 200,000 rope cells.
    vm.cx.collect();
}

#[test]
fn ropes_built_by_the_interpreter_survive_gc_stress() {
    let mut vm = vm(true);
    let f = compile_function_source(
        "function f(n) { let s = ''; let t = ''; \
         for (let i = 0; i < n; i++) { s += i % 10; t = 'ab' + t; } \
         return s + '|' + t + '|' + (s + t).length; }",
    )
    .unwrap();
    let Outcome::Returned(v) = vm.run_function(&f, &[Value::from_i32(500)]).unwrap() else {
        panic!("threw");
    };
    let got = String::from_utf16(&vm.string_units(v).unwrap()).unwrap();
    let s: String = (0..500)
        .map(|i| char::from(b'0' + (i % 10) as u8))
        .collect();
    let t = "ab".repeat(500);
    assert_eq!(got, format!("{s}|{t}|1500"));
    assert!(vm.cx.collections() > 500, "stress mode collected");
}

#[test]
fn flattening_keeps_the_contents_and_makes_reads_one_hop() {
    let mut vm = vm(true);
    vm.with(|s, _| {
        let a = string::alloc_str(s, "abcdefghij").unwrap().bind(s.nogc());
        let a = s.root(a);
        let w = string::alloc_units(s, &utf16("\u{3b1}\u{3b2}\u{3b3}\u{3b4}"))
            .unwrap()
            .bind(s.nogc());
        let w = s.root(w);
        let r = string::concat(s, a, w).unwrap().bind(s.nogc());
        let r = s.root(r);
        let rr = string::concat(s, r, a).unwrap().bind(s.nogc());
        let rr = s.root(rr);
        let want = utf16("abcdefghij\u{3b1}\u{3b2}\u{3b3}\u{3b4}abcdefghij");
        for i in 0..want.len() as u32 {
            assert_eq!(
                string::unit_at(s.nogc(), rr.get(s.nogc()), i),
                Some(want[i as usize])
            );
        }
        assert!(string::needs_flatten(s.nogc(), rr.get(s.nogc())));
        assert!(!string::needs_flatten(s.nogc(), a.get(s.nogc())));
        string::flatten(s, r).unwrap();
        string::flatten(s, rr).unwrap();
        assert!(!string::needs_flatten(s.nogc(), rr.get(s.nogc())));
        // Twice is harmless; a flat string is left alone.
        string::flatten(s, rr).unwrap();
        string::flatten(s, a).unwrap();
        let nogc = s.nogc();
        assert!(string::is_rope(nogc, rr.get(nogc)));
        assert_eq!(string::units(nogc, rr.get(nogc)), want);
        assert_eq!(string::len(nogc, rr.get(nogc)) as usize, want.len());
        for i in 0..want.len() as u32 {
            assert_eq!(
                string::unit_at(nogc, rr.get(nogc), i),
                Some(want[i as usize])
            );
        }
        assert_eq!(string::unit_at(nogc, rr.get(nogc), want.len() as u32), None);
        assert_eq!(string::unit_at(nogc, w.get(nogc), 2), Some(0x3b3));
        // A rope over a flattened rope reads through it.
        let more = string::concat(s, rr, r).unwrap().bind(s.nogc());
        let mut want2 = want.clone();
        want2.extend(utf16("abcdefghij\u{3b1}\u{3b2}\u{3b3}\u{3b4}"));
        assert_eq!(string::units(s.nogc(), more), want2);
    });
    vm.cx.collect();
}

#[test]
fn building_then_reading_flattens_once() {
    // Index every unit of a string built by appending, compare it and use
    // it as a key: the rope is flattened on the first read, under GC
    // stress.
    let mut vm = vm(true);
    let f = compile_function_source(
        "function f(n) { let s = ''; for (let i = 0; i < n; i++) s += i % 10; \
         let c = 0; for (let i = 0; i < n; i++) if (s[i] === '' + (i % 10)) c++; \
         const o = {}; o[s] = 1; const t = s + ''; \
         return c + (s === t) + o[t] + (s < s + 'a') + (s + 'b' > s + 'a'); }",
    )
    .unwrap();
    assert_eq!(
        vm.run_function(&f, &[Value::from_i32(300)]).unwrap(),
        Outcome::Returned(Value::from_i32(304))
    );
}
