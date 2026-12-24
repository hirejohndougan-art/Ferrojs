//! The `jsdiff` binary end to end (D-013, D-065): argument handling, exit
//! codes (0 pass, 1 difference, 2 usage or input problem), the report it
//! prints, and how `pending.txt` is applied. The unit tests in `lib.rs`
//! cover the comparison itself; these check the wiring the gate relies on,
//! since the gate only looks at the exit status.
//!
//! Every test builds its own small corpus in a fresh temporary directory.
//! Tests that need the reference engine are skipped when `node` isn't
//! installed, like `tests/corpus.rs`.
//!
//! A guaranteed difference comes from `Math.random()`: two engines (or two
//! Node.js processes) print different numbers, whatever FerroJS supports.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

fn jsdiff(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_jsdiff"))
        .args(args)
        .output()
        .expect("jsdiff runs")
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn node_available() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

macro_rules! require_node {
    () => {
        if !node_available() {
            eprintln!("node not found; skipping");
            return;
        }
    };
}

/// A temporary corpus directory, removed when dropped.
struct Corpus {
    dir: PathBuf,
}

impl Corpus {
    fn new(files: &[(&str, &str)]) -> Corpus {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ferrojs-diff-cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let corpus = Corpus { dir };
        for (name, body) in files {
            corpus.write(name, body);
        }
        corpus
    }

    fn write(&self, name: &str, body: &str) {
        let path = self.dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, body).unwrap();
    }

    fn path(&self) -> &str {
        self.dir.to_str().unwrap()
    }

    fn file(&self, name: &str) -> String {
        self.dir.join(name).to_str().unwrap().to_owned()
    }
}

impl Drop for Corpus {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const MATCHES: &str = "var s = 0;\nfor (var i = 1; i <= 4; i++) s += i;\nprint('sum ' + s);\n";
const RANDOM: &str = "print(Math.random());\n";

/// The summary line: `<n> files: <m> match, <d> differ, <p> pending ..., <s> skipped ...`.
fn summary(out: &Output) -> (usize, usize, usize, usize) {
    let stdout = text(&out.stdout);
    let line = stdout
        .lines()
        .find(|l| l.contains(" files: "))
        .unwrap_or_else(|| panic!("no summary line in:\n{stdout}"));
    let n: Vec<usize> = line
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect();
    assert_eq!(n.len(), 5, "{line}");
    assert_eq!(
        n[0],
        n[1] + n[2] + n[3] + n[4],
        "counts don't add up: {line}"
    );
    (n[1], n[2], n[3], n[4])
}

fn assert_usage(out: &Output, problem: &str) {
    assert_eq!(out.status.code(), Some(2), "{}", text(&out.stderr));
    let stderr = text(&out.stderr);
    assert!(
        stderr.contains(problem),
        "missing {problem:?} in:\n{stderr}"
    );
    assert!(stderr.contains("usage: jsdiff"), "{stderr}");
    assert!(out.stdout.is_empty(), "{}", text(&out.stdout));
}

// ---- Usage and input problems: status 2, no engine needed. ----

#[test]
fn no_arguments_is_a_usage_error() {
    assert_usage(&jsdiff(&[]), "give at least one file or directory");
}

#[test]
fn help_prints_usage() {
    for flag in ["-h", "--help"] {
        assert_usage(&jsdiff(&[flag]), "usage: jsdiff");
    }
}

#[test]
fn unknown_option_is_a_usage_error() {
    assert_usage(&jsdiff(&["--fast", "x.js"]), "unknown option --fast");
}

#[test]
fn option_values_are_checked() {
    assert_usage(&jsdiff(&["--engine"]), "--engine needs a value");
    assert_usage(&jsdiff(&["--timeout"]), "--timeout needs seconds");
    assert_usage(
        &jsdiff(&["--timeout", "soon", "x.js"]),
        "--timeout needs seconds",
    );
    assert_usage(
        &jsdiff(&["--timeout", "-1", "x.js"]),
        "--timeout needs seconds",
    );
    assert_usage(
        &jsdiff(&["--engine", "spidermonkey", "x.js"]),
        "unknown engine spidermonkey (expected ferrojs or node)",
    );
}

#[test]
fn a_missing_path_is_reported() {
    let c = Corpus::new(&[]);
    let missing = c.file("nope");
    let out = jsdiff(&[&missing]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        text(&out.stderr).contains(&format!("could not read {missing}")),
        "{}",
        text(&out.stderr)
    );
}

#[test]
fn a_corpus_without_js_files_is_an_error_not_a_pass() {
    // An empty or mistyped corpus must not pass the gate by testing nothing.
    let c = Corpus::new(&[("notes.txt", "print(1)"), ("lib/x.mjs", "print(1)")]);
    let out = jsdiff(&[c.path()]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("no .js files found"));
    // Same for a single file that isn't a `.js` file.
    let out = jsdiff(&[&c.file("notes.txt")]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("no .js files found"));
}

#[test]
fn a_directory_named_pending_txt_is_not_a_list() {
    // Only a file is read as the pending list; a directory with that name
    // is neither a list nor an error.
    require_node!();
    let c = Corpus::new(&[("a.js", MATCHES)]);
    std::fs::create_dir_all(c.dir.join("pending.txt")).unwrap();
    let out = jsdiff(&[c.path()]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stdout));
}

// ---- Runs against Node.js. ----

#[test]
fn matching_files_pass_with_status_0() {
    require_node!();
    let c = Corpus::new(&[
        ("a.js", MATCHES),
        ("sub/b.js", "print('x' + 1);\nprint(typeof undefined);\n"),
        // Uncaught errors compare by constructor name and phase only.
        ("sub/throws.js", "print('before');\nnull.x;\n"),
        ("sub/early.js", "print('never');\nlet a; let a;\n"),
    ]);
    let out = jsdiff(&[c.path()]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.starts_with("Differential test: ferrojs vs node\n"),
        "{stdout}"
    );
    assert_eq!(summary(&out), (4, 0, 0, 0), "{stdout}");
    assert!(!stdout.contains("DIFFER"), "{stdout}");
}

#[test]
fn a_difference_fails_with_status_1_and_names_the_file() {
    require_node!();
    let c = Corpus::new(&[("a.js", MATCHES), ("dir/rand.js", RANDOM)]);
    let out = jsdiff(&[c.path()]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    assert_eq!(summary(&out), (1, 1, 0, 0), "{stdout}");
    // Names are relative to the corpus root, with `/` separators.
    assert!(
        stdout.contains("  DIFFER dir/rand.js: printed output differs at line 1"),
        "{stdout}"
    );
}

#[test]
fn engine_node_checks_the_harness_against_a_second_node() {
    require_node!();
    let c = Corpus::new(&[("a.js", MATCHES)]);
    let out = jsdiff(&["--engine", "node", c.path()]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.starts_with("Differential test: node vs node\n"),
        "{stdout}"
    );
    assert_eq!(summary(&out), (1, 0, 0, 0));
    // A file that isn't deterministic differs even between two Node.js
    // processes: that is what the `--engine node` gate step catches.
    c.write("rand.js", RANDOM);
    let out = jsdiff(&["--engine", "node", c.path()]);
    assert_eq!(out.status.code(), Some(1), "{}", text(&out.stdout));
    assert!(text(&out.stdout).contains("  DIFFER rand.js:"));
}

#[test]
fn a_single_file_is_named_by_its_file_name() {
    require_node!();
    let c = Corpus::new(&[("deep/er/rand.js", RANDOM)]);
    let out = jsdiff(&["--engine", "node", &c.file("deep/er/rand.js")]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stdout).contains("  DIFFER rand.js:"),
        "{}",
        text(&out.stdout)
    );
}

#[test]
fn several_roots_are_run_together() {
    require_node!();
    let a = Corpus::new(&[("a.js", MATCHES), ("b.js", MATCHES)]);
    let b = Corpus::new(&[("c.js", MATCHES)]);
    let out = jsdiff(&["--engine", "node", a.path(), &b.file("c.js")]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stdout));
    assert_eq!(summary(&out), (3, 0, 0, 0));
}

#[test]
fn a_pending_file_that_still_differs_passes() {
    require_node!();
    let c = Corpus::new(&[
        ("a.js", MATCHES),
        ("dir/rand.js", RANDOM),
        (
            "pending.txt",
            "# known gaps\n\n  dir/rand.js   # random numbers never match\n",
        ),
    ]);
    let out = jsdiff(&[c.path()]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}");
    assert_eq!(summary(&out), (1, 0, 1, 0), "{stdout}");
    assert!(
        stdout.contains("  pending dir/rand.js: printed output differs"),
        "{stdout}"
    );
    assert!(!stdout.contains("DIFFER"), "{stdout}");
}

#[test]
fn a_pending_file_that_matches_now_fails() {
    // The list only shrinks (D-065): a fixed file must come off it.
    require_node!();
    let c = Corpus::new(&[("a.js", MATCHES), ("pending.txt", "a.js # was broken\n")]);
    let out = jsdiff(&[c.path()]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    assert!(
        stdout.contains("  DIFFER a.js: listed in pending.txt but matches now"),
        "{stdout}"
    );
    assert_eq!(summary(&out), (0, 1, 0, 0), "{stdout}");
}

#[test]
fn a_pending_entry_for_a_missing_file_fails() {
    require_node!();
    let c = Corpus::new(&[("a.js", MATCHES), ("pending.txt", "gone.js # renamed\n")]);
    let out = jsdiff(&[c.path()]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    assert!(
        stdout.contains("  DIFFER pending.txt: gone.js: no such corpus file"),
        "{stdout}"
    );
}

#[test]
fn engine_node_ignores_the_pending_list() {
    // `pending.txt` records FerroJS's gaps; Node.js against Node.js must
    // match on every file, listed or not.
    require_node!();
    let c = Corpus::new(&[
        ("a.js", MATCHES),
        ("rand.js", RANDOM),
        ("pending.txt", "a.js\nrand.js\ngone.js\n"),
    ]);
    let out = jsdiff(&["--engine", "node", c.path()]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    assert_eq!(summary(&out), (1, 1, 0, 0), "{stdout}");
    assert!(
        stdout.contains("  DIFFER rand.js: printed output differs"),
        "{stdout}"
    );
    assert!(!stdout.contains("  pending "), "{stdout}");
    assert!(!stdout.contains("no such corpus file"), "{stdout}");
}

#[test]
fn a_file_that_never_ends_times_out_as_a_difference() {
    require_node!();
    let c = Corpus::new(&[("loop.js", "print('start');\nfor (;;) {}\n")]);
    let started = std::time::Instant::now();
    let out = jsdiff(&["--timeout", "1", c.path()]);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}");
    assert!(
        stdout.contains("  DIFFER loop.js: engine timed out"),
        "{stdout}"
    );
    // The interrupt flag stops the script, so the run takes about 1 s for
    // FerroJS plus 1 s for the reference (also timed out); waiting out the
    // 5 s grace period for a job that ignored the flag would take over 6 s.
    assert!(
        started.elapsed() < std::time::Duration::from_secs(6),
        "took {:?}",
        started.elapsed()
    );
}
