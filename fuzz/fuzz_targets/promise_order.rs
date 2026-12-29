//! Promise job order against an executable model of the spec.
//!
//! The other script targets (`run_script`, `gen_script`, `gen_features`)
//! only catch panics, verifier failures and differences between heap
//! sizes: a promise reaction that runs one tick early or late passes all
//! of them. This target generates small programs made of promises and
//! async functions, computes the exact output the spec requires with a
//! model of the job queue written from ECMA-262 (§27.2 and §27.7), and
//! fails if FerroJS prints anything else.
//!
//! A program is a list of top-level statements, each run once, in order:
//! - `var dK = Promise.withResolvers(); var pI = dK.promise;`
//! - `var pI = pJ.then(h, h)` (each `h` a handler or `null`),
//!   `pJ.catch(h)`, `pJ.finally(h)` or `pJ.finally()`;
//! - `var pI = Promise.resolve(v)` and `Promise.reject(v)`;
//! - `async function aK() { ... } var pI = aK();`, whose body prints,
//!   awaits values (printing what each await gives), settles deferreds,
//!   optionally inside one `try`/`catch`, and then returns or throws;
//! - `dK.resolve(v)`, `dK.reject(v)` and `print(..)`.
//!
//! A handler prints its tag and argument, settles deferreds, and then
//! falls off the end, returns a value or throws one. A value is a small
//! number, `undefined`, a promise variable (possibly one not assigned yet,
//! which is `undefined` then) or a thenable object literal whose `then`
//! prints, resolves, rejects or throws (or several of these, to exercise
//! the already-resolved flag). Self-resolution and settling a deferred
//! that isn't assigned yet are allowed: both are `TypeError`s the model
//! knows about. Every value is printed through `sh`, which prints an
//! error by its name only.
//!
//! The model follows the spec's algorithms step by step (see the comments
//! on each function): resolving functions with their shared
//! already-resolved record, NewPromiseResolveThenableJob for promises and
//! thenables alike, PerformPromiseThen on pending and settled promises,
//! `finally`'s thenFinally/catchFinally with PromiseResolve, and Await
//! with PromiseResolve. The model was checked against Node.js on many
//! thousands of generated programs (see `docs/held/side-promise-order-fuzz.md`).
//!
//! Set `PROMISE_ORDER_DUMP=1` to print each program and both outputs to
//! stderr, or `PROMISE_ORDER_DIR=<dir>` to write each program as
//! `<hash>.js` with the model's output as `<hash>.expected`, for checking
//! the model against another engine (`tools/promise-order-check.sh`).
#![no_main]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

// ---------------------------------------------------------------------
// Input bytes
// ---------------------------------------------------------------------

/// The fuzzer's bytes as a stream of choices (zeros once they run out,
/// so every input makes a finite program).
struct Src<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Src<'_> {
    fn byte(&mut self) -> u8 {
        let b = self.data.get(self.pos).copied().unwrap_or(0);
        self.pos += 1;
        b
    }

    /// A number in `0..n` (0 for `n` of 0 or 1).
    fn below(&mut self, n: usize) -> usize {
        if n <= 1 {
            0
        } else {
            usize::from(self.byte()) % n
        }
    }

    fn exhausted(&self) -> bool {
        self.pos >= self.data.len()
    }
}

// ---------------------------------------------------------------------
// Programs
// ---------------------------------------------------------------------

/// A value expression.
#[derive(Clone, Debug)]
enum Val {
    Num(u8),
    Undef,
    /// Promise variable `p<k % slots>`.
    Slot(usize),
    /// A fresh thenable object literal (index into `Program::thenables`).
    Thenable(usize),
}

/// A side effect inside a handler, a thenable, an async body or the top
/// level.
#[derive(Clone, Debug)]
enum Action {
    /// `d<k % deferreds>.resolve(v)`.
    Resolve(usize, Val),
    /// `d<k % deferreds>.reject(v)`.
    Reject(usize, Val),
}

/// How a function body ends.
#[derive(Clone, Debug)]
enum End {
    Fall,
    Return(Val),
    Throw(Val),
}

/// `function (v) { print('H<id> ' + sh(v)); actions; end }`.
#[derive(Clone, Debug)]
struct Handler {
    actions: Vec<Action>,
    end: End,
}

/// What a thenable's `then(res, rej)` does after printing its tag.
#[derive(Clone, Debug)]
enum Outcome {
    Res(Val),
    Rej(Val),
    Throw(Val),
    ResThenRej(Val, Val),
    ResThenThrow(Val, Val),
    Nothing,
}

/// One step of an async function body.
#[derive(Clone, Debug)]
enum Step {
    Print,
    /// `print('A<k>.<i> ' + sh(await v))`.
    Await(Val),
    Act(Action),
}

#[derive(Clone, Debug)]
struct AsyncDef {
    steps: Vec<Step>,
    /// The steps are inside `try { } catch (e) { print(..) }`.
    wrapped: bool,
    end: End,
}

/// What a top-level statement assigns to its promise variable.
#[derive(Clone, Debug)]
enum Make {
    /// Deferred number `k` (exact).
    Deferred(usize),
    /// `p<j>.then(f, r)` with `j` an earlier slot (exact).
    Then(usize, Option<usize>, Option<usize>),
    Catch(usize, Option<usize>),
    Finally(usize, Option<usize>),
    Resolve(Val),
    Reject(Val),
    Async(usize),
}

#[derive(Clone, Debug)]
enum Stmt {
    /// `var p<slot> = ...`.
    Make(usize, Make),
    /// A top-level action on an already assigned deferred.
    Act(Action),
    Print(usize),
}

#[derive(Debug, Default)]
struct Program {
    stmts: Vec<Stmt>,
    handlers: Vec<Handler>,
    thenables: Vec<(Outcome,)>,
    asyncs: Vec<AsyncDef>,
    slots: usize,
    deferreds: usize,
}

impl Program {
    fn slot(&self, k: usize) -> usize {
        k % self.slots
    }

    fn deferred(&self, k: usize) -> usize {
        k % self.deferreds
    }
}

// ---------------------------------------------------------------------
// Generating programs
// ---------------------------------------------------------------------

struct Gen<'a> {
    r: Src<'a>,
    p: Program,
}

impl Gen<'_> {
    fn num(&mut self) -> Val {
        Val::Num(self.r.byte() % 10)
    }

    /// A value; `depth` bounds thenables inside thenables.
    fn val(&mut self, depth: u32) -> Val {
        match self.r.below(10) {
            0..=2 => self.num(),
            3 => Val::Undef,
            4..=7 => Val::Slot(usize::from(self.r.byte())),
            _ if depth < 2 => {
                let outcome = match self.r.below(8) {
                    0 | 1 => Outcome::Res(self.val(depth + 1)),
                    2 => Outcome::Rej(self.val(depth + 1)),
                    3 => Outcome::Throw(self.num()),
                    4 => Outcome::ResThenRej(self.val(depth + 1), self.num()),
                    5 => Outcome::ResThenThrow(self.val(depth + 1), self.num()),
                    6 => Outcome::Nothing,
                    _ => Outcome::Res(self.num()),
                };
                self.p.thenables.push((outcome,));
                Val::Thenable(self.p.thenables.len() - 1)
            }
            _ => self.num(),
        }
    }

    /// An action on any deferred (resolved modulo the final count).
    fn action(&mut self) -> Action {
        let k = usize::from(self.r.byte());
        let v = self.val(0);
        if self.r.below(3) == 0 {
            Action::Reject(k, v)
        } else {
            Action::Resolve(k, v)
        }
    }

    fn end(&mut self) -> End {
        match self.r.below(6) {
            0 | 1 => End::Fall,
            2..=4 => End::Return(self.val(0)),
            _ => End::Throw(self.num()),
        }
    }

    fn handler(&mut self) -> usize {
        let n = self.r.below(3);
        let actions = (0..n).map(|_| self.action()).collect();
        let end = self.end();
        self.p.handlers.push(Handler { actions, end });
        self.p.handlers.len() - 1
    }

    fn opt_handler(&mut self) -> Option<usize> {
        if self.r.below(4) == 0 {
            None
        } else {
            Some(self.handler())
        }
    }

    fn async_def(&mut self) -> usize {
        let n = self.r.below(5);
        let steps = (0..n)
            .map(|_| match self.r.below(6) {
                0 => Step::Print,
                1 => Step::Act(self.action()),
                _ => Step::Await(self.val(0)),
            })
            .collect();
        let wrapped = self.r.below(2) == 0;
        let end = self.end();
        self.p.asyncs.push(AsyncDef {
            steps,
            wrapped,
            end,
        });
        self.p.asyncs.len() - 1
    }

    fn make(&mut self, m: Make) {
        let slot = self.p.slots;
        self.p.slots += 1;
        self.p.stmts.push(Stmt::Make(slot, m));
    }

    fn program(mut self) -> Program {
        // A deferred first, so actions always have a target.
        self.p.deferreds = 1;
        self.make(Make::Deferred(0));
        let n = 2 + self.r.below(14);
        for _ in 0..n {
            if self.r.exhausted() {
                break;
            }
            let earlier = self.p.slots;
            match self.r.below(16) {
                0 | 1 => {
                    let k = self.p.deferreds;
                    self.p.deferreds += 1;
                    self.make(Make::Deferred(k));
                }
                2..=4 => {
                    let j = self.r.below(earlier);
                    let f = self.opt_handler();
                    let r = self.opt_handler();
                    self.make(Make::Then(j, f, r));
                }
                5 => {
                    let j = self.r.below(earlier);
                    let h = self.opt_handler();
                    self.make(Make::Catch(j, h));
                }
                6 => {
                    let j = self.r.below(earlier);
                    let h = self.opt_handler();
                    self.make(Make::Finally(j, h));
                }
                7 => {
                    let v = self.val(0);
                    self.make(Make::Resolve(v));
                }
                8 => {
                    let v = self.val(0);
                    self.make(Make::Reject(v));
                }
                9 | 10 => {
                    let a = self.async_def();
                    self.make(Make::Async(a));
                }
                11..=13 => {
                    // Only deferreds that already exist: a top-level
                    // throw would end the script.
                    let k = self.r.below(self.p.deferreds);
                    let v = self.val(0);
                    let a = if self.r.below(3) == 0 {
                        Action::Reject(k, v)
                    } else {
                        Action::Resolve(k, v)
                    };
                    self.p.stmts.push(Stmt::Act(a));
                }
                _ => {
                    let n = self.p.stmts.len();
                    self.p.stmts.push(Stmt::Print(n));
                }
            }
        }
        self.p
    }
}

// ---------------------------------------------------------------------
// Writing programs as JavaScript
// ---------------------------------------------------------------------

struct Emit<'a> {
    p: &'a Program,
    out: String,
}

impl Emit<'_> {
    fn val(&mut self, v: &Val) {
        match v {
            Val::Num(n) => write!(self.out, "{n}").unwrap(),
            Val::Undef => self.out.push_str("undefined"),
            Val::Slot(k) => write!(self.out, "p{}", self.p.slot(*k)).unwrap(),
            Val::Thenable(t) => {
                write!(self.out, "{{ then: function (res, rej) {{ print('N{t}'); ").unwrap();
                let (outcome,) = &self.p.thenables[*t];
                match outcome {
                    Outcome::Res(a) => self.call("res", a),
                    Outcome::Rej(a) => self.call("rej", a),
                    Outcome::Throw(a) => self.throw(a),
                    Outcome::ResThenRej(a, b) => {
                        self.call("res", a);
                        self.call("rej", b);
                    }
                    Outcome::ResThenThrow(a, b) => {
                        self.call("res", a);
                        self.throw(b);
                    }
                    Outcome::Nothing => {}
                }
                self.out.push_str("} }");
            }
        }
    }

    fn call(&mut self, f: &str, v: &Val) {
        write!(self.out, "{f}(").unwrap();
        self.val(v);
        self.out.push_str("); ");
    }

    fn throw(&mut self, v: &Val) {
        self.out.push_str("throw ");
        self.val(v);
        self.out.push_str("; ");
    }

    fn action(&mut self, a: &Action) {
        let (k, f, v) = match a {
            Action::Resolve(k, v) => (k, "resolve", v),
            Action::Reject(k, v) => (k, "reject", v),
        };
        let name = format!("d{}.{f}", self.p.deferred(*k));
        self.call(&name, v);
    }

    fn end(&mut self, e: &End) {
        match e {
            End::Fall => {}
            End::Return(v) => {
                self.out.push_str("return ");
                self.val(v);
                self.out.push_str("; ");
            }
            End::Throw(v) => self.throw(v),
        }
    }

    fn handler(&mut self, h: Option<usize>) {
        let Some(h) = h else {
            self.out.push_str("null");
            return;
        };
        write!(self.out, "function (v) {{ print('H{h} ' + sh(v)); ").unwrap();
        let p = self.p;
        let def = &p.handlers[h];
        for a in &def.actions {
            self.action(a);
        }
        self.end(&def.end);
        self.out.push('}');
    }

    fn program(mut self) -> String {
        self.out.push_str(
            "function sh(v) { if (v instanceof Error) return v.name; return String(v); }\n",
        );
        for s in &self.p.stmts {
            match s {
                Stmt::Make(i, m) => match m {
                    Make::Deferred(k) => {
                        writeln!(
                            self.out,
                            "var d{k} = Promise.withResolvers(); var p{i} = d{k}.promise;"
                        )
                        .unwrap();
                    }
                    Make::Then(j, f, r) => {
                        write!(self.out, "var p{i} = p{j}.then(").unwrap();
                        self.handler(*f);
                        self.out.push_str(", ");
                        self.handler(*r);
                        self.out.push_str(");\n");
                    }
                    Make::Catch(j, h) => {
                        write!(self.out, "var p{i} = p{j}.catch(").unwrap();
                        self.handler(*h);
                        self.out.push_str(");\n");
                    }
                    Make::Finally(j, h) => {
                        write!(self.out, "var p{i} = p{j}.finally(").unwrap();
                        if h.is_some() {
                            self.handler(*h);
                        }
                        self.out.push_str(");\n");
                    }
                    Make::Resolve(v) => {
                        write!(self.out, "var p{i} = Promise.resolve(").unwrap();
                        self.val(v);
                        self.out.push_str(");\n");
                    }
                    Make::Reject(v) => {
                        write!(self.out, "var p{i} = Promise.reject(").unwrap();
                        self.val(v);
                        self.out.push_str(");\n");
                    }
                    Make::Async(k) => {
                        let def = &self.p.asyncs[*k];
                        write!(self.out, "async function a{k}() {{ print('A{k} start'); ").unwrap();
                        if def.wrapped {
                            self.out.push_str("try { ");
                        }
                        for (n, step) in def.steps.iter().enumerate() {
                            match step {
                                Step::Print => {
                                    write!(self.out, "print('A{k}.{n}'); ").unwrap();
                                }
                                Step::Await(v) => {
                                    write!(self.out, "print('A{k}.{n} ' + sh(await ").unwrap();
                                    self.val(v);
                                    self.out.push_str(")); ");
                                }
                                Step::Act(a) => self.action(a),
                            }
                        }
                        if def.wrapped {
                            write!(
                                self.out,
                                "}} catch (e) {{ print('A{k} caught ' + sh(e)); }} "
                            )
                            .unwrap();
                        }
                        self.end(&def.end);
                        writeln!(self.out, "}}\nvar p{i} = a{k}();").unwrap();
                    }
                },
                Stmt::Act(a) => {
                    self.action(a);
                    self.out.push('\n');
                }
                Stmt::Print(n) => writeln!(self.out, "print('S{n}');").unwrap(),
            }
        }
        self.out
    }
}

// ---------------------------------------------------------------------
// The model
// ---------------------------------------------------------------------

/// A JavaScript value as the model sees it.
#[derive(Clone, Debug, PartialEq)]
enum Mv {
    Undef,
    Num(u8),
    Promise(usize),
    Thenable(usize),
    /// A new `TypeError` object (identity never matters).
    TypeError,
}

impl Mv {
    /// What `sh(v)` prints.
    fn show(&self) -> String {
        match self {
            Mv::Undef => "undefined".into(),
            Mv::Num(n) => n.to_string(),
            Mv::Promise(_) => "[object Promise]".into(),
            Mv::Thenable(_) => "[object Object]".into(),
            Mv::TypeError => "TypeError".into(),
        }
    }
}

#[derive(Clone, Debug)]
enum State {
    Pending,
    Fulfilled(Mv),
    Rejected(Mv),
}

#[derive(Debug)]
struct PromiseM {
    state: State,
    fulfill: Vec<Reaction>,
    reject: Vec<Reaction>,
}

/// A resolve/reject pair from CreateResolvingFunctions: the promise and
/// the index of its shared alreadyResolved record.
#[derive(Clone, Copy, Debug)]
struct Resolver {
    promise: usize,
    flag: usize,
}

/// A function object the model can call.
#[derive(Clone, Debug)]
enum Callback {
    /// No handler (`undefined` in the PromiseReaction record).
    Empty,
    User(usize),
    Resolve(Resolver),
    Reject(Resolver),
    /// `finally`'s thenFinally and catchFinally closures (§27.2.5.3).
    ThenFinally(usize),
    CatchFinally(usize),
    ValueThunk(Mv),
    Thrower(Mv),
    /// Await's onFulfilled and onRejected closures for an async call.
    AwaitFul(usize),
    AwaitRej(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Fulfill,
    Reject,
}

/// A PromiseReaction record; `cap` is the derived promise's resolving
/// functions (none for Await).
#[derive(Clone, Debug)]
struct Reaction {
    cap: Option<Resolver>,
    kind: Kind,
    handler: Callback,
}

#[derive(Debug)]
enum Job {
    /// NewPromiseReactionJob (§27.2.2.1).
    Reaction(Reaction, Mv),
    /// NewPromiseResolveThenableJob (§27.2.2.2).
    Thenable(usize, Mv),
}

struct AsyncCall {
    def: usize,
    /// The step an await suspended at.
    at: usize,
    cap: Resolver,
}

/// Too many jobs: the program isn't compared.
struct TooLong;

struct Model<'a> {
    p: &'a Program,
    promises: Vec<PromiseM>,
    flags: Vec<bool>,
    jobs: VecDeque<Job>,
    /// The `p<i>` variables (`None` until assigned).
    slots: Vec<Option<Mv>>,
    /// The `d<k>` variables.
    defs: Vec<Option<Resolver>>,
    calls: Vec<AsyncCall>,
    out: Vec<String>,
}

type Res = Result<Mv, Mv>;

impl<'a> Model<'a> {
    fn new(p: &'a Program) -> Self {
        Model {
            p,
            promises: Vec::new(),
            flags: Vec::new(),
            jobs: VecDeque::new(),
            slots: vec![None; p.slots],
            defs: vec![None; p.deferreds],
            calls: Vec::new(),
            out: Vec::new(),
        }
    }

    fn print(&mut self, s: String) {
        self.out.push(s);
    }

    fn eval(&self, v: &Val) -> Mv {
        match v {
            Val::Num(n) => Mv::Num(*n),
            Val::Undef => Mv::Undef,
            Val::Slot(k) => self.slots[self.p.slot(*k)].clone().unwrap_or(Mv::Undef),
            Val::Thenable(t) => Mv::Thenable(*t),
        }
    }

    fn new_promise(&mut self) -> usize {
        self.promises.push(PromiseM {
            state: State::Pending,
            fulfill: Vec::new(),
            reject: Vec::new(),
        });
        self.promises.len() - 1
    }

    /// CreateResolvingFunctions (§27.2.1.3): a fresh alreadyResolved.
    fn resolver(&mut self, promise: usize) -> Resolver {
        self.flags.push(false);
        Resolver {
            promise,
            flag: self.flags.len() - 1,
        }
    }

    /// A promise with its resolving functions (NewPromiseCapability for
    /// %Promise%, §27.2.1.5).
    fn capability(&mut self) -> Resolver {
        let p = self.new_promise();
        self.resolver(p)
    }

    /// Promise Resolve Functions (§27.2.1.3.2).
    fn resolve(&mut self, r: Resolver, x: Mv) {
        // Steps 5-6: alreadyResolved.
        if self.flags[r.flag] {
            return;
        }
        self.flags[r.flag] = true;
        match x {
            // Step 7: SameValue(resolution, promise) is a TypeError.
            Mv::Promise(q) if q == r.promise => self.reject_promise(r.promise, Mv::TypeError),
            // Steps 9-15: an object whose `then` is callable (every
            // promise; every thenable literal) goes through a job.
            Mv::Promise(_) | Mv::Thenable(_) => self.jobs.push_back(Job::Thenable(r.promise, x)),
            // Step 8: not an object.
            _ => self.fulfill_promise(r.promise, x),
        }
    }

    /// Promise Reject Functions (§27.2.1.3.1).
    fn reject(&mut self, r: Resolver, e: Mv) {
        if self.flags[r.flag] {
            return;
        }
        self.flags[r.flag] = true;
        self.reject_promise(r.promise, e);
    }

    /// FulfillPromise (§27.2.1.4).
    fn fulfill_promise(&mut self, p: usize, v: Mv) {
        let pm = &mut self.promises[p];
        let reactions = std::mem::take(&mut pm.fulfill);
        pm.reject.clear();
        pm.state = State::Fulfilled(v.clone());
        self.trigger(reactions, v);
    }

    /// RejectPromise (§27.2.1.7).
    fn reject_promise(&mut self, p: usize, e: Mv) {
        let pm = &mut self.promises[p];
        let reactions = std::mem::take(&mut pm.reject);
        pm.fulfill.clear();
        pm.state = State::Rejected(e.clone());
        self.trigger(reactions, e);
    }

    /// TriggerPromiseReactions (§27.2.1.8), in list order.
    fn trigger(&mut self, reactions: Vec<Reaction>, arg: Mv) {
        for r in reactions {
            self.jobs.push_back(Job::Reaction(r, arg.clone()));
        }
    }

    /// PerformPromiseThen (§27.2.5.4.1).
    fn perform_then(&mut self, p: usize, on_f: Callback, on_r: Callback, cap: Option<Resolver>) {
        let f = Reaction {
            cap,
            kind: Kind::Fulfill,
            handler: on_f,
        };
        let r = Reaction {
            cap,
            kind: Kind::Reject,
            handler: on_r,
        };
        match self.promises[p].state.clone() {
            State::Pending => {
                self.promises[p].fulfill.push(f);
                self.promises[p].reject.push(r);
            }
            State::Fulfilled(v) => self.jobs.push_back(Job::Reaction(f, v)),
            State::Rejected(e) => self.jobs.push_back(Job::Reaction(r, e)),
        }
    }

    /// `Promise.prototype.then` (§27.2.5.4): a derived promise.
    fn then(&mut self, p: usize, on_f: Callback, on_r: Callback) -> usize {
        let cap = self.capability();
        self.perform_then(p, on_f, on_r, Some(cap));
        cap.promise
    }

    /// PromiseResolve(%Promise%, x) (§27.2.4.7.1): a promise is itself
    /// (its `constructor` is %Promise%).
    fn promise_resolve(&mut self, x: Mv) -> usize {
        if let Mv::Promise(q) = x {
            return q;
        }
        let cap = self.capability();
        self.resolve(cap, x);
        cap.promise
    }

    fn action(&mut self, a: &Action) -> Res {
        let (k, v, rej) = match a {
            Action::Resolve(k, v) => (k, v, false),
            Action::Reject(k, v) => (k, v, true),
        };
        // `dK` is evaluated, and `.resolve` read from it, first.
        let Some(r) = self.defs[self.p.deferred(*k)] else {
            return Err(Mv::TypeError);
        };
        let x = self.eval(v);
        if rej {
            self.reject(r, x);
        } else {
            self.resolve(r, x);
        }
        Ok(Mv::Undef)
    }

    fn end(&mut self, e: &End) -> Res {
        match e {
            End::Fall => Ok(Mv::Undef),
            End::Return(v) => Ok(self.eval(v)),
            End::Throw(v) => Err(self.eval(v)),
        }
    }

    fn user(&mut self, h: usize, arg: Mv) -> Res {
        self.print(format!("H{h} {}", arg.show()));
        let p = self.p;
        let def = &p.handlers[h];
        for a in &def.actions {
            self.action(a)?;
        }
        self.end(&def.end)
    }

    fn call(&mut self, cb: &Callback, arg: Mv) -> Res {
        match cb {
            Callback::Empty => unreachable!("empty handlers are not called"),
            Callback::User(h) => self.user(*h, arg),
            Callback::Resolve(r) => {
                self.resolve(*r, arg);
                Ok(Mv::Undef)
            }
            Callback::Reject(r) => {
                self.reject(*r, arg);
                Ok(Mv::Undef)
            }
            // Then Finally Functions: result = ? Call(onFinally);
            // p = ? PromiseResolve(C, result); return ? Invoke(p, "then",
            // « valueThunk »).
            Callback::ThenFinally(h) => {
                let result = self.user(*h, Mv::Undef)?;
                let q = self.promise_resolve(result);
                Ok(Mv::Promise(self.then(
                    q,
                    Callback::ValueThunk(arg),
                    Callback::Empty,
                )))
            }
            // Catch Finally Functions: the same with a thrower.
            Callback::CatchFinally(h) => {
                let result = self.user(*h, Mv::Undef)?;
                let q = self.promise_resolve(result);
                Ok(Mv::Promise(self.then(
                    q,
                    Callback::Thrower(arg),
                    Callback::Empty,
                )))
            }
            Callback::ValueThunk(v) => Ok(v.clone()),
            Callback::Thrower(e) => Err(e.clone()),
            Callback::AwaitFul(c) => {
                self.resume(*c, Ok(arg));
                Ok(Mv::Undef)
            }
            Callback::AwaitRej(c) => {
                self.resume(*c, Err(arg));
                Ok(Mv::Undef)
            }
        }
    }

    /// The thenable literal's `then(res, rej)`.
    fn thenable(&mut self, t: usize, r: Resolver) -> Res {
        self.print(format!("N{t}"));
        let p = self.p;
        let (outcome,) = &p.thenables[t];
        match outcome {
            Outcome::Res(a) => {
                let x = self.eval(a);
                self.resolve(r, x);
            }
            Outcome::Rej(a) => {
                let x = self.eval(a);
                self.reject(r, x);
            }
            Outcome::Throw(a) => return Err(self.eval(a)),
            Outcome::ResThenRej(a, b) => {
                let x = self.eval(a);
                self.resolve(r, x);
                let y = self.eval(b);
                self.reject(r, y);
            }
            Outcome::ResThenThrow(a, b) => {
                let x = self.eval(a);
                self.resolve(r, x);
                return Err(self.eval(b));
            }
            Outcome::Nothing => {}
        }
        Ok(Mv::Undef)
    }

    fn run_job(&mut self, job: Job) {
        match job {
            // NewPromiseReactionJob: steps 1.a-1.h.
            Job::Reaction(reaction, arg) => {
                let result = match (&reaction.handler, reaction.kind) {
                    (Callback::Empty, Kind::Fulfill) => Ok(arg),
                    (Callback::Empty, Kind::Reject) => Err(arg),
                    (cb, _) => {
                        let cb = cb.clone();
                        self.call(&cb, arg)
                    }
                };
                if let Some(cap) = reaction.cap {
                    match result {
                        Ok(v) => self.resolve(cap, v),
                        Err(e) => self.reject(cap, e),
                    }
                }
            }
            // NewPromiseResolveThenableJob: fresh resolving functions;
            // Call(then, thenable, « resolve, reject »); an abrupt
            // completion calls reject.
            Job::Thenable(target, thenable) => {
                let r = self.resolver(target);
                let result = match thenable {
                    Mv::Promise(q) => {
                        self.then(q, Callback::Resolve(r), Callback::Reject(r));
                        Ok(Mv::Undef)
                    }
                    Mv::Thenable(t) => self.thenable(t, r),
                    _ => unreachable!("only objects with then get a job"),
                };
                if let Err(e) = result {
                    self.reject(r, e);
                }
            }
        }
    }

    /// Runs async call `c` from step `from` until an await suspends it or
    /// the body ends.
    fn run_async(&mut self, c: usize, from: usize) {
        let p = self.p;
        let k = self.calls[c].def;
        let def = &p.asyncs[k];
        for (n, step) in def.steps.iter().enumerate().skip(from) {
            match step {
                Step::Print => self.print(format!("A{k}.{n}")),
                Step::Act(a) => {
                    if let Err(e) = self.action(a) {
                        return self.async_threw(c, e);
                    }
                }
                // Await (§27.7.5.3): PromiseResolve, then
                // PerformPromiseThen with no capability.
                Step::Await(v) => {
                    let x = self.eval(v);
                    let q = self.promise_resolve(x);
                    self.perform_then(q, Callback::AwaitFul(c), Callback::AwaitRej(c), None);
                    self.calls[c].at = n;
                    return;
                }
            }
        }
        self.async_end(c);
    }

    fn resume(&mut self, c: usize, input: Res) {
        let k = self.calls[c].def;
        let at = self.calls[c].at;
        match input {
            Ok(v) => {
                self.print(format!("A{k}.{at} {}", v.show()));
                self.run_async(c, at + 1);
            }
            Err(e) => self.async_threw(c, e),
        }
    }

    /// A throw inside the body: the `catch` if there is one, else the
    /// async function's promise rejects.
    fn async_threw(&mut self, c: usize, e: Mv) {
        let k = self.calls[c].def;
        if self.p.asyncs[k].wrapped {
            self.print(format!("A{k} caught {}", e.show()));
            self.async_end(c);
        } else {
            let cap = self.calls[c].cap;
            self.reject(cap, e);
        }
    }

    /// AsyncBlockStart's last steps: the return value resolves the
    /// promise (through a job if it is a thenable); a throw rejects it.
    fn async_end(&mut self, c: usize) {
        let k = self.calls[c].def;
        let cap = self.calls[c].cap;
        let p = self.p;
        match self.end(&p.asyncs[k].end) {
            Ok(v) => self.resolve(cap, v),
            Err(e) => self.reject(cap, e),
        }
    }

    fn run(mut self) -> Result<Vec<String>, TooLong> {
        let p = self.p;
        for s in &p.stmts {
            match s {
                Stmt::Make(i, m) => {
                    let v = match m {
                        Make::Deferred(k) => {
                            let cap = self.capability();
                            self.defs[*k] = Some(cap);
                            cap.promise
                        }
                        Make::Then(j, f, r) => {
                            let Some(Mv::Promise(q)) = self.slots[*j] else {
                                unreachable!("receivers are earlier slots")
                            };
                            let f = f.map_or(Callback::Empty, Callback::User);
                            let r = r.map_or(Callback::Empty, Callback::User);
                            self.then(q, f, r)
                        }
                        Make::Catch(j, h) => {
                            let Some(Mv::Promise(q)) = self.slots[*j] else {
                                unreachable!("receivers are earlier slots")
                            };
                            let h = h.map_or(Callback::Empty, Callback::User);
                            self.then(q, Callback::Empty, h)
                        }
                        Make::Finally(j, h) => {
                            let Some(Mv::Promise(q)) = self.slots[*j] else {
                                unreachable!("receivers are earlier slots")
                            };
                            match h {
                                // onFinally not callable: then(onFinally,
                                // onFinally).
                                None => self.then(q, Callback::Empty, Callback::Empty),
                                Some(h) => self.then(
                                    q,
                                    Callback::ThenFinally(*h),
                                    Callback::CatchFinally(*h),
                                ),
                            }
                        }
                        Make::Resolve(v) => {
                            let x = self.eval(v);
                            self.promise_resolve(x)
                        }
                        Make::Reject(v) => {
                            let x = self.eval(v);
                            let cap = self.capability();
                            self.reject(cap, x);
                            cap.promise
                        }
                        Make::Async(k) => {
                            let cap = self.capability();
                            self.calls.push(AsyncCall {
                                def: *k,
                                at: 0,
                                cap,
                            });
                            self.print(format!("A{k} start"));
                            self.run_async(self.calls.len() - 1, 0);
                            cap.promise
                        }
                    };
                    self.slots[*i] = Some(Mv::Promise(v));
                }
                Stmt::Act(a) => {
                    let r = self.action(a);
                    assert!(r.is_ok(), "top-level actions use assigned deferreds");
                }
                Stmt::Print(n) => self.print(format!("S{n}")),
            }
        }
        let mut budget = 20_000;
        while let Some(job) = self.jobs.pop_front() {
            budget -= 1;
            if budget == 0 {
                return Err(TooLong);
            }
            self.run_job(job);
        }
        Ok(self.out)
    }
}

// ---------------------------------------------------------------------
// Running FerroJS
// ---------------------------------------------------------------------

/// The running engine's interrupt flag and start time.
type Watched = Mutex<Option<(Arc<AtomicBool>, Instant)>>;

fn watchdog() -> &'static Watched {
    static W: OnceLock<Watched> = OnceLock::new();
    W.get_or_init(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_millis(10));
            if let Some((flag, start)) = &*watchdog().lock().unwrap() {
                if start.elapsed() > Duration::from_millis(200) {
                    flag.store(true, Ordering::Relaxed);
                }
            }
        });
        Mutex::new(None)
    })
}

/// FerroJS's printed lines, or `None` for a run that isn't compared.
fn run(source: &str) -> Option<Vec<String>> {
    let mut engine = Engine::with_options(Options {
        heap_size: 32 * 256 * 1024,
        stack_slots: 1 << 12,
        gc_stress: false,
    })
    .expect("engine");
    let printed = Rc::new(RefCell::new(Vec::new()));
    let sink = printed.clone();
    engine
        .register("print", move |args| {
            let line = args.first().map(JsValue::to_string).unwrap_or_default();
            sink.borrow_mut().push(line);
            Ok(JsValue::Undefined)
        })
        .expect("print");
    *watchdog().lock().unwrap() = Some((engine.interrupt_handle(), Instant::now()));
    let result = engine.run(source);
    *watchdog().lock().unwrap() = None;
    match result {
        Ok(()) => {}
        Err(Error::Terminated | Error::OutOfMemory) => return None,
        Err(Error::Unsupported(what)) => {
            assert!(
                !what.starts_with("internal error"),
                "compiler output failed verification: {what}\n{source}"
            );
            return None;
        }
        Err(e) => panic!("the program must run to completion: {e}\n{source}"),
    }
    let lines = printed.borrow().clone();
    Some(lines)
}

/// FNV-1a of the input, for file names.
fn hash(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fuzz_target!(|data: &[u8]| {
    let program = Gen {
        r: Src { data, pos: 0 },
        p: Program::default(),
    }
    .program();
    let source = Emit {
        p: &program,
        out: String::new(),
    }
    .program();
    let Ok(expected) = Model::new(&program).run() else {
        return;
    };
    if let Some(dir) = std::env::var_os("PROMISE_ORDER_DIR") {
        let base = std::path::Path::new(&dir).join(format!("{:016x}", hash(data)));
        let _ = std::fs::write(base.with_extension("js"), &source);
        let lines: String = expected.iter().map(|l| format!("{l}\n")).collect();
        let _ = std::fs::write(base.with_extension("expected"), lines);
    }
    let Some(actual) = run(&source) else {
        return;
    };
    if std::env::var_os("PROMISE_ORDER_DUMP").is_some() {
        eprintln!("---\n{source}model: {expected:?}\nferrojs: {actual:?}");
    }
    assert!(
        actual == expected,
        "promise job order differs from the spec model\n{source}\nmodel:\n  {}\nferrojs:\n  {}",
        expected.join("\n  "),
        actual.join("\n  ")
    );
});
