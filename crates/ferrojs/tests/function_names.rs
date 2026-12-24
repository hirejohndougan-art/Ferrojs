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
