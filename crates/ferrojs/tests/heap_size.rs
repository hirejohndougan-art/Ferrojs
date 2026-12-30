//! The embedding API's heap size: a 256 MiB default (the old 16 MiB ran
//! out at about half a million array elements), sizes rounded up to whole
//! 256 KiB chunks, and `OutOfMemory` when a script outgrows the heap.

use ferrojs::{Engine, Error, Options, DEFAULT_HEAP_SIZE, MAX_HEAP_SIZE};

const GROW: &str = "var a = []; for (var i = 0; i < 1000000; i++) a.push(i); \
                    var o = {}; for (var i = 0; i < 200000; i++) o['k' + i] = i;";

#[test]
fn the_default_heap_holds_a_million_elements() {
    assert_eq!(Options::default().heap_size, DEFAULT_HEAP_SIZE);
    let mut engine = Engine::new().unwrap();
    engine.run(GROW).unwrap();
    assert_eq!(engine.global("i"), Some(ferrojs::JsValue::Number(200000.0)));
}

#[test]
fn a_small_heap_runs_out_cleanly() {
    let mut engine = Engine::with_options(Options {
        heap_size: 16 * 1024 * 1024,
        ..Options::default()
    })
    .unwrap();
    assert_eq!(engine.run(GROW), Err(Error::OutOfMemory));
}

#[test]
fn sizes_round_up_to_whole_chunks() {
    // 4 MiB and one byte: not a multiple of the 256 KiB chunk.
    let mut engine = Engine::with_options(Options {
        heap_size: 4 * 1024 * 1024 + 1,
        ..Options::default()
    })
    .unwrap();
    engine.run("var x = [1, 2, 3].length;").unwrap();
    assert_eq!(engine.global("x"), Some(ferrojs::JsValue::Number(3.0)));
}

#[test]
fn heaps_past_the_cage_are_refused() {
    let too_big = Options {
        heap_size: MAX_HEAP_SIZE + 1,
        ..Options::default()
    };
    assert!(Engine::with_options(too_big).is_err());
    let largest = Options {
        heap_size: MAX_HEAP_SIZE,
        ..Options::default()
    };
    assert!(Engine::with_options(largest).is_ok());
}
