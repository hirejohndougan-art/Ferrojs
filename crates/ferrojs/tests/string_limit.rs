//! A concatenation longer than the longest string (`MAX_STRING_UNITS`)
//! throws a catchable `RangeError`, as in other engines, instead of the
//! engine's "can't do this yet" signal (an uncatchable-looking `undefined`
//! throw). Found by the `engine_api` fuzz target (side task, D-134).

use std::cell::RefCell;
use std::rc::Rc;

use ferrojs::{Engine, Error, JsValue, Options};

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

/// Doubles a string until it would pass 2^28 units: 2^25 doublings of
/// "abcdefgh" reach 2^28 exactly (ropes, so nothing long is copied); the
/// next one is too long.
const DOUBLE: &str = "var s = 'abcdefgh'; for (;;) s = s + s;";

#[test]
fn a_too_long_concatenation_is_a_catchable_range_error() {
    for stress in [false, true] {
        let (mut engine, out) = engine(stress);
        engine
            .run(&format!(
                "try {{ {DOUBLE} }} catch (e) {{ \
                 print(e instanceof RangeError); print(e.name); print(s.length); }}"
            ))
            .unwrap();
        assert_eq!(*out.borrow(), ["true", "RangeError", "268435456"]);
    }
}

#[test]
fn an_uncaught_one_reports_its_name_and_the_engine_carries_on() {
    let (mut engine, out) = engine(false);
    let err = engine.run(DOUBLE).unwrap_err();
    assert_eq!(err.name(), Some("RangeError"), "{err}");
    assert!(matches!(
        err,
        Error::Uncaught {
            value: JsValue::Object,
            ..
        }
    ));
    // The string that was built is still a global and still reads back
    // (without copying its 2^28 units out through `Engine::global`).
    engine.run("print(typeof s); print(s.length);").unwrap();
    assert_eq!(*out.borrow(), ["string", "268435456"]);
}
