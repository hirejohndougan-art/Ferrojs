//! `Object.keys`, `values`, `entries`, `assign` and
//! `getOwnPropertyNames` (side task `side-reflect-speed`): the results
//! built in place in a presized array, the value of an own data property
//! taken from its descriptor, and everything else as before. Each case
//! runs with and without GC stress, so a value the new paths forget to
//! keep reachable is collected and the check fails.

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

/// Runs `src` then reads the global `out`, which must be a string, on
/// both engines.
fn check(src: &str, want: &str) {
    for mut e in engines() {
        e.run(src).unwrap_or_else(|err| panic!("{src}: {err}"));
        match e.global("out") {
            Some(JsValue::String(s)) => assert_eq!(s, want, "{src}"),
            other => panic!("{src}: out is {other:?}"),
        }
    }
}

#[test]
fn keys_values_entries_of_plain_objects() {
    check(
        "var o = { b: 1, a: 'x', 2: true, 0: null }; \
         var out = JSON.stringify([Object.keys(o), Object.values(o), Object.entries(o)]);",
        r#"[["0","2","b","a"],[null,true,1,"x"],[["0",null],["2",true],["b",1],["a","x"]]]"#,
    );
    check(
        "var out = JSON.stringify([Object.keys({}), Object.values({}), Object.entries({})]);",
        "[[],[],[]]",
    );
    // Many properties, past any small initial capacity, with fresh
    // strings as values (each one only reachable through the result).
    check(
        "var o = {}; for (var i = 0; i < 40; i++) o['k' + i] = 'v' + i; \
         var e = Object.entries(o), v = Object.values(o), k = Object.keys(o); \
         var out = e.length + ':' + v.length + ':' + k.length + ':' + e[39][0] + e[39][1] \
           + ':' + v[17] + ':' + k[0] + ':' + Array.isArray(e[5]);",
        "40:40:40:k39v39:v17:k0:true",
    );
}

#[test]
fn results_are_ordinary_extensible_arrays() {
    check(
        "var k = Object.keys({ a: 1, b: 2 }); k.push('c'); k[5] = 'f'; \
         var out = k.length + ':' + k.join() + ':' + Object.isExtensible(k) \
           + ':' + (Object.getPrototypeOf(k) === Array.prototype);",
        "6:a,b,c,,,f:true:true",
    );
    // An inherited read-only element on Array.prototype doesn't stop
    // the results' elements: they are defined, not set.
    check(
        "Object.defineProperty(Array.prototype, '0', { value: 'P', writable: false, configurable: true }); \
         var k = Object.keys({ a: 1 }), v = Object.values({ a: 1 }), e = Object.entries({ a: 1 }); \
         var n = Object.getOwnPropertyNames({ z: 1 }); \
         delete Array.prototype[0]; \
         var out = k[0] + ':' + v[0] + ':' + e[0][0] + e[0][1] + ':' + n[0] + ':' + k.hasOwnProperty(0);",
        "a:1:a1:z:true",
    );
}

#[test]
fn skips_non_enumerable_and_symbols() {
    check(
        "var o = { a: 1 }; Object.defineProperty(o, 'h', { value: 2, enumerable: false }); \
         o[Symbol('s')] = 3; o.b = 4; Object.defineProperty(o, 1, { value: 5, enumerable: false }); o[0] = 6; \
         var out = JSON.stringify([Object.keys(o), Object.values(o), Object.entries(o), Object.getOwnPropertyNames(o)]);",
        r#"[["0","a","b"],[6,1,4],[["0",6],["a",1],["b",4]],["0","1","a","h","b"]]"#,
    );
}

#[test]
fn getters_run_in_order_and_can_change_the_object() {
    // A getter that deletes a later key: that key is skipped (its
    // [[GetOwnProperty]] is undefined by then). A getter that adds a key:
    // the new key isn't visited (the key list was taken first).
    check(
        "var log = []; var o = { get a() { log.push('a'); delete this.b; this.z = 9; return 1; }, b: 2, c: 3 }; \
         var v = Object.values(o); \
         var out = JSON.stringify([v, log, Object.keys(o)]);",
        r#"[[1,3],["a"],["a","c","z"]]"#,
    );
    // A getter that makes a later property non-enumerable.
    check(
        "var o = { get a() { Object.defineProperty(this, 'b', { enumerable: false }); return 'A'; }, b: 'B', c: 'C' }; \
         var out = JSON.stringify(Object.entries(o));",
        r#"[["a","A"],["c","C"]]"#,
    );
    // A getter that redefines a later data property as an accessor: the
    // accessor runs (Get after the re-check).
    check(
        "var o = { get a() { Object.defineProperty(this, 'b', { get: function () { return 'G'; } }); return 1; }, b: 2 }; \
         var out = JSON.stringify(Object.values(o));",
        "[1,\"G\"]",
    );
    // A getter's receiver is the object; a throwing getter stops the call.
    check(
        "var o = { x: 5, get y() { return this.x * 2; } }; \
         var t = { get bad() { throw new Error('boom'); } }; var msg; \
         try { Object.values(t); } catch (e) { msg = e.message; } \
         var out = JSON.stringify(Object.values(o)) + ':' + msg;",
        "[5,10]:boom",
    );
}

#[test]
fn primitives_and_wrappers() {
    check(
        "var out = JSON.stringify([Object.keys('ab'), Object.values('ab'), Object.entries('ab'), \
           Object.keys(5), Object.values(true), Object.getOwnPropertyNames('ab')]);",
        r#"[["0","1"],["a","b"],[["0","a"],["1","b"]],[],[],["0","1","length"]]"#,
    );
    check(
        "var msg; try { Object.keys(null); } catch (e) { msg = e.constructor.name; } \
         var msg2; try { Object.entries(undefined); } catch (e) { msg2 = e.constructor.name; } \
         var out = msg + ':' + msg2;",
        "TypeError:TypeError",
    );
}

#[test]
fn arrays_and_arguments() {
    check(
        "var a = [1, , 3]; a.x = 'y'; \
         var out = JSON.stringify([Object.keys(a), Object.values(a), Object.entries(a), Object.getOwnPropertyNames(a)]);",
        r#"[["0","2","x"],[1,3,"y"],[["0",1],["2",3],["x","y"]],["0","2","length","x"]]"#,
    );
    check(
        "function f(a, b) { b = 'B'; return JSON.stringify([Object.keys(arguments), Object.values(arguments)]); } \
         var out = f(1, 2, 3);",
        r#"[["0","1","2"],[1,"B",3]]"#,
    );
}

#[test]
fn assign_copies_in_key_order_and_calls_getters_and_setters() {
    check(
        "var src = { b: 1, a: 2, 1: 'one' }; var t = Object.assign({}, src, null, undefined, { c: 3 }); \
         var out = JSON.stringify(t) + ':' + Object.keys(t).join();",
        r#"{"1":"one","b":1,"a":2,"c":3}:1,b,a,c"#,
    );
    check(
        "var log = []; var t = { set a(v) { log.push('set a ' + v); } }; \
         var s = { get a() { log.push('get a'); return 1; }, b: 2 }; \
         Object.assign(t, s); var out = log.join() + ':' + t.b;",
        "get a,set a 1:2",
    );
    // A getter that deletes a later key of the source: skipped.
    check(
        "var s = { get a() { delete this.b; return 1; }, b: 2, c: 3 }; \
         var out = JSON.stringify(Object.assign({}, s));",
        r#"{"a":1,"c":3}"#,
    );
    // Fresh string values, and a string source.
    check(
        "var s = {}; for (var i = 0; i < 30; i++) s['p' + i] = 'v' + i; \
         var t = Object.assign({}, s, 'xy'); \
         var out = Object.keys(t).length + ':' + t.p29 + ':' + t[0] + t[1];",
        "32:v29:xy",
    );
    // A non-writable target property throws a TypeError.
    check(
        "var t = Object.freeze({ a: 1 }); var msg; \
         try { Object.assign(t, { a: 2 }); } catch (e) { msg = e.constructor.name; } \
         var out = msg + ':' + t.a;",
        "TypeError:1",
    );
}

#[test]
fn object_prototype_itself() {
    // Object.prototype's own enumerable properties (none by default, one
    // added here) go through the same paths.
    check(
        "Object.prototype.extra = 'e'; var out = JSON.stringify([Object.keys(Object.prototype), \
           Object.values(Object.prototype), Object.entries(Object.prototype)]); delete Object.prototype.extra;",
        r#"[["extra"],["e"],[["extra","e"]]]"#,
    );
}
