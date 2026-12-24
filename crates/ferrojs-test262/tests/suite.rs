//! End-to-end tests of the runner on a small fake Test262 checkout: file
//! discovery, the runs each test expands into, the harness prelude, files
//! that are skipped, and the report built from the verdicts. The engine is
//! a stand-in that records every job and answers from the test body, so
//! these tests check the runner alone (side task, D-133).

use ferrojs_test262::engine::{Engine, Execution, Thrown};
use ferrojs_test262::job::{Job, Mode, Selection};
use ferrojs_test262::metadata::Phase;
use ferrojs_test262::run_suite;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// A fresh, empty directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferrojs-test262-suite-{name}-{}",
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

/// A test file: metadata block from `yaml`, then `body`.
fn test_file(yaml: &str, body: &str) -> String {
    format!("// Copyright header\n/*---\ndescription: d\n{yaml}---*/\n{body}\n")
}

/// The harness every checkout gets; each file is one recognisable line.
fn harness(root: &Path) {
    write(root, "harness/assert.js", "/*assert*/");
    write(root, "harness/sta.js", "/*sta*/");
    write(root, "harness/doneprintHandle.js", "/*done*/");
    write(root, "harness/compareArray.js", "/*compare*/");
    write(root, "harness/nested/deep.js", "/*deep*/");
}

/// Records every job and decides what happened from markers in the body.
#[derive(Default)]
struct Scripted {
    seen: Mutex<Vec<Job>>,
}

impl Scripted {
    fn jobs(&self) -> BTreeMap<String, Job> {
        self.seen
            .lock()
            .expect("not poisoned")
            .iter()
            .map(|j| (j.id.clone(), j.clone()))
            .collect()
    }
}

impl Engine for Scripted {
    fn name(&self) -> &str {
        "scripted"
    }

    fn run(&self, job: &Job) -> Execution {
        self.seen.lock().expect("not poisoned").push(job.clone());
        let b = &job.body;
        let thrown = |phase, name: &str| Execution::Completed {
            error: Some(Thrown {
                phase: Some(phase),
                name: name.into(),
                message: "m".into(),
            }),
            printed: Vec::new(),
        };
        if b.contains("UNSUPPORTED") {
            Execution::Unsupported("not yet".into())
        } else if b.contains("HANG") {
            Execution::Timeout
        } else if b.contains("CRASH") {
            Execution::Crash("boom".into())
        } else if b.contains("SYNTAX") {
            thrown(Phase::Parse, "SyntaxError")
        } else if b.contains("THROW_IN_STRICT") && job.mode == Mode::Strict {
            thrown(Phase::Runtime, "TypeError")
        } else if b.contains("THROW") && !b.contains("THROW_IN_STRICT") {
            thrown(Phase::Runtime, "Test262Error")
        } else if b.contains("ASYNC_OK") {
            Execution::Completed {
                error: None,
                printed: vec!["Test262:AsyncTestComplete".into()],
            }
        } else {
            Execution::Completed {
                error: None,
                printed: Vec::new(),
            }
        }
    }
}

/// The fake checkout most tests use.
fn checkout(name: &str) -> PathBuf {
    let root = scratch(name);
    harness(&root);
    let t = |rel: &str, yaml: &str, body: &str| {
        write(&root, &format!("test/{rel}"), &test_file(yaml, body));
    };
    t("built-ins/Array/plain.js", "", "ok();");
    t(
        "built-ins/Array/strict-only.js",
        "flags: [onlyStrict]\n",
        "ok();",
    );
    t(
        "built-ins/Array/sloppy-only.js",
        "flags: [noStrict]\n",
        "ok();",
    );
    t("built-ins/Array/fails.js", "features: [Symbol]\n", "THROW");
    t(
        "built-ins/Array/strict-fails.js",
        "features: [Symbol, Proxy]\n",
        "THROW_IN_STRICT",
    );
    t("language/raw.js", "flags: [raw]\n", "ok();");
    t("language/module.js", "flags: [module]\n", "ok();");
    t(
        "language/raw-module.js",
        "flags: [module, raw]\n",
        "UNSUPPORTED",
    );
    t(
        "language/syntax.js",
        "negative:\n  phase: parse\n  type: SyntaxError\n",
        "SYNTAX",
    );
    t(
        "language/wrong-phase.js",
        "negative:\n  phase: runtime\n  type: SyntaxError\n",
        "SYNTAX",
    );
    t(
        "language/async-ok.js",
        "flags: [async]\nincludes: [compareArray.js]\n",
        "ASYNC_OK",
    );
    t("language/async-silent.js", "flags: [async]\n", "ok();");
    t("language/hang.js", "", "HANG");
    t("language/crash.js", "flags: [onlyStrict]\n", "CRASH");
    t(
        "language/nested-include.js",
        "includes: [nested/deep.js]\nflags: [noStrict]\n",
        "ok();",
    );
    t("intl402/Locale/basic.js", "", "ok();");
    t("staging/intl402/new.js", "flags: [noStrict]\n", "ok();");
    t("staging/other.js", "flags: [noStrict]\n", "ok();");
    // Never run on their own, or not tests at all.
    t("language/module_FIXTURE.js", "", "CRASH");
    write(&root, "test/language/notes.md", "CRASH");
    write(&root, "test/language/data.json", "{}");
    // Skipped files: each counts once in `skipped_files`, whatever its modes.
    write(&root, "test/language/no-meta.js", "CRASH\n");
    write(
        &root,
        "test/language/unterminated.js",
        "/*---\ndescription: d\nCRASH\n",
    );
    t(
        "language/missing-include.js",
        "includes: [nope.js]\n",
        "CRASH",
    );
    t(
        "language/bad-phase.js",
        "negative:\n  phase: later\n  type: SyntaxError\n",
        "CRASH",
    );
    t(
        "language/cannot-block.js",
        "flags: [CanBlockIsFalse]\n",
        "CRASH",
    );
    t(
        "language/can-block.js",
        "flags: [CanBlockIsTrue]\n",
        "ok();",
    );
    root
}

#[test]
fn every_test_expands_into_the_runs_its_flags_require() {
    let root = checkout("modes");
    let engine = Scripted::default();
    let report =
        run_suite(&root, &Selection::default(), &engine, Some("abc".into())).expect("runs");
    let jobs = engine.jobs();
    let ids: Vec<&str> = jobs.keys().map(String::as_str).collect();
    assert_eq!(
        ids,
        [
            "built-ins/Array/fails.js:default",
            "built-ins/Array/fails.js:strict",
            "built-ins/Array/plain.js:default",
            "built-ins/Array/plain.js:strict",
            "built-ins/Array/sloppy-only.js:default",
            "built-ins/Array/strict-fails.js:default",
            "built-ins/Array/strict-fails.js:strict",
            "built-ins/Array/strict-only.js:strict",
            "intl402/Locale/basic.js:default",
            "intl402/Locale/basic.js:strict",
            "language/async-ok.js:default",
            "language/async-ok.js:strict",
            "language/async-silent.js:default",
            "language/async-silent.js:strict",
            "language/can-block.js:default",
            "language/can-block.js:strict",
            "language/crash.js:strict",
            "language/hang.js:default",
            "language/hang.js:strict",
            "language/module.js:module",
            "language/nested-include.js:default",
            "language/raw-module.js:module",
            "language/raw.js:raw",
            "language/syntax.js:default",
            "language/syntax.js:strict",
            "language/wrong-phase.js:default",
            "language/wrong-phase.js:strict",
            "staging/intl402/new.js:default",
            "staging/other.js:default",
        ]
    );
    // Each job's mode matches its id, and its paths point at the file.
    for (id, job) in &jobs {
        assert!(id.ends_with(&format!(":{}", job.mode.label())), "{id}");
        assert_eq!(id, &format!("{}:{}", job.rel_path, job.mode.label()));
        assert_eq!(job.path, root.join("test").join(&job.rel_path));
        assert_eq!(
            job.body,
            fs::read_to_string(&job.path).expect("readable"),
            "{id}: the body is the file, unmodified"
        );
    }
    // Five files can't be turned into runs; fixtures and non-.js files are
    // not counted at all.
    assert_eq!(report.skipped_files, 5);
    assert_eq!(report.engine, "scripted");
    assert_eq!(report.test262_commit.as_deref(), Some("abc"));
    assert_eq!(report.ran.len(), jobs.len());
}

#[test]
fn preludes_follow_the_harness_rules() {
    let root = checkout("preludes");
    let engine = Scripted::default();
    run_suite(&root, &Selection::default(), &engine, None).expect("runs");
    let jobs = engine.jobs();
    let prelude = |id: &str| jobs[id].prelude.as_str();

    assert_eq!(
        prelude("built-ins/Array/plain.js:default"),
        "/*assert*/\n/*sta*/\n"
    );
    assert_eq!(
        prelude("built-ins/Array/plain.js:strict"),
        "\"use strict\";\n/*assert*/\n/*sta*/\n"
    );
    // Async tests get doneprintHandle.js before their own includes.
    assert_eq!(
        prelude("language/async-ok.js:strict"),
        "\"use strict\";\n/*assert*/\n/*sta*/\n/*done*/\n/*compare*/\n"
    );
    // Includes may name files in harness subdirectories.
    assert_eq!(
        prelude("language/nested-include.js:default"),
        "/*assert*/\n/*sta*/\n/*deep*/\n"
    );
    // Module code is strict by definition: no directive is added.
    assert_eq!(
        prelude("language/module.js:module"),
        "/*assert*/\n/*sta*/\n"
    );
    // Raw tests, module or not, run with no harness at all.
    assert_eq!(prelude("language/raw.js:raw"), "");
    assert_eq!(prelude("language/raw-module.js:module"), "");

    // The script source is the prelude followed by the unmodified body.
    let j = &jobs["built-ins/Array/plain.js:strict"];
    assert_eq!(j.script_source(), format!("{}{}", j.prelude, j.body));
    assert!(j.script_source().starts_with("\"use strict\";"));

    // Metadata reaches the job.
    assert!(jobs["language/async-ok.js:default"].is_async);
    assert!(!jobs["built-ins/Array/plain.js:default"].is_async);
    assert_eq!(
        jobs["built-ins/Array/strict-fails.js:strict"].features,
        ["Symbol", "Proxy"]
    );
    let neg = jobs["language/syntax.js:default"]
        .negative
        .as_ref()
        .expect("negative");
    assert_eq!(
        (neg.phase, neg.error_type.as_str()),
        (Phase::Parse, "SyntaxError")
    );
}

#[test]
fn verdicts_and_counts() {
    let root = checkout("verdicts");
    let engine = Scripted::default();
    let report = run_suite(&root, &Selection::default(), &engine, None).expect("runs");

    let failed: Vec<&str> = report.failures.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(
        failed,
        [
            "built-ins/Array/fails.js:default",
            "built-ins/Array/fails.js:strict",
            "built-ins/Array/strict-fails.js:strict",
            "language/async-silent.js:default",
            "language/async-silent.js:strict",
            "language/crash.js:strict",
            "language/hang.js:default",
            "language/hang.js:strict",
            "language/wrong-phase.js:default",
            "language/wrong-phase.js:strict",
        ],
        "failures are sorted by id"
    );
    let reason = |id: &str| {
        report
            .failures
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.reason.as_str())
            .expect("listed")
    };
    assert_eq!(reason("language/hang.js:default"), "timed out");
    assert_eq!(reason("language/crash.js:strict"), "engine crashed: boom");
    assert_eq!(
        reason("language/async-silent.js:strict"),
        "async test never reported completion"
    );
    assert_eq!(reason("built-ins/Array/fails.js:strict"), "Test262Error: m");

    // Only the unsupported run is "not run"; everything else passed.
    assert_eq!(report.total.failed, 10);
    assert_eq!(report.total.not_run, 1);
    assert_eq!(report.total.passed, 29 - 10 - 1);
    assert_eq!(report.total.total(), report.ran.len());
    assert_eq!(report.passing.len(), report.total.passed);
    assert!(!report.passing.contains("language/raw-module.js:module"));
    assert!(report.ran.contains("language/raw-module.js:module"));
    assert!(report
        .passing
        .contains("built-ins/Array/strict-fails.js:default"));
    assert!(report.passing.contains("language/syntax.js:strict"));

    // Areas are the first two path components.
    let area = &report.by_area["built-ins/Array"];
    assert_eq!((area.passed, area.failed, area.not_run), (5, 3, 0));
    assert_eq!(report.by_area["staging/other.js"].total(), 1);
    assert_eq!(report.by_area["intl402/Locale"].passed, 2);
    // Features count every run of every test that lists them.
    assert_eq!(report.by_feature["Symbol"].total(), 4);
    assert_eq!(report.by_feature["Symbol"].failed, 3);
    assert_eq!(report.by_feature["Proxy"].total(), 2);
    assert_eq!(report.by_feature["Proxy"].passed, 1);

    // The terminal summary groups by top-level directory.
    let summary = report.summary();
    assert!(summary.contains("suite commit unknown"), "{summary}");
    assert!(summary.contains("5 files skipped"), "{summary}");
    let line = summary
        .lines()
        .find(|l| l.trim_start().starts_with("built-ins"))
        .expect("a built-ins line");
    assert!(line.contains("5 / 8"), "{line}");
    let line = summary
        .lines()
        .find(|l| l.trim_start().starts_with("staging"))
        .expect("a staging line");
    assert!(line.contains("2 / 2"), "{line}");
}

#[test]
fn selection_filters_files() {
    let root = checkout("selection");

    // Prefixes are plain string prefixes of the path under test/.
    let engine = Scripted::default();
    let sel = Selection {
        prefixes: vec!["built-ins/Array/s".into(), "language/raw".into()],
        ..Selection::default()
    };
    let report = run_suite(&root, &sel, &engine, None).expect("runs");
    let ids: Vec<String> = engine.jobs().into_keys().collect();
    assert_eq!(
        ids,
        [
            "built-ins/Array/sloppy-only.js:default",
            "built-ins/Array/strict-fails.js:default",
            "built-ins/Array/strict-fails.js:strict",
            "built-ins/Array/strict-only.js:strict",
            "language/raw-module.js:module",
            "language/raw.js:raw",
        ]
    );
    assert_eq!(report.skipped_files, 0);

    // Without intl, both intl402/ and staging/intl402/ are left out, and
    // nothing else is.
    let engine = Scripted::default();
    let sel = Selection {
        include_intl: false,
        ..Selection::default()
    };
    run_suite(&root, &sel, &engine, None).expect("runs");
    let jobs = engine.jobs();
    assert_eq!(jobs.len(), 29 - 3);
    assert!(jobs.keys().all(|id| !id.contains("intl402/")));
    assert!(jobs.contains_key("staging/other.js:default"));

    // A host whose main agent can't block runs CanBlockIsFalse tests and
    // skips CanBlockIsTrue ones instead.
    let root = scratch("blocking");
    harness(&root);
    write(
        &root,
        "test/a/cannot.js",
        &test_file("flags: [CanBlockIsFalse]\n", "ok();"),
    );
    write(
        &root,
        "test/a/can.js",
        &test_file("flags: [CanBlockIsTrue]\n", "ok();"),
    );
    let engine = Scripted::default();
    let sel = Selection {
        can_block: false,
        ..Selection::default()
    };
    let report = run_suite(&root, &sel, &engine, None).expect("runs");
    let ids: Vec<String> = engine.jobs().into_keys().collect();
    assert_eq!(ids, ["a/cannot.js:default", "a/cannot.js:strict"]);
    assert_eq!(report.skipped_files, 1);
}

#[test]
fn a_checkout_without_test_or_harness_is_an_error() {
    let root = scratch("empty");
    let engine = Scripted::default();
    assert!(run_suite(&root, &Selection::default(), &engine, None).is_err());
    fs::create_dir_all(root.join("harness")).expect("dir");
    assert!(run_suite(&root, &Selection::default(), &engine, None).is_err());
    fs::create_dir_all(root.join("test")).expect("dir");
    let report = run_suite(&root, &Selection::default(), &engine, None).expect("runs");
    assert_eq!(report.total.total(), 0);
    assert_eq!(report.total.percent(), 0.0);
    assert!(engine.jobs().is_empty());
}
