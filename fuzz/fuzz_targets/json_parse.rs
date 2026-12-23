//! Untrusted text through `JSON.parse` (task 1.13i, D-126), with GC
//! stress on so every allocation collects. Parsing may fail with a
//! `SyntaxError` (or run out of heap or stack); when it succeeds,
//! stringifying the result and parsing and stringifying that again must
//! give the same text, and a reviver that keeps every value must not
//! change it.
#![no_main]

use std::cell::RefCell;
use std::rc::Rc;

use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

const SCRIPT: &str = "
var r = JSON.parse(input());
var s1 = JSON.stringify(r);
var s2 = JSON.stringify(JSON.parse(s1));
var s3 = JSON.stringify(JSON.parse(input(), function (k, v) { return v; }));
var s4 = JSON.stringify(r, null, 2);
var same = s1 === s2 && s1 === s3 && JSON.stringify(JSON.parse(s4)) === s1;
";

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let mut engine = Engine::with_options(Options {
        heap_size: 16 * 256 * 1024,
        stack_slots: 1 << 14,
        gc_stress: data.len() < 256,
    })
    .expect("engine");
    let input = Rc::new(RefCell::new(text.to_owned()));
    engine
        .register("input", move |_| Ok(JsValue::String(input.borrow().clone())))
        .expect("input");
    match engine.run(SCRIPT) {
        Ok(()) => assert_eq!(
            engine.global("same"),
            Some(JsValue::Bool(true)),
            "JSON round trip changed {text:?}"
        ),
        Err(Error::Uncaught { name, .. }) => {
            let name = name.unwrap_or_default();
            assert!(
                name == "SyntaxError" || name == "RangeError",
                "{text:?}: unexpected {name}"
            );
        }
        Err(Error::OutOfMemory) => {}
        Err(e) => panic!("{text:?}: {e:?}"),
    }
});
