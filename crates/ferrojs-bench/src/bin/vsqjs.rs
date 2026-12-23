//! Times the `ferrojs` command against a reference engine, normally
//! QuickJS's `qjs` (task 1.15, D-115).
//!
//! ```text
//! vsqjs --ferrojs <path> --reference <path> [--name <label>]
//!       [--scripts <dir>] [--runs <n>] [--only <a,b,...>] [--out <file>]
//! ```
//!
//! Every `*.js` file in the scripts directory (default
//! `crates/ferrojs-bench/scripts`) runs once on each engine to check that
//! it prints its `// expect:` line, then `--runs` times (default 5) on each,
//! alternating, and the median wall time per engine is kept. The Markdown
//! table and the geometric mean ratio go to standard output, and to
//! `--out` when given. Wall time includes process start, which the
//! `startup` script measures on its own.
//!
//! Exit codes: 0 done, 1 an engine printed the wrong output or failed,
//! 2 usage or I/O error. This is a measuring tool, not a gate step:
//! wall-clock numbers depend on the machine (see `docs/reports/quickjs.md`).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

use ferrojs_bench::versus::{median, parse_header, report, Row};

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("vsqjs: {e}");
            ExitCode::from(2)
        }
    }
}

struct Options {
    ferrojs: PathBuf,
    reference: PathBuf,
    name: String,
    scripts: PathBuf,
    runs: usize,
    only: Option<Vec<String>>,
    out: Option<PathBuf>,
}

fn options() -> Result<Options, String> {
    let mut ferrojs = None;
    let mut reference = None;
    let mut name = "QuickJS".to_owned();
    let mut scripts = PathBuf::from("crates/ferrojs-bench/scripts");
    let mut runs = 5;
    let mut only = None;
    let mut out = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--ferrojs" => ferrojs = Some(PathBuf::from(value()?)),
            "--reference" => reference = Some(PathBuf::from(value()?)),
            "--name" => name = value()?,
            "--scripts" => scripts = PathBuf::from(value()?),
            "--runs" => {
                runs = value()?
                    .parse()
                    .map_err(|e| format!("--runs: {e}"))
                    .and_then(|n: usize| {
                        if n == 0 {
                            Err("--runs must be at least 1".into())
                        } else {
                            Ok(n)
                        }
                    })?
            }
            "--only" => only = Some(value()?.split(',').map(str::to_owned).collect()),
            "--out" => out = Some(PathBuf::from(value()?)),
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    Ok(Options {
        ferrojs: ferrojs.ok_or("--ferrojs is required")?,
        reference: reference.ok_or("--reference is required")?,
        name,
        scripts,
        runs,
        only,
        out,
    })
}

/// Runs `engine script` once; returns the trimmed standard output and the
/// wall time, or an error if it failed.
fn run_once(engine: &Path, script: &Path) -> Result<(String, Duration), String> {
    let start = Instant::now();
    let out = Command::new(engine)
        .arg(script)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("can't run {}: {e}", engine.display()))?;
    let elapsed = start.elapsed();
    if !out.status.success() {
        return Err(format!(
            "{} {} exited with {}: {}",
            engine.display(),
            script.display(),
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok((
        String::from_utf8_lossy(&out.stdout).trim().to_owned(),
        elapsed,
    ))
}

fn run() -> Result<ExitCode, String> {
    let o = options()?;
    let mut scripts: Vec<PathBuf> = std::fs::read_dir(&o.scripts)
        .map_err(|e| format!("can't read {}: {e}", o.scripts.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "js"))
        .collect();
    scripts.sort();
    let mut rows = Vec::new();
    let mut failed = false;
    for script in &scripts {
        let name = script
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if o.only.as_ref().is_some_and(|only| !only.contains(&name)) {
            continue;
        }
        let source = std::fs::read_to_string(script)
            .map_err(|e| format!("can't read {}: {e}", script.display()))?;
        let header = parse_header(&source).map_err(|e| format!("{}: {e}", script.display()))?;
        let mut check = |engine: &Path| match run_once(engine, script) {
            Ok((out, _)) if out == header.expect => true,
            Ok((out, _)) => {
                eprintln!(
                    "{name}: {} printed {out:?}, expected {:?}",
                    engine.display(),
                    header.expect
                );
                false
            }
            Err(e) => {
                eprintln!("{name}: {e}");
                false
            }
        };
        if !(check(&o.ferrojs) & check(&o.reference)) {
            failed = true;
            continue;
        }
        let mut f = Vec::with_capacity(o.runs);
        let mut r = Vec::with_capacity(o.runs);
        for _ in 0..o.runs {
            f.push(run_once(&o.ferrojs, script)?.1);
            r.push(run_once(&o.reference, script)?.1);
        }
        let row = Row {
            name,
            ferrojs: median(&f),
            reference: median(&r),
        };
        eprintln!("{}: {:.2}×", row.name, row.ratio());
        rows.push(row);
    }
    let text = report(&rows, &o.name, o.runs);
    print!("{text}");
    if let Some(path) = &o.out {
        std::fs::write(path, &text).map_err(|e| format!("can't write {}: {e}", path.display()))?;
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
