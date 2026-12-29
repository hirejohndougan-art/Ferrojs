//! Which atoms the interpreter's `o.name` fast path may use as they stand
//! (`string::is_plain_key`): decided on first use and kept in the atom's
//! header, never for a string that isn't interned.

use ferrojs_core::gc::CxOptions;
use ferrojs_core::heap::HeapOptions;
use ferrojs_vm::{string, Vm, VmOptions};

fn vm() -> Vm {
    Vm::new(VmOptions {
        heap_size: 64 * ferrojs_core::cage::CHUNK_SIZE as u64,
        heap: HeapOptions {
            poison: true,
            verify: true,
        },
        cx: CxOptions { gc_stress: true },
        ..VmOptions::default()
    })
    .unwrap()
}

#[test]
fn plain_keys_are_atoms_without_special_meaning() {
    let cases = [
        ("x", true),
        ("own", true),
        ("", true),
        ("π", true),
        ("日本", true),
        ("aPropertyNameLongerThanTwentyFourUnits", true),
        // Not array indices: 2^32 - 1, a leading zero, a sign.
        ("4294967295", true),
        ("01", true),
        ("-1", true),
        // Array indices.
        ("0", false),
        ("4294967294", false),
        // `length` and names on the unfinished lists.
        ("length", false),
        ("__proto__", false),
        ("call", false),
        ("concat", false),
        ("constructor", false),
    ];
    let mut vm = vm();
    vm.with(|s, t| {
        for (text, plain) in cases {
            let a = string::atom(s, t, text).unwrap().bind(s.nogc());
            let a = s.root(a);
            // Twice: the second answer comes from the header.
            for round in 0..2 {
                let nogc = s.nogc();
                assert_eq!(
                    string::is_plain_key(nogc, a.get(nogc)),
                    plain,
                    "{text:?}, round {round}"
                );
            }
            // Classifying doesn't change the atom: same units, still the
            // atom interning finds.
            let again = string::atom(s, t, text).unwrap().bind(s.nogc());
            let nogc = s.nogc();
            assert_eq!(again.offset(), a.get(nogc).offset(), "{text:?}");
            assert!(string::is_atom(nogc, a.get(nogc)));
            let want: Vec<u16> = text.encode_utf16().collect();
            assert_eq!(string::units(nogc, a.get(nogc)), want);
            assert_eq!(string::len(nogc, a.get(nogc)) as usize, want.len());
        }
    });
}

#[test]
fn strings_that_are_not_atoms_are_never_plain() {
    let mut vm = vm();
    vm.with(|s, _| {
        let x = string::alloc_str(s, "x").unwrap().bind(s.nogc());
        let x = s.root(x);
        for _ in 0..2 {
            let nogc = s.nogc();
            assert!(!string::is_plain_key(nogc, x.get(nogc)));
            assert!(!string::is_atom(nogc, x.get(nogc)));
        }
    });
}
