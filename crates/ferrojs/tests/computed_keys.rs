//! Computed keys in object literals are converted with ToPropertyKey when
//! the key is evaluated, before the value (ECMA-262 §13.2.5.4,
//! ComputedPropertyName), found by the `tests/diff/conversions` corpus.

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

fn string_of(e: &mut Engine, script: &str) -> String {
    e.run(script).unwrap();
    match e.global("out") {
        Some(JsValue::String(s)) => s.to_string(),
        other => panic!("unexpected result {other:?}"),
    }
}

#[test]
fn key_is_converted_before_the_value_is_evaluated() {
    for mut e in engines() {
        let out = string_of(
            &mut e,
            "var log = [];
             function key(n) { return { toString() { log.push('key ' + n); return n; } }; }
             var o = { [key('a')]: (log.push('va'), 1), [key('b')]: (log.push('vb'), 2) };
             var out = log.join(',') + '|' + Object.keys(o).join('') + o.a + o.b;",
        );
        assert_eq!(out, "key a,va,key b,vb|ab12");
    }
}

#[test]
fn key_conversion_runs_once_and_its_throw_skips_the_value() {
    for mut e in engines() {
        let out = string_of(
            &mut e,
            "var calls = 0, ran = false;
             var k = { toString() { calls++; return 'p'; } };
             var o = { [k]: 1, get [k]() { return 2; } };
             var boom = { toString() { throw new RangeError('k'); } };
             var name = '';
             try { ({ [boom]: (ran = true) }); } catch (err) { name = err.name; }
             var out = calls + ' ' + o.p + ' ' + name + ' ' + ran;",
        );
        assert_eq!(out, "2 2 RangeError false");
    }
}
