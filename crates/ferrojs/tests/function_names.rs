//! NamedEvaluation for identifier assignments and parameter defaults
//! (side task, D-128): `x = function () {}`, `x ||= () => {}` and
//! `function f(g = function () {})` name the function after the binding,
//! except when the target is parenthesized (IsIdentifierRef is false).
//! Checked with and without GC stress.

use ferrojs::{Engine, JsValue, Options};

fn engines() -> [Engine; 2] {
    [
        Engine::new().unwrap(),
        Engine::with_options(Options {
            gc_stress: true,
            ..Options::default()
        })
        .unwrap(),
    ]
}

/// Runs `src` then reads the global `out`, which must be a string.
fn out(src: &str) -> Vec<String> {
    engines()
        .into_iter()
        .map(|mut e| {
            e.run(src).unwrap_or_else(|err| panic!("{src}: {err}"));
            match e.global("out") {
                Some(JsValue::String(s)) => s,
                other => panic!("{src}: out is {other:?}"),
            }
        })
        .collect()
}

fn check(src: &str, want: &str) {
    for got in out(src) {
        assert_eq!(got, want, "{src}");
    }
}

#[test]
fn plain_assignment_names_anonymous_functions() {
    check("var a; a = function () {}; var out = a.name;", "a");
    check("var a; a = () => {}; var out = a.name;", "a");
    check("var a; a = (function () {}); var out = a.name;", "a");
    check("var a; a = function own() {}; var out = a.name;", "own");
    // A register local, a captured local and a global.
    check(
        "function f() { let r; r = () => {}; return r.name; } var out = f();",
        "r",
    );
    check(
        "function f() { let c; const g = () => c; c = function () {}; return g().name; } var out = f();",
        "c",
    );
    check("g = function () {}; var out = g.name;", "g");
    // The right side may read the target.
    check(
        "function f() { let s = 1; s = function () { return s; }; return s().name; } var out = f();",
        "s",
    );
}

#[test]
fn logical_assignment_names_only_when_it_assigns() {
    check("var a = 0; a ||= function () {}; var out = a.name;", "a");
    check("var a = 1; a &&= () => {}; var out = a.name;", "a");
    check("var a = null; a ??= () => {}; var out = a.name;", "a");
    check(
        "function f() { let k = function kk() {}; let j = k; j ||= () => {}; return j.name; } var out = f();",
        "kk",
    );
}

#[test]
fn non_identifier_or_non_anonymous_sources_stay_unnamed() {
    check(
        "var p; (p) = function () {}; var out = '[' + p.name + ']';",
        "[]",
    );
    check(
        "var p; ((p)) ??= () => {}; var out = '[' + p.name + ']';",
        "[]",
    );
    check(
        "var q; q = (0, function () {}); var out = '[' + q.name + ']';",
        "[]",
    );
    check(
        "var a, b; a = b = function () {}; var out = a.name + b.name;",
        "bb",
    );
    check(
        "var o = {}; o.m = function () {}; var out = '[' + o.m.name + ']';",
        "[]",
    );
}

#[test]
fn parameter_defaults_name_anonymous_functions() {
    check(
        "function f(a = function () {}, b = () => {}, c = function cc() {}) { return a.name + b.name + c.name; } var out = f();",
        "abcc",
    );
    check(
        "function f(a = () => {}) { return a.name; } var out = f(function given() {});",
        "given",
    );
    // A captured parameter with a default.
    check(
        "function f(q = () => {}) { return () => q.name; } var out = f()();",
        "q",
    );
}

/// Object literal members under a computed key are named after the key at
/// run time (SetFunctionName, ECMA-262 §10.2.9): methods, generator
/// methods, getters and setters (with "get "/"set "), and anonymous
/// functions, arrows and classes. Named functions keep their own name.
#[test]
fn computed_object_literal_keys_name_functions() {
    check("var out = ({ ['a' + 'b']() {} }).ab.name;", "ab");
    check("var out = ({ *['g' + 1]() {} }).g1.name;", "g1");
    check("var out = ({ async ['x']() {} }).x.name;", "x");
    check("var out = ({ [2]: function () {} })[2].name;", "2");
    check("var out = ({ ['k']: () => 0 }).k.name;", "k");
    check("var out = ({ ['k']: (function () {}) }).k.name;", "k");
    check("var out = ({ ['c']: class {} }).c.name;", "c");
    check("var out = ({ ['f']: function own() {} }).f.name;", "own");
    check("var out = ({ ['f']: class Own {} }).f.name;", "Own");
    // Symbols: "[description]", or "" without one.
    check(
        "var s = Symbol('d'); var out = ({ [s]() {} })[s].name;",
        "[d]",
    );
    check(
        "var s = Symbol(); var out = JSON.stringify(({ [s]: () => 0 })[s].name);",
        "\"\"",
    );
    // Accessors: prefixed, and enumerable like any object literal member.
    check(
        "var d = Object.getOwnPropertyDescriptor({ get ['p']() { return 1; }, set ['p'](v) {} }, 'p');
         var out = [d.get.name, d.set.name, d.enumerable, d.configurable].join();",
        "get p,set p,true,true",
    );
    check(
        "var s = Symbol('t'); var d = Object.getOwnPropertyDescriptor({ get [s]() {} }, s);
         var out = d.get.name;",
        "get [t]",
    );
    // The key is converted once; non-function values are left alone.
    check(
        "var n = 0; var k = { toString() { n++; return 'm'; } };
         var o = { [k]() {} }; var out = o.m.name + n;",
        "m1",
    );
    check(
        "var f = function () {}; var o = { ['z']: f }; var out = JSON.stringify(o.z.name);",
        "\"f\"",
    );
    // Order and attributes of the data properties are unchanged.
    check(
        "var o = { a: 1, ['b']() {}, ['c']: () => 0, d: 2 };
         var dc = Object.getOwnPropertyDescriptor(o, 'c');
         var out = Object.keys(o).join('') + [dc.writable, dc.enumerable, dc.configurable].join();",
        "abcdtrue,true,true",
    );
    // A class with a static `name` member keeps it (the member replaces
    // the name the class gets, ClassDefinitionEvaluation).
    check(
        "var out = typeof ({ ['k']: class { static name() {} } }).k.name;",
        "function",
    );
    // Static fields and blocks run before the spec names the class, so
    // a class with them is not renamed afterwards (it stays unnamed).
    check(
        "var o = { ['k']: class { static { Object.defineProperty(this, 'name', { value: 'own' }); } } };
         var out = o.k.name;",
        "own",
    );
    check(
        "var o = { ['k']: class { static { delete this.name; } } };
         var out = Object.getOwnPropertyNames(o.k).join();",
        "length,prototype",
    );
    check(
        "var out = ({ ['k']: class { static m() {} static get g() { return 1; } } }).k.name;",
        "k",
    );
}
