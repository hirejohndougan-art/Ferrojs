//! Large and deeply nested scripts compile in linear time and still run
//! correctly (side task `hold/side-parse-scaling`).
//!
//! Two compiler paths were quadratic: each function scanned every symbol
//! of the whole program to find its own locals, and the side-effect check
//! on an operand walked the operand's whole subtree at every level of a
//! nested expression. The scaling benchmarks in
//! `crates/ferrojs-bench/benches/parse.rs` guard the speed; these tests
//! guard what the fixes must not change. The side-effect check now gives
//! up (answers "may assign") after a fixed number of nodes, so the cases
//! below put an assignment to the left operand's local both inside and far
//! past that budget. Expected values are Node.js's.

use std::cell::RefCell;
use std::rc::Rc;

use ferrojs::{Engine, JsValue, Options};

fn engine(gc_stress: bool) -> (Engine, Rc<RefCell<Vec<String>>>) {
    let mut engine = Engine::with_options(Options {
        gc_stress,
        ..Options::default()
    })
    .unwrap();
    let out = Rc::new(RefCell::new(Vec::new()));
    let sink = out.clone();
    engine
        .register("print", move |args| {
            sink.borrow_mut()
                .push(args.first().map(JsValue::to_string).unwrap_or_default());
            Ok(JsValue::Undefined)
        })
        .unwrap();
    (engine, out)
}

/// `inner` wrapped in `depth` levels of `(0 + ...)`.
fn wrap(depth: usize, inner: &str) -> String {
    let mut s = String::with_capacity(inner.len() + depth * 6);
    for _ in 0..depth {
        s.push_str("(0 + ");
    }
    s.push_str(inner);
    for _ in 0..depth {
        s.push(')');
    }
    s
}

/// The left operand (a register local) is read before the right operand
/// assigns it, for `+`, `+=`, a computed member key, `||` and a template.
fn nested_assignments(depth: usize) -> String {
    format!(
        "function plus() {{ let x = 1; let r = x + {plus}; return r + ',' + x; }}\n\
         function comp() {{ let x = 1; x += {comp}; return x; }}\n\
         function mem() {{ let k = 'a'; const o = {{}}; o[k] = {mem}; \
         return Object.keys(o).join() + k; }}\n\
         function logic() {{ let x = 0; let r = x || {logic}; return r + ',' + x; }}\n\
         function tmpl() {{ let x = 1; return x + `${{{tmpl}}}` + x; }}\n\
         print([plus(), comp(), mem(), logic(), tmpl()].join(' '));",
        plus = wrap(depth, "(x = 10)"),
        comp = wrap(depth, "(x = 10)"),
        mem = wrap(depth, "(k = 'b', 7)"),
        logic = wrap(depth, "(x = 5)"),
        tmpl = wrap(depth, "(x = 3)"),
    )
}

#[test]
fn assignments_inside_nested_operands_keep_evaluation_order() {
    // 3 and 20 fit in the side-effect budget; 40 is at its edge (each level
    // is two nodes); 200 and 1000 are far past it.
    for depth in [3, 20, 40, 200, 1000] {
        for stress in [false, true] {
            let (mut engine, out) = engine(stress);
            engine.run(&nested_assignments(depth)).unwrap();
            assert_eq!(
                *out.borrow(),
                ["11,10 11 ab 5,5 133"],
                "depth {depth}, gc stress {stress}"
            );
        }
    }
}

#[test]
fn a_deep_pure_expression_still_computes_its_value() {
    let (mut engine, out) = engine(false);
    let mut e = String::from("1");
    for i in 0..2000 {
        e = format!("({i} + {e})");
    }
    engine
        .run(&format!(
            "function f() {{ let a = 2; return a * {e}; }} print(f());"
        ))
        .unwrap();
    // 2 * (1 + 0 + 1 + ... + 1999)
    assert_eq!(*out.borrow(), [(2 * (1 + 1999 * 2000 / 2)).to_string()]);
}

/// Many top-level functions, each with its own parameters, locals and a
/// closure: every function must still get exactly its own bindings as
/// registers or environment slots.
#[test]
fn thousands_of_functions_each_get_their_own_locals() {
    const N: usize = 3000;
    let mut src = String::new();
    for i in 0..N {
        src.push_str(&format!(
            "function f{i}(a) {{ let b = a + {i}; let c = b * 2; \
             const g = () => c - a; return g() + b; }}\n"
        ));
    }
    src.push_str("let total = 0;\n");
    for i in 0..N {
        src.push_str(&format!("total += f{i}(1);\n"));
    }
    src.push_str("print(total);");
    for stress in [false, true] {
        let (mut engine, out) = engine(stress);
        engine.run(&src).unwrap();
        // f_i(1): b = 1 + i, c = 2b, g() = 2b - 1, result 3b - 1 = 3i + 2.
        let want: usize = (0..N).map(|i| 3 * i + 2).sum();
        assert_eq!(*out.borrow(), [want.to_string()], "gc stress {stress}");
    }
}
