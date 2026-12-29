//! Strings and globals in the interpreter (task 1.7c, D-050): the
//! compiler's Node.js-checked script cases (scripts and globals, strings,
//! default parameters) run on the real interpreter, with the heap verifier
//! on and again under GC stress, and must give Node's result. Plus what
//! only the interpreter has: string cells that aren't interned, the
//! global environment surviving collections between scripts.

use ferrojs_bytecode::ErrorKind;
use ferrojs_compiler::compile_script_source;
use ferrojs_core::gc::CxOptions;
use ferrojs_core::heap::HeapOptions;
use ferrojs_value::{Kind, Value};
use ferrojs_vm::interp::Outcome;
use ferrojs_vm::{Vm, VmOptions};

include!("../../ferrojs-compiler/tests/common/script_cases.rs");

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

/// The same rendering as the Node.js side of the harness.
fn show(vm: &Vm, v: Value) -> String {
    if let Some(units) = vm.string_units(v) {
        let units: Vec<String> = units.iter().map(|u| format!("{u:x}")).collect();
        return format!("s:{}", units.join(","));
    }
    match v.kind() {
        Kind::Undefined => "undefined".into(),
        Kind::Null => "null".into(),
        Kind::Bool(b) => b.to_string(),
        Kind::Object(_) => "function".into(),
        _ => match v.as_number() {
            Some(d) if d.is_nan() => "NaN".into(),
            Some(d) => format!("n:{:016x}", d.to_bits()),
            None => format!("{v:?}"),
        },
    }
}

/// Runs each script in order on one VM, then reports `result`.
fn run_scripts(vm: &mut Vm, sources: &[&str]) -> String {
    for src in sources {
        let f = compile_script_source(src).unwrap_or_else(|e| panic!("{src}: {e}"));
        let base = vm.stack_top();
        let out = vm.run_script(&f).expect("loads");
        assert_eq!(vm.stack_top(), base, "the stack unwinds after a run");
        match out {
            Outcome::Returned(_) => {}
            Outcome::Threw(v, e) => {
                return match e {
                    Some(
                        ErrorKind::UninitializedBinding
                        | ErrorKind::UnresolvableReference
                        | ErrorKind::InvalidAssignmentTarget
                        | ErrorKind::ThisAlreadyBound,
                    ) => "throw:ReferenceError".into(),
                    Some(
                        ErrorKind::ConstAssignment
                        | ErrorKind::NotCallable
                        | ErrorKind::NullishBase
                        | ErrorKind::NotAnObject
                        | ErrorKind::PropertyRefused
                        | ErrorKind::HostResult
                        | ErrorKind::NotAConstructor
                        | ErrorKind::BadInstanceOf
                        | ErrorKind::RestrictedProperty
                        | ErrorKind::NotIterable
                        | ErrorKind::ClassConstructorCall
                        | ErrorKind::BadHeritage
                        | ErrorKind::DerivedReturn,
                    ) => "throw:TypeError".into(),
                    Some(ErrorKind::GlobalRedeclaration) => "throw:SyntaxError".into(),
                    Some(ErrorKind::StackOverflow) => "throw:RangeError".into(),
                    // A thrown error object: its name, as the Node side
                    // prints it.
                    None => match vm.error_summary(v) {
                        Some((name, _)) => format!("throw:{name}"),
                        None => format!("throw:{}", show(vm, v)),
                    },
                };
            }
            other => return format!("{other:?}"),
        }
    }
    match vm.global("result") {
        Some(v) => show(vm, v),
        None => "no result".into(),
    }
}

fn match_node(cases: &[&[&str]]) {
    let Some(expected) = node_results(cases) else {
        eprintln!("node is not on the PATH; skipping the Node comparison");
        return;
    };
    assert_eq!(expected.len(), cases.len());
    for stress in [false, true] {
        for (case, want) in cases.iter().zip(&expected) {
            let got = run_scripts(&mut vm(stress), case);
            assert_eq!(&got, want, "{case:?} (gc stress: {stress})");
        }
    }
}

#[test]
fn scripts_match_node() {
    match_node(SCRIPT_CASES);
}

#[test]
fn strings_match_node() {
    match_node(STRING_CASES);
}

#[test]
fn default_parameters_match_node() {
    match_node(DEFAULT_CASES);
}

#[test]
fn properties_match_node() {
    match_node(PROPERTY_CASES);
}

/// Classes (task 1.12e): only the interpreter runs them (the toy context
/// has no objects with prototypes).
const CLASS_CASES: &[&[&str]] = &[
    &["class A { constructor(x) { this.x = x; } m() { return this.x * 2; } } var result = new A(21).m();"],
    &["class A {} var result = typeof A;"],
    &["class A { constructor(a, b) {} } var result = A.length + A.name;"],
    &["class A {} var result = A.prototype.constructor === A;"],
    &["class A { static s() { return 's'; } } var result = A.s();"],
    &["class A { get g() { return 'got'; } set g(v) { this.v = v; } } var a = new A(); a.g = 3; var result = a.g + a.v;"],
    &["class A {} try { A(); } catch (e) { var result = e.name; }"],
    &["class A { m() {} } try { new A.prototype.m(); } catch (e) { var result = e.name; }"],
    &["class A { f = 1; g = this.f + 1; } var a = new A(); var result = a.f + a.g;"],
    &["class A { static n = 5; static m = A.n + 1; } var result = A.m;"],
    &["class A { static { this.init = 'yes'; } } var result = A.init;"],
    &["class A { constructor() { this.k = 'base'; } } class B extends A {} var result = new B().k;"],
    &["class A { constructor(v) { this.v = v; } } class B extends A { constructor() { super(7); this.w = this.v + 1; } } var result = new B().w;"],
    &["class A { m() { return 'A'; } } class B extends A { m() { return super.m() + 'B'; } } var result = new B().m();"],
    &["class A { static m() { return 'sA'; } } class B extends A { static m() { return super.m() + 'B'; } } var result = B.m();"],
    &["class A {} class B extends A { constructor() { this.x = 1; super(); } } try { new B(); } catch (e) { var result = e.name; }"],
    &["class A {} class B extends A { constructor() {} } try { new B(); } catch (e) { var result = e.name; }"],
    &["class A {} class B extends A { constructor() { super(); super(); } } try { new B(); } catch (e) { var result = e.name; }"],
    &["class A {} class B extends A { constructor() { return 5; } } try { new B(); } catch (e) { var result = e.name; }"],
    &["class A {} class B extends A { constructor() { return { o: 'obj' }; } } var result = new B().o;"],
    &["class A { constructor() { return 5; } } var result = typeof new A();"],
    &["try { class A extends 3 {} } catch (e) { var result = e.name; }"],
    &["class A extends null {} try { new A(); } catch (e) { var result = e.name; }"],
    &["class A { a = 'A'; } class B extends A { b = this.a + 'B'; } var result = new B().b;"],
    &["var n = 0; class A { [++n] = n; static [++n] = n; } var result = n + new A()[1] + A[2];"],
    &["class A { ['x' + 1]() { return 'cm'; } } var result = new A().x1() + A.prototype.x1.name;"],
    &["var C = class Inner { who() { return Inner; } }; var result = new C().who() === C;"],
    &["class K { static me() { return K; } } var S = K; K = 0; var result = S.me() === S;"],
    &["class K { static f() { K = 1; } } try { K.f(); } catch (e) { var result = e.name; }"],
    &["let L = class { static n = this.name; }; var result = L.n;"],
    &["class P { set v(x) { this.got = x; } } class Q extends P { put() { super.v = 'set'; return this.got; } } var result = new Q().put();"],
    &["class P {} class Q extends P { put() { super.w = 3; super.w += 4; return this.w; } } var result = new Q().put();"],
    &["class E extends Error { constructor(m) { super(m); } } var e = new E('msg'); var result = e.message + (e instanceof E) + (e instanceof Error);"],
    &["class A { x = 1; } class B extends A {} class C extends B { y = this.x + 1; } var result = new C().y;"],
    &["function make(v) { return class { f = v; m() { return v; } }; } var C = make('cap'); var result = new C().f + new C().m();"],
    &["class A { constructor(a = this.k) { this.a = a; } k = 'field-first'; } var result = new A().a;"],
    &["class A { constructor() { this.t = new.target === A; } } class B extends A {} var result = new A().t + '' + new B().t;"],
    &["class A { static { let f = () => 2; A.v = f(); } } var result = A.v;"],
    // A class expression's name inside a field initializer: the
    // initializer's synthetic function reaches it through the class
    // environment, referenced or not (found by the `gen_features` fuzz
    // target; the compiler panicked).
    &["class A { f = class B {}; } var result = new A().f.name;"],
    &["class A { static f = (class K {}); } var result = A.f.name;"],
    &["var result = new (class K { f = new (class K {})(); })().f instanceof Object;"],
    &["class A { f = (class B { static n = B.name; }).n; } var result = new A().f;"],
    &["class A { f = [class B { [B] = 1; }]; } var result; try { new A(); } catch (e) { result = e.name; }"],
    &["class A { f = class B extends A { g = class C {}; }; } var result = new (new A().f)().g.name;"],
];

#[test]
fn classes_match_node() {
    match_node(CLASS_CASES);
}

/// The arguments object and lexical `this` (task 1.12d, D-095).
const ARGUMENTS_CASES: &[&[&str]] = &[
    &["function f() { return arguments.length; } var result = f(1, 2, 3);"],
    &["function f(a) { return arguments[2]; } var result = f(1, 2, 'x');"],
    &["function f() { return typeof arguments; } var result = f();"],
    &["function f() { return arguments[0]; } var result = f();"],
    // Mapped: writes go both ways while mapped.
    &["function f(a, b) { arguments[0] = 9; b = 7; return a * 10 + arguments[1]; } var result = f(1, 2);"],
    &["function f(a) { a = 5; return arguments[0]; } var result = f(1);"],
    &["function f(a) { a++; a += 2; return arguments[0]; } var result = f(1);"],
    // Not mapped: parameters without an argument.
    &["function f(a, b) { b = 5; return arguments[1] + ':' + arguments.length; } var result = f(1);"],
    &["function f(a) { arguments[0] = 5; return a; } var result = f();"],
    // Delete ends the mapping; the parameter keeps the last value.
    &["function f(a) { arguments[0] = 2; delete arguments[0]; return a; } var result = f(1);"],
    &["function f(a) { delete arguments[0]; a = 3; return arguments[0]; } var result = f(1);"],
    &["function f(a) { delete arguments[0]; arguments[0] = 4; return a + ':' + arguments[0]; } var result = f(1);"],
    &["function f(a) { delete arguments[0]; return 0 in arguments; } var result = f(1);"],
    // Unmapped: strict functions and non-simple parameter lists.
    &["function f(a) { 'use strict'; arguments[0] = 9; return a; } var result = f(1);"],
    &["function f(a) { 'use strict'; a = 9; return arguments[0]; } var result = f(1);"],
    &["function f(a = 0) { a = 9; return arguments[0]; } var result = f(1);"],
    &["function f(a = arguments.length) { return a; } var result = f(undefined, 2, 3);"],
    // callee.
    &["function f() { return arguments.callee === f; } var result = f();"],
    &["function f() { 'use strict'; return arguments.callee; } var result = f();"],
    &["function f() { 'use strict'; arguments.callee = 1; } var result = f();"],
    &["function f() { 'use strict'; return 'callee' in arguments; } var result = f();"],
    // Own property attributes (no Object.getOwnPropertyDescriptor yet).
    &["function f() { var s = 0; for (var i = 0; i < arguments.length; i++) s += arguments[i]; return s; } var result = f(1, 2, 3);"],
    &["function f() { arguments.length = 7; return arguments.length; } var result = f();"],
    &["function f() { return delete arguments.length && !('length' in arguments); } var result = f();"],
    &["function f() { 'use strict'; return delete arguments.callee; } var result = f();"],
    &["function f() { return delete arguments.callee; } var result = f();"],
    // Closures and arrows.
    &["function f(a) { var g = function () { return a; }; arguments[0] = 'x'; return g(); } var result = f(1);"],
    &["function f(a) { var g = function () { a = 'y'; }; g(); return arguments[0]; } var result = f(1);"],
    &["function f(a) { return (() => arguments[0] + a)(); } var result = f(4);"],
    &["function f() { var g = () => () => arguments.length; return g()(); } var result = f(1, 2);"],
    &["function f() { arguments = 3; return arguments; } var result = f();"],
    &["function f(a) { function g() { return arguments.length; } return g() + ':' + arguments.length; } var result = f(1, 2);"],
    &["function f(a) { var a = 8; return arguments[0]; } var result = f(1);"],
    &["function f(a) { function a() {} return typeof arguments[0]; } var result = f(1);"],
    &["function f(a) { { let arguments = 2; } return arguments.length; } var result = f(1);"],
    &["function f(arguments) { return arguments; } var result = f(6);"],
    &["function f() { var arguments; return arguments.length; } var result = f(1, 2);"],
    &["function f(a) { var arguments = 5; a = 2; return arguments; } var result = f(1);"],
    &["function f(a) { var arguments; arguments[0] = 3; return a; } var result = f(1);"],
    &["function f(a) { var arguments = 5; return (() => a)(); } var result = f(1);"],
    &["function f() { function arguments() {} return typeof arguments; } var result = f();"],
    &["var arguments = 3; var result = (() => arguments)();"],
    &["function f() { return arguments; } var a = f(1), b = f(1); var result = a !== b;"],
    &["var result = (function (a) { return arguments.length; })(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12);"],
    // Lexical and top-level `this`.
    &["var result = this === (() => this)();"],
    &["var v = 3; var result = this.v;"],
    &["'use strict'; var result = typeof this;"],
    &["function f() { return (() => this)(); } var result = f() === this;"],
    &["function f() { 'use strict'; return (() => this)(); } var result = f();"],
    &["var o = { v: 42, m: function () { return (() => (() => this.v)())(); } }; var result = o.m();"],
    &["var o = { v: 1, m: function () { var g = () => this; return g() === o; } }; var result = o.m();"],
    &["function F() { this.v = 5; var g = () => this.v; this.w = g(); } var result = new F().w;"],
];

#[test]
fn arguments_match_node() {
    match_node(ARGUMENTS_CASES);
}

fn text(vm: &Vm, v: Value) -> String {
    String::from_utf16(&vm.string_units(v).expect("a string")).unwrap()
}

#[test]
fn globals_and_strings_survive_collections_between_scripts() {
    let mut vm = vm(true);
    let scripts = [
        "var s = 'a'; let t = ''; const f = () => s + t; implicit = 'i' + 1;",
        "for (let i = 0; i < 20; i++) { s = s + i; t = `${t}${i % 3}`; }",
        "var result = f() + implicit;",
    ];
    for src in scripts {
        let f = compile_script_source(src).unwrap();
        assert!(matches!(vm.run_script(&f).unwrap(), Outcome::Returned(_)));
        vm.cx.collect();
    }
    let want = {
        let (mut s, mut t) = (String::from("a"), String::new());
        for i in 0..20 {
            s += &i.to_string();
            t += &(i % 3).to_string();
        }
        format!("{s}{t}i1")
    };
    let result = vm.global("result").unwrap();
    assert_eq!(text(&vm, result), want);
    let t = vm.global("t").unwrap();
    assert_eq!(text(&vm, t).len(), 20);
    assert!(matches!(vm.global("f").unwrap().kind(), Kind::Object(_)));
    assert!(vm.cx.collections() > 20, "stress mode collected");
}

#[test]
fn run_time_strings_are_fresh_cells_and_constants_are_atoms() {
    let mut vm = vm(false);
    let f = compile_script_source("var a = 'ab', b = 'a' + 'b', c = 'ab';").unwrap();
    vm.run_script(&f).unwrap();
    let (a, b, c) = (
        vm.global("a").unwrap(),
        vm.global("b").unwrap(),
        vm.global("c").unwrap(),
    );
    assert_eq!(a, c, "constants are interned");
    assert_ne!(a, b, "concatenation makes a new cell");
    assert_eq!(vm.string_units(a), vm.string_units(b));
    let f = compile_script_source("var result = a === b && a == b && !(a < b) && a <= b;").unwrap();
    vm.run_script(&f).unwrap();
    assert_eq!(vm.global("result"), Some(Value::TRUE));
}

#[test]
fn lexical_bindings_report_their_tdz_and_a_failed_script_keeps_its_declarations() {
    let mut vm = vm(false);
    // The declaration happens before the throw; the binding stays in its
    // TDZ for good (as in Node.js).
    let f = compile_script_source("let late = (() => { throw 1; })();").unwrap();
    assert_eq!(
        vm.run_script(&f).unwrap(),
        Outcome::Threw(Value::from_i32(1), None)
    );
    assert_eq!(vm.global("late"), Some(Value::UNINITIALIZED));
    let f = compile_script_source("late = 2;").unwrap();
    let out = vm.run_script(&f).unwrap();
    assert_threw(&vm, out, ErrorKind::UninitializedBinding);
    let f = compile_script_source("var late;").unwrap();
    let out = vm.run_script(&f).unwrap();
    assert_threw(&vm, out, ErrorKind::GlobalRedeclaration);
    assert_eq!(vm.global("missing"), None);
}

#[test]
fn many_lexical_bindings_grow_the_environment() {
    let mut vm = vm(true);
    let run = |vm: &mut Vm, src: &str| vm.run_script(&compile_script_source(src).unwrap());
    assert!(matches!(
        run(&mut vm, "let first = 'f' + 1;").unwrap(),
        Outcome::Returned(_)
    ));
    let decls: Vec<String> = (0..300).map(|i| format!("let g{i} = 'v' + {i};")).collect();
    assert!(matches!(
        run(&mut vm, &decls.join("\n")).unwrap(),
        Outcome::Returned(_)
    ));
    for i in [0, 7, 8, 63, 64, 299] {
        let v = vm.global(&format!("g{i}")).unwrap();
        assert_eq!(text(&vm, v), format!("v{i}"));
    }
    let first = vm.global("first").unwrap();
    assert_eq!(text(&vm, first), "f1", "values move with the environment");
    // Bindings declared before the environment grew are still in their
    // TDZ after it.
    let decls: Vec<String> = (0..400).map(|i| format!("h{i} = {i}")).collect();
    let src = format!("let h = h1, {};", decls.join(", "));
    let out = run(&mut vm, &src).unwrap();
    assert_threw(&vm, out, ErrorKind::UninitializedBinding);
}

/// Property cases only the interpreter can run (the toy context has no
/// lone surrogates, shapes or elements stores).
const INTERP_PROPERTY_CASES: &[&[&str]] = &[
    &["var s = '\\u{1F600}'; var result = s[0] + '|' + s[1] + '|' + s.length;"],
    &["var o = {}; for (var i = 0; i < 200; i++) o['p' + i] = i; delete o.p7; o.p199 += 1; var s = 0; for (var i = 0; i < 200; i++) if ('p' + i in o) s += o['p' + i]; var result = s;"],
    &["var o = { a: 1, b: 2, c: 3, d: 4, e: 5, f: 6 }; delete o.b; delete o.f; o.g = 7; var result = o.a + o.c + o.d + o.e + o.g + ('b' in o) + ('f' in o);"],
    &["var o = {}; o[4000000000] = 'far'; o[2] = 'near'; o[1e6] = 'mid'; var result = o[4e9] + o[2] + o[1000000] + (delete o[1e6]) + (1e6 in o);"],
    &["var objs = {}; for (let i = 0; i < 50; i++) objs[i] = { v: 'x' + i, n: { m: i } }; var s = ''; for (let i = 0; i < 50; i += 7) s += objs[i].v + objs[i].n.m; var result = s;"],
];

#[test]
fn interpreter_properties_match_node() {
    match_node(INTERP_PROPERTY_CASES);
}

#[test]
fn objects_survive_collections_between_scripts() {
    let mut vm = vm(true);
    let scripts = [
        "var o = { a: 'x' + 1, n: { s: 'deep' + 2 } }; var k = 'key' + 3;",
        "o[k] = { list: {} }; for (let i = 0; i < 30; i++) o[k].list[i] = 'e' + i;",
        "delete o.a; o.b = o.n; var result = o.b.s + o[k].list[29] + ('a' in o);",
    ];
    for src in scripts {
        let f = compile_script_source(src).unwrap();
        assert!(
            matches!(vm.run_script(&f).unwrap(), Outcome::Returned(_)),
            "{src}"
        );
        vm.cx.collect();
    }
    let result = vm.global("result").unwrap();
    assert_eq!(text(&vm, result), "deep2e29false");
}

#[test]
fn reading_an_unknown_computed_key_interns_nothing() {
    let mut vm = vm(false);
    let run = |vm: &mut Vm, src: &str| vm.run_script(&compile_script_source(src).unwrap());
    run(&mut vm, "var o = { a: 1 }; var k = 'never' + 'written';").unwrap();
    let atoms = vm.tables.atom_count();
    let out = run(
        &mut vm,
        "var r = o[k] === undefined && !(k in o) && delete o[k];",
    )
    .unwrap();
    assert!(matches!(out, Outcome::Returned(_)));
    assert_eq!(vm.global("r"), Some(Value::TRUE));
    // The script's own constants (`r`) may be new; `neverwritten` isn't.
    assert!(vm.tables.atom_count() <= atoms + 1);
    run(&mut vm, "o[k] = 2;").unwrap();
    assert!(vm.tables.atom_count() > atoms);
}

#[test]
fn inherited_object_prototype_names_fail_cleanly() {
    // Object.prototype's own methods exist since 1.13a; the Annex B
    // ones don't yet.
    for src in [
        "var o = {}; o.__proto__ = { a: 1 };",
        "var o = {}; var result = o.__proto__;",
        "var o = {}; o['__proto__'] = 1;",
    ] {
        let f = compile_script_source(src).unwrap();
        assert_eq!(
            vm(false).run_script(&f).unwrap(),
            Outcome::Threw(Value::UNDEFINED, None),
            "{src}"
        );
    }
}

/// Getters and setters (task 1.8e, D-059): the toy context has no
/// accessors, so these run on the interpreter only.
const ACCESSOR_CASES: &[&[&str]] = &[
    &["'use strict'; var o = { _x: 2, get x() { return this._x * 10; } }; var result = o.x + o['x'];"],
    &["'use strict'; var log = ''; var o = { set x(v) { log += 'set' + v; } }; o.x = 1; o['x'] = 2; var result = log + (o.x === undefined);"],
    &["'use strict'; var o = { _v: 1, get v() { return this._v; }, set v(n) { this._v = n * 2; } }; o.v = 5; o.v += 1; o.v++; var result = o.v + ',' + o._v;"],
    &["'use strict'; var o = { set x(v) { return 99; } }; var r = (o.x = 7); var result = r;"],
    &["'use strict'; var o = { get x() { return 1; } }; try { o.x = 2; var result = 'no'; } catch (e) { var result = 'caught'; }"],
    &["var o = { get x() { return 1; } }; o.x = 2; var result = o.x;"],
    &["'use strict'; var o = { get x() { throw 'boom'; } }; var result; try { result = o.x; } catch (e) { result = 'caught ' + e; }"],
    &["'use strict'; var o = { set x(v) { throw v + 1; } }; var result; try { o.x = 41; } catch (e) { result = e; }"],
    &["'use strict'; var o = { get m() { var self = this; return function (a) { return self.k + a; }; }, k: 3 }; var result = o.m(4);"],
    &["'use strict'; var o = { get x() { return 1; }, x: 2 }; var result = o.x;"],
    &["'use strict'; var o = { x: 2, get x() { return 1; } }; var result = o.x;"],
    &["'use strict'; var o = { get x() { return 'g'; }, set x(v) { this.y = v; } }; o.x = 'w'; var result = o.x + o.y;"],
    &["'use strict'; var o = { set x(v) { this.y = v; }, get x() { return 'g'; } }; o.x = 'w'; var result = o.x + o.y;"],
    &["'use strict'; var o = { set x(v) {} }; var result = o.x;"],
    &["'use strict'; var k = 'dyn'; var o = { get [k + 1]() { return 'c'; } }; var result = o.dyn1 + ('dyn1' in o) + (delete o.dyn1) + ('dyn1' in o);"],
    &["'use strict'; var o = { get 'a b'() { return 'ab'; }, get 1.5() { return 'f'; } }; var result = o['a b'] + o[1.5];"],
    &["'use strict'; var n = 0; var o = { get x() { n++; return n < 50 ? this.x + 1 : 0; } }; var result = o.x;"],
    &["'use strict'; var o = { get x() { return this.x; } }; var result; try { o.x; } catch (e) { result = 'overflow'; }"],
    &["'use strict'; function f(a) { return a * 3; } var o = { get x() { return f(7); } }; var result = o.x;"],
    &["'use strict'; var o = { a: { get b() { return { get c() { return 'deep'; } }; } } }; var result = o.a.b.c;"],
    &["'use strict'; var o = { get x() { return 1; } }; var s = 0; for (var i = 0; i < 1000; i++) s += o.x; var result = s;"],
    &["'use strict'; var o = { get x() { return 1; } }; var result = typeof o.x + ('x' in o);"],
];

#[test]
fn accessors_match_node() {
    match_node(ACCESSOR_CASES);
}

/// Error objects (task 1.10c, D-064): errors the engine throws are real
/// `TypeError`, `ReferenceError`, ... objects; the error constructors,
/// `Error.prototype.toString` and a minimal `String()`.
const ERROR_CASES: &[&[&str]] = &[
    &["var result; try { null.x; } catch (e) { result = (e instanceof TypeError) + ',' + (e instanceof Error) + ',' + (e.constructor === TypeError) + ',' + e.name + ',' + typeof e.message; }"],
    &["var result; try { missing; } catch (e) { result = e.name + (e instanceof ReferenceError) + (e instanceof TypeError); }"],
    &["'use strict'; var result; const k = 1; try { k = 2; } catch (e) { result = e.name + (e.constructor === TypeError); }"],
    &["var result; function r() { return 1 + r(); } try { r(); } catch (e) { result = e.name + (e instanceof RangeError); }"],
    &["var result; try { (void 0)(); } catch (e) { result = e.name; } try { new (function () {}.x)(); } catch (e) { result += e.name; }"],
    &["var result; try { 1 in 2; } catch (e) { result = e.name; } try { ({}) instanceof 3; } catch (e) { result += e.name; }"],
    &["var result; try { undefinedFn(); } catch (e) { result = typeof e.message + (e.message.length > 0); }"],
    &["var e = new TypeError('boom'); var result = e.message + ',' + e.name + ',' + (e instanceof Error) + ',' + (e instanceof TypeError) + ',' + ('message' in e);"],
    &["var e = RangeError('x'); var result = (e instanceof RangeError) + e.message + (Error('y') instanceof Error);"],
    &["var e = new Error(); var a = e.message; delete Error.prototype.message; var result = a + '|' + e.message;"],
    &["var result = new TypeError('bad').toString() + '|' + new Error().toString() + '|' + String(new SyntaxError('s')) + '|' + new RangeError('r').toString();"],
    &["var e = new Error('m'); e.name = ''; var a = e.toString(); e.name = undefined; var b = e.toString(); e.message = ''; e.name = 'N'; var c = e.toString(); e.message = undefined; e.name = 7; var result = a + '|' + b + '|' + c + '|' + e.toString();"],
    &["var result; var t = new Error().toString; try { t(); } catch (e) { result = e.name; }"],
    &["var o = { toString: new Error().toString, name: 'Own', message: 'msg' }; var result = o.toString() + '|' + String(o);"],
    &["var e = new Error('m', { cause: 42 }); var result = e.cause + ',' + ('cause' in new Error('m', {})) + ',' + ('cause' in new Error('m', 5)) + ',' + ('cause' in new Error('m', { cause: undefined }));"],
    &["var e = new TypeError('m', { get cause() { return 1; }, cause: 'data' }); var result = e.cause;"],
    &["var result = new Error(42).message + typeof new Error(42).message + new Error(null).message + new Error(true).message + new Error(undefined).message;"],
    &["var result = (TypeError.prototype instanceof Error) + ',' + (Error.prototype instanceof Error) + ',' + TypeError.prototype.name + ',' + (TypeError.prototype.constructor === TypeError) + ',' + TypeError.length + Error.length + ',' + TypeError.name + ',' + Error.prototype.toString.name + Error.prototype.toString.length;"],
    &["var result = typeof Error + typeof TypeError.prototype + typeof Error.prototype.toString + typeof EvalError + typeof URIError + new URIError('u').name + new EvalError().name + ReferenceError.prototype.message.length;"],
    &["var result; try { new (new Error().toString)(); } catch (e) { result = e.name; }"],
    &["var result = String() + '|' + String(1.5) + '|' + String(null) + '|' + String(undefined) + '|' + String(true) + '|' + String('s') + '|' + String(-0) + '|' + String.length + String.name;"],
    &["Error = 5; var result = Error;"],
    &["var e = new Error('a'); e.message = 'b'; var result = e.message + delete e.message + e.message;"],
    &["var result; var e = new Error('m'); e.name = e; try { String(e); } catch (x) { result = x.name; }"],
    &["var e = new Error('inner'); var o = new Error('outer'); o.name = e; var result = o.toString();"],
    &["var result = TypeError.prototype.toString === Error.prototype.toString;"],
    &["throw new TypeError('uncaught');"],
    &["function F() { this.name = 'Custom'; } throw new F();"],
    &["var result; try { throw new SyntaxError('s'); } catch (e) { result = e.name + e.message; }"],
];

#[test]
fn errors_match_node() {
    match_node(ERROR_CASES);
}

#[test]
fn to_string_of_what_needs_script_code_fails_cleanly() {
    // Built-ins call script functions since 1.13a (builtin_object.rs),
    // Function.prototype.toString exists since 1.13b, wrapper objects
    // since 1.13d and String's functions since 1.13e; `String.raw` and
    // `normalize` come later.
    for src in ["var result = String.raw;", "var result = 'a'.normalize();"] {
        let f = compile_script_source(src).unwrap();
        assert_eq!(
            vm(false).run_script(&f).unwrap(),
            Outcome::Threw(Value::UNDEFINED, None),
            "{src}"
        );
    }
}

#[test]
fn engine_errors_survive_collections_and_keep_their_kind() {
    for stress in [false, true] {
        let mut vm = vm(stress);
        let f = compile_script_source(
            "var kept = {}; var i = 0; for (; i < 50; i++) { try { null.x; } catch (e) { kept[i] = e; } } var result = kept[0] !== kept[1] && kept[49].name;",
        )
        .unwrap();
        assert!(matches!(vm.run_script(&f).unwrap(), Outcome::Returned(_)));
        let v = vm.global("result").unwrap();
        assert_eq!(
            vm.string_units(v)
                .map(|u| String::from_utf16_lossy(&u))
                .as_deref(),
            Some("TypeError")
        );
        let f = compile_script_source("undefined.y;").unwrap();
        let out = vm.run_script(&f).unwrap();
        assert_threw(&vm, out, ErrorKind::NullishBase);
    }
}

#[test]
fn index_accessors_fail_cleanly() {
    // The elements store has no accessors yet (D-040).
    for src in [
        "var o = { get 0() { return 1; } };",
        "var o = { set [2](v) {} };",
    ] {
        let f = compile_script_source(src).unwrap();
        assert_eq!(
            vm(false).run_script(&f).unwrap(),
            Outcome::Threw(Value::UNDEFINED, None),
            "{src}"
        );
    }
}

/// Functions as objects (task 1.10a, D-057): own properties, `length`,
/// `name`, `prototype` and `constructor`, attributes, host functions.
/// Interpreter only: the toy context has no function objects.
const FUNCTION_OBJECT_CASES: &[&[&str]] = &[
    &["function f() {} f.x = 5; var result = f.x;"],
    &["function f(a, b, c = 1, d) {} var result = f.length;"],
    &["function f() {} var result = f.name;"],
    &["var result = (function named() {}).name;"],
    &["var result = (function () {}).name;"],
    &["var o = { m() {} }; var result = o.m.name;"],
    &["var o = { g: function () {} }; var result = o.g.name;"],
    &["var o = { h: () => 1 }; var result = o.h.name;"],
    &["var o = { k: function named() {} }; var result = o.k.name;"],
    &["var o = { 'a b': function () {} }; var result = o['a b'].name;"],
    &["function f() {} var result = typeof f.prototype;"],
    &["function f() {} var result = f.prototype.constructor === f;"],
    &["var o = { m() {} }; var result = o.m.prototype;"],
    &["var a = () => 1; var result = a.prototype;"],
    &["function f() {} f.name = 'other'; var result = f.name;"],
    &["function f() {} var result = delete f.name; result = result + ':' + f.name;"],
    &["function f() {} var result = delete f.prototype;"],
    &["function f() {} var result = delete f.length; result = result + ':' + f.length;"],
    &["function f() {} f.prototype = 3; var result = f.prototype;"],
    &["'use strict'; function f() {} f.name = 'x'; var result = 1;"],
    &["'use strict'; function f() {} f.length = 2; var result = 1;"],
    &["function f() {} var result = '' + ('length' in f) + ('name' in f) + ('prototype' in f) + ('x' in f);"],
    &["function f() {} var p = f.prototype; f.prototype.y = 1; var result = f.prototype === p && p.y;"],
    &["function f() {} function g() {} var result = f.prototype === g.prototype;"],
    &["function mk() { return function () {}; } var result = mk().prototype === mk().prototype;"],
    &["var c = 0; function f() { c++; } f.self = f; f.self.self(); var result = c;"],
    &["function f() { return f.count = (f.count || 0) + 1; } f(); f(); var result = f.count;"],
    &["function f() { 'use strict'; return this; } var o = { f: f }; var result = o.f() === o;"],
    &["var fs = {}; for (let i = 0; i < 5; i++) { var g = () => i; g.tag = i * 10; fs[i] = g; } var result = fs[3]() + fs[3].tag;"],
    &["function f() {} f[0] = 'zero'; f[1] = 'one'; var result = f[0] + f[1];"],
    &["var result = typeof (() => {}) + typeof function () {} + typeof {};"],
];

#[test]
fn function_objects_match_node() {
    match_node(FUNCTION_OBJECT_CASES);
}

#[test]
fn closures_keep_their_environment_and_properties_across_collections() {
    let mut vm = vm(true);
    let scripts = [
        "function counter() { let n = 0; const inc = () => ++n; inc.tag = 'c'; return inc; } \
         var a = counter(), b = counter();",
        "a(); a(); b();",
        "var result = a() * 10 + b() + a.tag + (a.prototype === undefined);",
    ];
    for src in scripts {
        let f = compile_script_source(src).unwrap();
        assert!(matches!(vm.run_script(&f).unwrap(), Outcome::Returned(_)));
        vm.cx.collect();
    }
    let result = vm.global("result").unwrap();
    assert_eq!(text(&vm, result), "32ctrue");
}

/// Review findings (1.10a): methods under computed keys are not
/// constructors; parenthesized anonymous functions are named.
const FUNCTION_OBJECT_CASES_2: &[&[&str]] = &[
    &["var o = { ['m']() {} }; var result = o.m.prototype;"],
    &["var o = { y: (function () {}) }; var result = o.y.name;"],
    &["var o = { z: (() => 1) }; var result = o.z.name;"],
];

#[test]
fn function_objects_match_node_2() {
    match_node(FUNCTION_OBJECT_CASES_2);
}

/// `Function.prototype`'s `arguments` and `caller` accessors don't exist
/// yet: a function base fails cleanly instead of answering `undefined` or
/// `false`.
#[test]
fn missing_function_prototype_names_fail_cleanly() {
    for src in [
        "function f() {} var result = typeof f.caller;",
        "function f() {} var result = 'arguments' in f;",
    ] {
        let got = run_scripts(&mut vm(false), &[src]);
        assert!(got.starts_with("throw:"), "{src}: {got}");
    }
    // An own property of that name is fine.
    let got = run_scripts(
        &mut vm(false),
        &["function f() {} f.caller = 3; var result = f.caller;"],
    );
    assert_eq!(got, "n:4008000000000000");
}

/// `Function.prototype.call`, `apply`, `bind` and `toString` (task
/// 1.13b, D-090 to D-093), checked against Node, with and without GC
/// stress (bound functions hold their target, `this` and arguments in a
/// traced cell).
const FUNCTION_METHOD_CASES: &[&[&str]] = &[
    &["function f(a, b) { return this.x + a + b; } var result = f.call({ x: 1 }, 2, 3);"],
    &["function f(a, b) { return this.x + a + b; } var result = f.apply({ x: 1 }, { length: 2, 0: 2, 1: 3 });"],
    &["function f() { return this; } function top() { return this; } var result = f.apply(null) === top() && f.call() === top() && f.call(undefined) === top();"],
    &["function f(a) { return a; } var result = f.apply(null, undefined);"],
    &["function f(a, b) { return a + b; } var result = f.apply(null, { length: 3.7, 0: 'p', 1: 'q', 2: 'r' });"],
    &["function f(a, b) { return '' + a + b; } var result = f.apply(null, { length: -1, 0: 1 });"],
    &["function f(a, b) { return '' + a + b; } var result = f.apply(null, { length: '2', 0: 1, 1: 2 });"],
    &["function f(a, b) { return '' + a + b; } var result = f.apply(null, f.bind(null, 1, 2));"],
    &["function f(a, b, c) { return this.x + a + b + c; } var g = f.bind({ x: 'x' }, 'a'); var result = g('b', 'c') + g.length + g.name;"],
    &["function f(a, b, c) {} var result = f.bind(null, 1, 2, 3, 4).length + ',' + f.bind().length;"],
    &["function f() {} f.name; var g = f.bind(); var h = g.bind(); var result = h.name + ',' + typeof h + ',' + h.prototype;"],
    &["var o = { f: () => 0 }; var result = typeof o.f.bind(null) + o.f.bind(null).name;"],
    &["function P(a, b) { this.s = a + b; } var B = P.bind({ ignored: 1 }, 'a'); var p = new B('b'); var result = p.s + (p instanceof P) + (p instanceof B);"],
    &["function P(a, b, c) { this.s = '' + a + b + c; } var B = P.bind(null, 1).bind(null, 2); var result = new B(3).s;"],
    &["function P() { return new.target === P; } var B = P.bind(null); var result = new B() instanceof P;"],
    &["var E = TypeError.bind(null, 'boom'); var e = new E(); var result = e.message + (e instanceof TypeError) + (e instanceof E);"],
    &["var result = String.bind(null, 'x')();"],
    &["function f(a) { return this.v + a; } var result = f.call.call(f, { v: 1 }, 2);"],
    &["function f(a) { return this.v + a; } var result = f.apply.apply(f, { length: 2, 0: { v: 3 }, 1: { length: 1, 0: 4 } });"],
    &["function f(a) { return this.v + a; } var result = f.call.bind(f, { v: 5 })(6);"],
    &["function f(a) { return a; } var c = f.call; var result = c.call(f, null, 'via call');"],
    &["function rec(n) { return n === 0 ? 'done' : rec.call(null, n - 1); } var result = rec(500);"],
    &["'use strict'; function rec(n) { return n === 0 ? 'tail' : rec.apply(null, { length: 1, 0: n - 1 }); } var result = rec(500);"],
    &["function s() { 'use strict'; return this; } var result = s.call(5) + ',' + s.call(undefined) + ',' + s.bind('b')() + ',' + s.apply(null);"],
    &["var result; try { var f = function () {}; f.call.call(1); } catch (e) { result = e.name; }"],
    &["var result; try { (function () {}).apply(null, 1); } catch (e) { result = e.name; }"],
    &["var result; try { (function () {}).apply(null, 'ab'); } catch (e) { result = e.name; }"],
    &["var result; try { var f = function () {}; new f.call(); } catch (e) { result = e.name; }"],
    &["var result; try { new ((() => 1).bind(null))(); } catch (e) { result = e.name; }"],
    &["var result; try { var f = function () {}; f.bind.call({}); } catch (e) { result = e.name; }"],
    &["var result; try { var f = function () {}; f.toString.call(1); } catch (e) { result = e.name; }"],
    &["var result; try { var f = function () {}; new f.bind(); } catch (e) { result = e.name; }"],
    &["function f() {} var result = f.call.length + ',' + f.apply.length + ',' + f.bind.length + ',' + f.toString.length + f.call.name + f.apply.name + f.bind.name + f.toString.name;"],
    &["var f = function () {}; var result = f.call.call === f.call && typeof f.call.bind(null) === 'function';"],
    &["function f(a) { return this.k + a; } var g = f; for (var i = 0; i < 50; i++) g = g.bind({ k: i }, i); var result = g() + g.name.length;"],
    &["function f() { return 'g'; } var o = { get p() { return 1; } }; var result = f.call(o) + o.p;"],
];

#[test]
fn function_methods_match_node() {
    match_node(FUNCTION_METHOD_CASES);
}

/// `Function.prototype.toString` (minimal, D-093): NativeFunction syntax
/// for every function, with the name of a built-in or a script function.
#[test]
fn function_to_string_is_native_function_syntax() {
    for (src, want) in [
        (
            "function f(a) { return a; } var result = f.toString();",
            "function f() { [native code] }",
        ),
        (
            "function f() {} var result = f.call.toString();",
            "function call() { [native code] }",
        ),
        (
            "function f() {} var result = String(f.bind());",
            "function () { [native code] }",
        ),
        (
            "var result = String(String);",
            "function String() { [native code] }",
        ),
        (
            "var result = TypeError.toString();",
            "function TypeError() { [native code] }",
        ),
        (
            "var o = { get x() {} }; var result = (() => 1).toString();",
            "function () { [native code] }",
        ),
    ] {
        let mut vm = vm(true);
        let got = run_scripts(&mut vm, &[src]);
        assert_eq!(got, show_text(want), "{src}");
    }
}

fn show_text(t: &str) -> String {
    let units: Vec<String> = t.encode_utf16().map(|u| format!("{u:x}")).collect();
    format!("s:{}", units.join(","))
}

/// A cycle through `apply` (`a = [apply, a]`) never reaches a function:
/// it ends in a `RangeError` instead of looping.
#[test]
fn apply_cycles_end_in_a_range_error() {
    let got = run_scripts(
        &mut vm(false),
        &["var ap = (function () {}).apply; var a = { length: 2, 0: ap }; a[1] = a; var result; try { ap.apply(ap, a); } catch (e) { result = e.name; }"],
    );
    assert_eq!(got, show_text("RangeError"));
}

/// Review of 1.13b: long unwrapping work is bounded (and linear), so
/// these end quickly in an error instead of running for minutes.
#[test]
fn long_call_apply_chains_are_bounded() {
    for (src, want) in [
        (
            "var ap = (function () {}).apply; var a = { length: 65536, 0: ap }; a[1] = a; var result; try { ap.apply(ap, a); } catch (e) { result = e.name; }",
            "RangeError",
        ),
        (
            "var c = (function () {}).call; var a = { length: 65536 }; for (var i = 0; i < 65536; i++) a[i] = c; var result; try { c.apply(c, a); } catch (e) { result = e.name; }",
            "RangeError",
        ),
        (
            "var f = function () { return 'end'; }; for (var i = 0; i < 1000; i++) f = f.bind(null, i); var result = f() + (new f() instanceof f);",
            "endtrue",
        ),
    ] {
        let start = std::time::Instant::now();
        let got = run_scripts(&mut vm(false), &[src]);
        assert_eq!(got, show_text(want), "{src}");
        assert!(start.elapsed().as_secs() < 20, "{src} took too long");
    }
}

/// Bound functions survive collections: target, `this` and arguments
/// live only in the bound function's cell.
#[test]
fn bound_functions_survive_collections() {
    let mut vm = vm(true);
    let got = run_scripts(
        &mut vm,
        &[
            "function mk() { var t = { v: 'this' }; return (function (a, b) { return this.v + a + b; }).bind(t, 'A'); } var g = mk();",
            "var junk = {}; for (var i = 0; i < 200; i++) junk = { n: junk, s: 'x' + i };",
            "var result = g('B');",
        ],
    );
    assert_eq!(got, show_text("thisAB"));
}

#[test]
fn accessor_receivers_with_function_objects() {
    // Getters and setters see the object as `this` now that functions are
    // objects (1.10a); a function a getter returns is an ordinary one.
    let got = run_scripts(
        &mut vm(false),
        &["'use strict'; var seen; var o = { get f() { return function () {}; }, get g() { return this; }, set s(v) { seen = this; } }; o.s = 1; var result = (o.g === o) + ',' + (seen === o) + ',' + typeof o.f.prototype;"],
    );
    assert_eq!(got, "s:74,72,75,65,2c,74,72,75,65,2c,6f,62,6a,65,63,74");
}

/// `new`, `new.target`, `instanceof` and sloppy `this` (task 1.10b,
/// D-061). Interpreter only: toy functions are not objects.
const CONSTRUCT_CASES: &[&[&str]] = &[
    &["function P(x, y) { this.x = x; this.y = y; } var p = new P(1, 2); var result = '' + p.x + p.y;"],
    &["function P() {} var result = new P() instanceof P;"],
    &["function P() {} var result = new P().constructor === P;"],
    &["function P() {} var result = {} instanceof P;"],
    &["function P() {} var result = 1 instanceof P;"],
    &["function P() {} var result = P instanceof P;"],
    &["function R() { return { z: 9 }; } var result = new R().z;"],
    &["function R() { this.a = 1; return { z: 9 }; } var result = new R().a;"],
    &["function N() { return 5; } var result = typeof new N();"],
    &["function N() { this.k = 2; return null; } var result = new N().k;"],
    &["function F() { return function () {}; } var result = typeof new F();"],
    &["function T() { return new.target; } var result = new T() === T;"],
    &["function T() { return new.target; } var result = T();"],
    &["function S() { return this; } var g = S(); var result = g === S();"],
    &["var x = 4; function S() { return this.x; } var result = S();"],
    &["function S() { return this; } var o = { s: S }; var result = o.s() === o;"],
    &["var a = () => 1; var result = 0; try { new a(); } catch (e) { result = 1; }"],
    &["var o = { m() {} }; var result = 0; try { new o.m(); } catch (e) { result = 1; }"],
    &["var result = 0; try { new 3(); } catch (e) { result = 1; }"],
    &["var result = 0; try { ({}) instanceof 3; } catch (e) { result = 1; }"],
    &["var a = () => 1; var result = 0; try { ({}) instanceof a; } catch (e) { result = 1; }"],
    &["function Q() {} Q.prototype = 3; var result = 0; try { ({}) instanceof Q; } catch (e) { result = 1; }"],
    &["function Q() {} Q.prototype = 3; var result = typeof new Q();"],
    &["function Base() {} function Mid() {} Mid.prototype = new Base(); var m = new Mid(); var result = '' + (m instanceof Mid) + (m instanceof Base);"],
    &["function Thrower() { this.a = 1; throw 7; } var keep = 1; try { keep = new Thrower(); } catch (e) {} var result = keep;"],
    &["function Th() { throw 7; } function t() { var k = 1; try { k = new Th(); } catch (e) {} return k; } var result = t();"],
    &["function F(v) { this.v = v; } function t() { var x = 5; x = new F(x); return x.v; } var result = t();"],
    &["function F(v) { this.v = v; } function t() { var a = 1, b; a = new F(b = new F(a)); return a.v.v; } var result = t();"],
    &["function S() { return this; } var result = typeof S();"],
    &["function TC() { 'use strict'; return helper(); } function helper() { return 3; } var result = typeof new TC();"],
    &["function TC() { 'use strict'; return helper(); } function helper() { return { h: 1 }; } var result = new TC().h;"],
    &["var cnt = 0; function C() { cnt++; this.n = cnt; } var c1 = new C, c2 = new C; var result = '' + c1.n + c2.n;"],
    &["function C(a, b) { this.s = a + b; } var result = new C('x', 'y').s;"],
    &["function C() { this.n = new.target === C; } var result = new C().n;"],
    &["function Outer() { function Inner() { this.v = 1; } return new Inner(); } var result = new Outer().v;"],
    &["function L() { this.next = null; } var head = new L(), cur = head; for (var i = 0; i < 50; i++) { cur.next = new L(); cur = cur.next; } var n = 0; for (cur = head; cur; cur = cur.next) n++; var result = n;"],
    &["function R(n) { if (n > 0) { this.c = new R(n - 1); } } var r = new R(20), d = 0; while (r.c) { r = r.c; d++; } var result = d;"],
    &["function P() {} P.prototype.greet = function () { return 'hi ' + this.who; }; var p = new P(); p.who = 'x'; var result = p.greet();"],
];

#[test]
fn construct_matches_node() {
    match_node(CONSTRUCT_CASES);
}

/// An error the engine threw: a real error object of the type that goes
/// with `kind` (task 1.10c).
#[track_caller]
fn assert_threw(vm: &Vm, out: Outcome, kind: ErrorKind) {
    let Outcome::Threw(v, Some(k)) = out else {
        panic!("{out:?}")
    };
    assert_eq!(k, kind);
    let (name, message) = ferrojs_vm::error_kind_info(kind);
    assert_eq!(
        vm.error_summary(v),
        Some((name.to_owned(), message.to_owned()))
    );
}
