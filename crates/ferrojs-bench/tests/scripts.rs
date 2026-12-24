//! Every QuickJS-comparison script (task 1.15) runs on FerroJS at its
//! `small` size and prints the value its header expects (computed with
//! Node.js), so a script can't silently stop working on FerroJS.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use ferrojs::{Engine, JsValue};
use ferrojs_bench::versus::parse_header;

fn scripts() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scripts");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("scripts directory")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "js"))
        .collect();
    v.sort();
    v
}

/// Runs `source` with `BENCH_SIZE` set; returns the printed lines.
fn run(source: &str, size: u64) -> Result<String, String> {
    let mut engine = Engine::new().map_err(|e| format!("{e:?}"))?;
    let lines = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = lines.clone();
    engine
        .register("print", move |args| {
            // The same conversion the `ferrojs` command's `print` uses.
            let text = args.first().map_or_else(String::new, JsValue::to_string);
            sink.borrow_mut().push(text);
            Ok(JsValue::Undefined)
        })
        .map_err(|e| format!("{e:?}"))?;
    engine
        .run(&format!("var BENCH_SIZE = {size};"))
        .map_err(|e| format!("{e:?}"))?;
    engine.run(source).map_err(|e| format!("{e:?}"))?;
    let out = lines.borrow().join("\n");
    Ok(out)
}

#[test]
fn there_are_scripts() {
    let names: Vec<String> = scripts()
        .iter()
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(names.len() >= 10, "{names:?}");
    assert!(names.iter().any(|n| n == "startup"), "{names:?}");
}

#[test]
fn every_script_runs_at_small_size() {
    let mut failures = Vec::new();
    for path in scripts() {
        let source = std::fs::read_to_string(&path).expect("readable");
        let header = parse_header(&source).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        match run(&source, header.small_size) {
            Ok(out) if out == header.small_expect => {}
            Ok(out) => failures.push(format!(
                "{}: printed {out:?}, expected {:?}",
                path.display(),
                header.small_expect
            )),
            Err(e) => failures.push(format!("{}: {e}", path.display())),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
