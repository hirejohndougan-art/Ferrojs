//! The `test262` binary as the gate runs it: the same file passed to
//! `--baseline` and `--write-baseline`. These tests pin down the rules that
//! make the baseline a regression gate (side task, D-133):
//!
//! - a run that loses a baseline test exits with failure and leaves the
//!   baseline file exactly as it was;
//! - a clean run adds the new passes and keeps every entry it didn't run
//!   (a `--filter`ed run never shrinks the baseline);
//! - a baseline file that can't be read is a usage error, not a pass.
//!
//! The suite is a handful of tiny tests run on FerroJS itself, with stub
//! harness files, so the binary's whole path is exercised.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferrojs-test262-gate-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("has a parent")).expect("dirs");
    fs::write(path, text).expect("writes");
}

fn test_file(flags: &str, body: &str) -> String {
    format!("/*---\ndescription: d\nflags: [{flags}]\n---*/\n{body}\n")
}

/// A suite whose tests pass or fail on FerroJS as their names say.
fn suite(name: &str) -> PathBuf {
    let root = scratch(name);
    write(&root, "harness/assert.js", "// stub\n");
    write(&root, "harness/sta.js", "// stub\n");
    write(&root, "test/a/pass.js", &test_file("", "var x = 1 + 1;"));
    write(
        &root,
        "test/a/strict-pass.js",
        &test_file("onlyStrict", "var y = 2;"),
    );
    write(
        &root,
        "test/b/pass.js",
        &test_file("noStrict", "var z = 3;"),
    );
    write(&root, "test/b/fail.js", &test_file("noStrict", "throw 1;"));
    root
}

/// Makes `test/a/pass.js` fail in both modes.
fn break_a_pass(root: &Path) {
    write(root, "test/a/pass.js", &test_file("", "throw 2;"));
}

fn run(root: &Path, baseline: &Path, extra: &[&str]) -> Output {
    let b = baseline.to_str().expect("utf-8 path");
    Command::new(env!("CARGO_BIN_EXE_test262"))
        .args(["--suite", root.to_str().expect("utf-8 path")])
        .args(["--baseline", b, "--write-baseline", b, "--threads", "2"])
        .args(extra)
        .output()
        .expect("runs the binary")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

const HEADER: &str = "# FerroJS Test262 baseline: every test run that passes. One id per line.\n";

#[test]
fn clean_run_adds_new_passes_and_keeps_the_rest() {
    let root = suite("clean");
    let baseline = root.join("baseline.txt");
    fs::write(
        &baseline,
        "# old header\na/pass.js:default\nelsewhere/x.js:strict\n",
    )
    .expect("w");

    let o = run(&root, &baseline, &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    assert!(
        stdout(&o).contains("baseline: 2 passing before, 3 newly passing, 0 regressions"),
        "{}",
        stdout(&o)
    );
    assert_eq!(
        fs::read_to_string(&baseline).expect("r"),
        format!(
            "{HEADER}a/pass.js:default\na/pass.js:strict\na/strict-pass.js:strict\n\
             b/pass.js:default\nelsewhere/x.js:strict\n"
        ),
        "sorted, with the header rewritten and the unrun entry kept"
    );

    // Running again changes nothing.
    let before = fs::read_to_string(&baseline).expect("r");
    let o = run(&root, &baseline, &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    assert!(stdout(&o).contains("0 newly passing, 0 regressions"));
    assert_eq!(fs::read_to_string(&baseline).expect("r"), before);
}

#[test]
fn a_regression_fails_and_leaves_the_baseline_untouched() {
    let root = suite("regression");
    let baseline = root.join("baseline.txt");
    let o = run(&root, &baseline, &[]);
    // No baseline file yet is an error: the gate always passes one.
    assert_eq!(o.status.code(), Some(2));
    assert!(!baseline.exists());

    fs::write(&baseline, "").expect("w");
    let o = run(&root, &baseline, &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    let saved = fs::read_to_string(&baseline).expect("r");
    assert!(saved.contains("a/pass.js:strict\n"));

    break_a_pass(&root);
    // A new test passing in the same run must not sneak into the file.
    write(&root, "test/c/new.js", &test_file("", "var w = 4;"));
    let o = run(&root, &baseline, &[]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    let out = stdout(&o);
    assert!(out.contains("REGRESSION a/pass.js:default"), "{out}");
    assert!(out.contains("REGRESSION a/pass.js:strict"), "{out}");
    assert!(out.contains("2 newly passing, 2 regressions"), "{out}");
    assert_eq!(
        fs::read_to_string(&baseline).expect("r"),
        saved,
        "a failing run never rewrites the baseline"
    );
}

#[test]
fn filtered_runs_only_judge_what_they_ran() {
    let root = suite("filtered");
    let baseline = root.join("baseline.txt");
    fs::write(&baseline, "").expect("w");
    assert!(run(&root, &baseline, &[]).status.success());
    let full = fs::read_to_string(&baseline).expect("r");

    // Break a test outside the filter: the filtered run doesn't see it,
    // passes, and keeps its entries.
    break_a_pass(&root);
    let o = run(&root, &baseline, &["--filter", "b/"]);
    assert!(o.status.success(), "{}", stdout(&o));
    assert_eq!(fs::read_to_string(&baseline).expect("r"), full);

    // The unfiltered run catches it.
    let o = run(&root, &baseline, &[]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    assert_eq!(fs::read_to_string(&baseline).expect("r"), full);
}

#[test]
fn a_test_that_is_no_longer_run_is_not_a_regression() {
    // Deleting a test (or the suite dropping it) isn't a failure, and the
    // entry stays in the baseline until a monthly review removes it.
    let root = suite("removed");
    let baseline = root.join("baseline.txt");
    fs::write(&baseline, "").expect("w");
    assert!(run(&root, &baseline, &[]).status.success());
    let full = fs::read_to_string(&baseline).expect("r");

    fs::remove_file(root.join("test/b/pass.js")).expect("rm");
    let o = run(&root, &baseline, &[]);
    assert!(o.status.success(), "{}", stdout(&o));
    assert_eq!(fs::read_to_string(&baseline).expect("r"), full);
}

#[test]
fn json_report_lists_failures() {
    let root = suite("json");
    let baseline = root.join("baseline.txt");
    fs::write(&baseline, "").expect("w");
    let out = root.join("report.json");
    let o = run(
        &root,
        &baseline,
        &[
            "--out",
            out.to_str().expect("utf-8"),
            "--show-failures",
            "5",
        ],
    );
    assert!(o.status.success(), "{}", stdout(&o));
    assert!(
        stdout(&o).contains("FAIL b/fail.js:default"),
        "{}",
        stdout(&o)
    );
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&out).expect("r")).expect("json");
    assert_eq!(json["engine"], "ferrojs");
    assert_eq!(json["total"]["passed"], 4);
    assert_eq!(json["total"]["failed"], 1);
    assert_eq!(json["failures"][0]["id"], "b/fail.js:default");
    assert_eq!(json["by_area"]["a/pass.js"]["passed"], 2);
    // The passing and ran sets are not part of the JSON report.
    assert!(json.get("passing").is_none());
    assert!(json.get("ran").is_none());
}

#[test]
fn usage_errors_exit_with_2() {
    let bin = env!("CARGO_BIN_EXE_test262");
    for args in [
        &[][..],
        &["--suite"][..],
        &["--suite", "x", "--bogus"][..],
        &["--suite", "x", "--threads", "many"][..],
        &["--suite", "x", "--engine", "spidermonkey"][..],
    ] {
        let o = Command::new(bin).args(args).output().expect("runs");
        assert_eq!(o.status.code(), Some(2), "{args:?}");
    }
    // A missing suite is reported, not counted as zero tests passing.
    let missing = scratch("missing").join("nothing-here");
    let o = Command::new(bin)
        .args(["--suite", missing.to_str().expect("utf-8")])
        .output()
        .expect("runs");
    assert_eq!(o.status.code(), Some(2));
}
