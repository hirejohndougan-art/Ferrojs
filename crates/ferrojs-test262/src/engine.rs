//! The interface between the runner and a JavaScript engine.
//!
//! An engine only reports what happened (an error with its phase and name,
//! and what the test printed). Deciding pass or fail is the runner's job
//! (`judge.rs`), so every engine is held to exactly the same rules.

use crate::job::{Job, Mode};
use crate::metadata::Phase;
use ferrojs_compiler::Goal;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// An uncaught error.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thrown {
    /// `None` when the engine cannot tell which phase it came from.
    pub phase: Option<Phase>,
    /// The thrown value's constructor name, e.g. `SyntaxError`, `Test262Error`.
    pub name: String,
    pub message: String,
}

/// What happened when an engine ran a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Execution {
    /// The test ran to completion (with or without an uncaught error).
    Completed {
        error: Option<Thrown>,
        printed: Vec<String>,
    },
    /// The engine can't run this yet. Counted as "not run", never as passing.
    Unsupported(String),
    Timeout,
    /// The engine process died or misbehaved.
    Crash(String),
}

pub trait Engine: Send + Sync {
    fn name(&self) -> &str;
    fn run(&self, job: &Job) -> Execution;
}

/// FerroJS itself, in process (task 1.10d). Every job gets a fresh
/// [`ferrojs::Engine`] (a new realm, as Test262 requires) on its own thread,
/// with Test262's host-defined `print` and a minimal `$262`.
///
/// The front end's early-error check runs first, exactly as before the
/// engine could run code, so a negative syntax test is judged the same way
/// whatever the interpreter does. Modules can't run yet and are reported as
/// not run.
pub struct FerroJs {
    timeout: Duration,
}

/// Stack for the thread a job runs on. The compiler and the interpreter's
/// native helpers recurse on deeply nested source; a stack overflow would
/// abort the whole run, so give them room (only touched pages cost memory).
const JOB_STACK: usize = 64 << 20;

/// How long a job may take to stop after its interrupt flag is set before
/// the runner gives up waiting for its thread.
const STOP_GRACE: Duration = Duration::from_secs(5);

/// Defines `$262` for a job. Host functions can only return primitives and
/// can't call back into JavaScript yet (D-054), so `$262` has what plain
/// JavaScript can build: `global` and an empty `agent`. `evalScript`,
/// `createRealm`, `detachArrayBuffer` and `gc` come with the features they
/// need. An implicit global assignment, not `var`, so `$262` is
/// configurable as in other hosts; the global object comes from a sloppy
/// function's `this` because top-level `this` doesn't compile yet.
const SETUP_262: &str = "$262 = { agent: {} }; $262.global = (function () { return this; })();";

impl FerroJs {
    /// `timeout` is the wall-clock limit per job; a job still running then
    /// is interrupted and reported as timed out.
    pub fn new(timeout: Duration) -> FerroJs {
        FerroJs { timeout }
    }

    /// The (source, goal) pairs a job is made of. A module job's prelude is a
    /// separate script, checked first.
    fn sources(job: &Job) -> Vec<(String, Goal)> {
        match job.mode {
            Mode::Module => {
                let mut v = Vec::new();
                if !job.prelude.is_empty() {
                    v.push((job.prelude.clone(), Goal::Script));
                }
                v.push((job.body.clone(), Goal::Module));
                v
            }
            _ => vec![(job.script_source(), Goal::Script)],
        }
    }

    /// Runs `source` as a script on a fresh engine, on a new thread, within
    /// the timeout.
    fn execute(&self, source: String) -> Execution {
        let (stop_tx, stop_rx) = mpsc::channel::<Arc<AtomicBool>>();
        let (done_tx, done_rx) = mpsc::channel::<Execution>();
        let spawned = std::thread::Builder::new()
            .name("ferrojs-job".into())
            .stack_size(JOB_STACK)
            .spawn(move || {
                let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    run_in_fresh_engine(&source, &stop_tx)
                }));
                let execution = result.unwrap_or_else(|panic| {
                    let why = panic
                        .downcast_ref::<&str>()
                        .map(|s| s.to_string())
                        .or_else(|| panic.downcast_ref::<String>().cloned())
                        .unwrap_or_else(|| "unknown panic".into());
                    Execution::Crash(format!("panic: {why}"))
                });
                let _ = done_tx.send(execution);
            });
        if let Err(e) = spawned {
            return Execution::Crash(format!("could not start a job thread: {e}"));
        }
        match done_rx.recv_timeout(self.timeout) {
            Ok(execution) => execution,
            Err(RecvTimeoutError::Disconnected) => Execution::Crash("job thread died".into()),
            Err(RecvTimeoutError::Timeout) => {
                // Stop the script, then wait (bounded) so a timed-out job
                // doesn't keep a core busy. A job that never checks the
                // flag is left behind; its thread ends with the process.
                if let Ok(flag) = stop_rx.try_recv() {
                    flag.store(true, Ordering::Relaxed);
                }
                let _ = done_rx.recv_timeout(STOP_GRACE);
                Execution::Timeout
            }
        }
    }
}

/// How a thrown value without a name is reported: by its `typeof` and
/// its string form, the same way `drivers/node-driver.js` reports one, so
/// the differential test (D-013) compares a thrown primitive equally on
/// both engines. A `typeof` result is never the name of an error type, so
/// a thrown primitive can't pass a Test262 negative test.
fn unnamed_thrown(value: &ferrojs::JsValue) -> Thrown {
    use ferrojs::JsValue;
    let name = match value {
        JsValue::Undefined => "undefined",
        JsValue::Null | JsValue::Object => "object",
        JsValue::Bool(_) => "boolean",
        JsValue::Number(_) => "number",
        JsValue::String(_) => "string",
        JsValue::Function => "function",
    };
    Thrown {
        phase: Some(Phase::Runtime),
        name: name.into(),
        message: value.to_string(),
    }
}

/// The heap each Test262 and differential test runs in: 16 MiB, the size
/// the Test262 baseline was recorded with. It stays this small (the
/// engine's default is 256 MiB) so that a test which allocates without end
/// fails quickly and many tests can run in parallel.
pub const TEST_HEAP_SIZE: u64 = 16 * 1024 * 1024;

/// The body of a job thread: makes the engine, hands its interrupt flag to
/// the runner, installs the host hooks and runs the script.
fn run_in_fresh_engine(source: &str, stop: &mpsc::Sender<Arc<AtomicBool>>) -> Execution {
    let options = ferrojs::Options {
        heap_size: TEST_HEAP_SIZE,
        ..ferrojs::Options::default()
    };
    let mut engine = match ferrojs::Engine::with_options(options) {
        Ok(e) => e,
        Err(e) => return Execution::Crash(format!("could not make an engine: {e}")),
    };
    let _ = stop.send(engine.interrupt_handle());

    let printed = Rc::new(RefCell::new(Vec::new()));
    let sink = printed.clone();
    let installed = engine.register("print", move |args| {
        // `String(msg)`, like the Node driver: no argument prints `undefined`.
        let line = args
            .first()
            .unwrap_or(&ferrojs::JsValue::Undefined)
            .to_string();
        sink.borrow_mut().push(line);
        Ok(ferrojs::JsValue::Undefined)
    });
    if let Err(e) = installed {
        return Execution::Crash(format!("could not install print: {e}"));
    }
    if let Err(e) = engine.run(SETUP_262) {
        return Execution::Crash(format!("could not define $262: {e}"));
    }

    let error = match engine.run(source) {
        Ok(()) => None,
        Err(ferrojs::Error::Syntax { message, .. }) => Some(Thrown {
            phase: Some(Phase::Parse),
            name: "SyntaxError".into(),
            message,
        }),
        Err(ferrojs::Error::Unsupported(what)) => return Execution::Unsupported(what),
        Err(ferrojs::Error::Uncaught {
            value,
            name,
            message,
        }) => Some(match name {
            Some(name) => Thrown {
                phase: Some(Phase::Runtime),
                name,
                message: message.unwrap_or_default(),
            },
            None => unnamed_thrown(&value),
        }),
        Err(ferrojs::Error::Terminated) => return Execution::Timeout,
        Err(ferrojs::Error::OutOfMemory) => return Execution::Crash("out of memory".into()),
    };
    let printed = printed.borrow().clone();
    Execution::Completed { error, printed }
}

impl Engine for FerroJs {
    fn name(&self) -> &str {
        "ferrojs"
    }

    fn run(&self, job: &Job) -> Execution {
        for (source, goal) in Self::sources(job) {
            if let Err(e) = ferrojs_compiler::check(&source, goal) {
                return Execution::Completed {
                    error: Some(Thrown {
                        phase: Some(Phase::Parse),
                        name: "SyntaxError".into(),
                        message: e.to_string(),
                    }),
                    printed: Vec::new(),
                };
            }
        }
        match &job.negative {
            // The test expects an early error and the front end found none.
            // Whatever running the code would do, a parse-phase error can no
            // longer happen, so this is a real failure, not "not run".
            Some(n) if n.phase == Phase::Parse => Execution::Completed {
                error: None,
                printed: Vec::new(),
            },
            _ if job.mode == Mode::Module => {
                Execution::Unsupported("FerroJS cannot run modules yet".into())
            }
            _ => self.execute(job.script_source()),
        }
    }
}

#[derive(Serialize)]
struct WireJob<'a> {
    kind: &'static str,
    /// Script runs: the full source. Module runs: the prelude script.
    prelude: &'a str,
    /// Module runs only: the module source.
    source: &'a str,
    path: String,
    is_async: bool,
    timeout_ms: u64,
}

#[derive(Deserialize)]
struct WireResult {
    error: Option<Thrown>,
    #[serde(default)]
    printed: Vec<String>,
}

struct Worker {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

impl Worker {
    fn spawn(command: &[String]) -> std::io::Result<Worker> {
        let mut child = Command::new(&command[0])
            .args(&command[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let stdin = child.stdin.take().expect("stdin is piped");
        let stdout = child.stdout.take().expect("stdout is piped");
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(line) => {
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Worker {
            child,
            stdin,
            lines,
        })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// An engine running as long-lived worker processes that speak one JSON
/// object per line. Used for reference engines (Node.js today; SpiderMonkey
/// later) so the runner can be checked against known-good results, and for
/// the differential testing in the quality plan.
pub struct External {
    name: String,
    command: Vec<String>,
    timeout: Duration,
    idle: Mutex<Vec<Worker>>,
}

impl External {
    pub fn new(name: impl Into<String>, command: Vec<String>, timeout: Duration) -> External {
        assert!(!command.is_empty(), "external engine needs a command");
        External {
            name: name.into(),
            command,
            timeout,
            idle: Mutex::new(Vec::new()),
        }
    }

    /// Node.js with the bundled driver (`drivers/node-driver.js`).
    pub fn node(timeout: Duration) -> External {
        let driver: PathBuf = [env!("CARGO_MANIFEST_DIR"), "drivers", "node-driver.js"]
            .iter()
            .collect();
        External::new(
            "node",
            vec![
                "node".into(),
                "--experimental-vm-modules".into(),
                "--expose-gc".into(),
                "--no-warnings".into(),
                driver.to_string_lossy().into_owned(),
            ],
            timeout,
        )
    }

    fn take_worker(&self) -> std::io::Result<Worker> {
        let pooled = self.idle.lock().expect("worker pool lock").pop();
        match pooled {
            Some(w) => Ok(w),
            None => Worker::spawn(&self.command),
        }
    }
}

impl Engine for External {
    fn name(&self) -> &str {
        &self.name
    }

    fn run(&self, job: &Job) -> Execution {
        let script;
        let wire = match job.mode {
            Mode::Module => WireJob {
                kind: "module",
                prelude: &job.prelude,
                source: &job.body,
                path: job.path.to_string_lossy().into_owned(),
                is_async: job.is_async,
                timeout_ms: self.timeout.as_millis() as u64,
            },
            _ => {
                script = job.script_source();
                WireJob {
                    kind: "script",
                    prelude: &script,
                    source: "",
                    path: job.path.to_string_lossy().into_owned(),
                    is_async: job.is_async,
                    timeout_ms: self.timeout.as_millis() as u64,
                }
            }
        };
        let line = match serde_json::to_string(&wire) {
            Ok(l) => l,
            Err(e) => return Execution::Crash(format!("could not encode job: {e}")),
        };

        let mut worker = match self.take_worker() {
            Ok(w) => w,
            Err(e) => return Execution::Crash(format!("could not start {}: {e}", self.command[0])),
        };
        if writeln!(worker.stdin, "{line}")
            .and_then(|_| worker.stdin.flush())
            .is_err()
        {
            return Execution::Crash("worker stopped accepting jobs".into());
        }
        // The driver enforces the test's own timeout; this is a hard backstop.
        let deadline = self.timeout + Duration::from_secs(5);
        match worker.lines.recv_timeout(deadline) {
            Ok(reply) => {
                let result = serde_json::from_str::<WireResult>(&reply);
                self.idle.lock().expect("worker pool lock").push(worker);
                match result {
                    Ok(r) => Execution::Completed {
                        error: r.error,
                        printed: r.printed,
                    },
                    Err(e) => Execution::Crash(format!("bad reply from worker: {e}")),
                }
            }
            // Dropping the worker kills it; a fresh one is started next time.
            Err(RecvTimeoutError::Timeout) => Execution::Timeout,
            Err(RecvTimeoutError::Disconnected) => Execution::Crash("worker exited".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::Negative;

    fn job(mode: Mode, prelude: &str, body: &str, negative: Option<Phase>) -> Job {
        Job {
            id: "t.js".into(),
            rel_path: "t.js".into(),
            path: "t.js".into(),
            mode,
            prelude: prelude.into(),
            body: body.into(),
            negative: negative.map(|phase| Negative {
                phase,
                error_type: "SyntaxError".into(),
            }),
            is_async: false,
            features: Vec::new(),
        }
    }

    fn parse_error(e: &Execution) -> bool {
        matches!(
            e,
            Execution::Completed { error: Some(Thrown { phase: Some(Phase::Parse), name, .. }), .. }
                if name == "SyntaxError"
        )
    }

    fn ferrojs() -> FerroJs {
        FerroJs::new(Duration::from_secs(10))
    }

    fn completed(e: &Execution) -> (&Option<Thrown>, &[String]) {
        match e {
            Execution::Completed { error, printed } => (error, printed),
            other => panic!("not completed: {other:?}"),
        }
    }

    #[test]
    fn ferrojs_reports_early_errors_in_the_parse_phase() {
        let e = ferrojs().run(&job(
            Mode::NonStrict,
            "",
            "let a; let a;",
            Some(Phase::Parse),
        ));
        assert!(parse_error(&e), "{e:?}");
        // The strict prelude counts: this only fails in strict mode.
        let strict = job(Mode::Strict, "'use strict';\n", "with ({}) {}", None);
        assert!(parse_error(&ferrojs().run(&strict)));
        assert!(!parse_error(&ferrojs().run(&job(
            Mode::NonStrict,
            "",
            "with ({}) {}",
            None
        ))));
    }

    #[test]
    fn ferrojs_missing_an_early_error_is_a_failure_not_a_skip() {
        let e = ferrojs().run(&job(Mode::NonStrict, "", "1;", Some(Phase::Parse)));
        assert_eq!(
            e,
            Execution::Completed {
                error: None,
                printed: Vec::new()
            }
        );
    }

    #[test]
    fn ferrojs_runs_scripts_and_collects_print() {
        let e = ferrojs().run(&job(
            Mode::NonStrict,
            "var p = 'x';\n",
            "print(p + 1); print(2 * 3); print();",
            None,
        ));
        let (error, printed) = completed(&e);
        assert_eq!(*error, None);
        assert_eq!(printed, ["x1", "6", "undefined"]);
    }

    #[test]
    fn ferrojs_reports_runtime_errors_by_name() {
        let e = ferrojs().run(&job(Mode::NonStrict, "", "print(1); nope;", None));
        let (error, printed) = completed(&e);
        let t = error.as_ref().expect("threw");
        assert_eq!(t.phase, Some(Phase::Runtime));
        assert_eq!(t.name, "ReferenceError");
        assert_eq!(printed, ["1"]);

        // A user-defined error class reports its name; a thrown primitive
        // never looks like an error type.
        let e = ferrojs().run(&job(
            Mode::NonStrict,
            "function Test262Error(m) { this.message = m; }\n\
             Test262Error.prototype.name = 'Test262Error';\n",
            "throw new Test262Error('bad');",
            None,
        ));
        let t = completed(&e).0.clone().expect("threw");
        assert_eq!(
            (t.name.as_str(), t.message.as_str()),
            ("Test262Error", "bad")
        );
        let e = ferrojs().run(&job(Mode::NonStrict, "", "throw 'TypeError';", None));
        assert_ne!(completed(&e).0.as_ref().expect("threw").name, "TypeError");
    }

    #[test]
    fn ferrojs_reports_thrown_primitives_like_the_node_driver() {
        // drivers/node-driver.js names an unnamed thrown value by its
        // typeof and gives String(value) as the message.
        for (source, name, message) in [
            ("throw 'plain string';", "string", "plain string"),
            ("throw 42;", "number", "42"),
            ("throw -0;", "number", "0"),
            ("throw true;", "boolean", "true"),
            ("throw undefined;", "undefined", "undefined"),
            ("throw null;", "object", "null"),
        ] {
            let e = ferrojs().run(&job(Mode::NonStrict, "", source, None));
            let t = completed(&e).0.clone().expect("threw");
            assert_eq!(t.phase, Some(Phase::Runtime), "{source}");
            assert_eq!(
                (t.name.as_str(), t.message.as_str()),
                (name, message),
                "{source}"
            );
        }
    }

    #[test]
    fn ferrojs_gives_each_job_a_fresh_realm_with_262() {
        let a = ferrojs().run(&job(Mode::NonStrict, "", "var leaked = 1;", None));
        assert_eq!(completed(&a).0, &None);
        let b = ferrojs().run(&job(
            Mode::NonStrict,
            "",
            "print(typeof leaked); print($262.global === (function () { return this; })()); print(typeof $262.agent);",
            None,
        ));
        assert_eq!(completed(&b).1, ["undefined", "true", "object"]);
    }

    #[test]
    fn ferrojs_times_out_endless_loops() {
        let e = FerroJs::new(Duration::from_millis(200)).run(&job(
            Mode::NonStrict,
            "",
            "for (;;) {}",
            None,
        ));
        assert_eq!(e, Execution::Timeout);
    }

    #[test]
    fn ferrojs_parses_modules_and_their_prelude_separately() {
        let m = job(
            Mode::Module,
            "var x = 1;",
            "export const y = await 2;",
            None,
        );
        assert!(matches!(ferrojs().run(&m), Execution::Unsupported(_)));
        // The prelude is a script: `await` there is not top-level await.
        let bad = job(Mode::Module, "await 1;", "export {};", None);
        assert!(parse_error(&ferrojs().run(&bad)));
        let bad = job(Mode::Module, "", "with ({}) {}", Some(Phase::Parse));
        assert!(parse_error(&ferrojs().run(&bad)));
    }
}
