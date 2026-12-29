//! `Array.prototype`'s callback methods (ECMA-262 §23.1.3, task 1.13g,
//! D-081) run through the whole engine and checked against a model that
//! takes the spec's steps one index at a time (side task
//! `side-callback-fuzz`).
//!
//! The engine doesn't step one index at a time: `next_present` jumps to
//! the next index some object on the prototype chain has, so a sparse
//! array of length 2^32 − 1 or an array-like of length 2^53 − 1 costs only
//! its present elements. The model here keeps the receiver and its
//! prototype as two sorted maps and asks "is index k present?" exactly as
//! HasProperty does, so any index the shortcut skips wrongly, or visits
//! twice, shows up as a different call sequence.
//!
//! The fuzzer picks:
//!
//! - the method: `every`, `filter`, `find`, `findIndex`, `findLast`,
//!   `findLastIndex`, `forEach`, `map`, `reduce`, `reduceRight`, `some`;
//! - the receiver: an array whose prototype is an ordinary object that
//!   inherits from `Array.prototype`, or an array-like ordinary object;
//!   own and prototype elements at small indices, at the edge of the
//!   array-index range (2^32 − 2, 2^32 − 1, 2^32) and near 2^53, with
//!   explicit `undefined` values next to holes;
//! - the length: for an array, its elements' extent or an explicit
//!   (truncating or growing) `length`; for an array-like, a `length`
//!   whose ToLength (§7.1.20) is interesting: negative, fractional, NaN,
//!   a string, `Infinity`, 2^32, above 2^53, or absent;
//! - what each callback call does before it returns: set, delete or
//!   inherit elements (in range, behind the cursor, ahead of it, past the
//!   length that was read), change the array's `length`, or throw;
//! - what each call returns (truthy, falsy, `undefined`);
//! - `reduce`'s initial value (absent, a number, or an explicit
//!   `undefined`, which counts as present), and sometimes a callback that
//!   isn't callable.
//!
//! The model checks every call's arguments (value, index, the receiver
//! as third argument, `this`, the accumulator) in order, the result
//! (including the holes and length of `map`'s result, and `map`'s
//! RangeError for an array-like longer than 2^32 − 1 before any call),
//! the TypeErrors for a non-callable callback and for `reduce` of nothing
//! without an initial value, and that a throw from the callback ends the
//! method.
//!
//! The engine is reused from one input to the next: the script runs in a
//! function and leaves no globals. Running out of heap ends the input
//! (and the engine); any other failure is a bug.
#![no_main]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::rc::Rc;

use arbitrary::Arbitrary;
use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

/// 2^32 − 1: the largest array length, and the first index that isn't an
/// array index.
const MAX_ARRAY_LEN: u64 = (1 << 32) - 1;
/// 2^53 − 1: the largest ToLength result.
const MAX_LEN: u64 = (1 << 53) - 1;
/// The `find` family calls the predicate for every index; longer lengths
/// are skipped.
const MAX_FIND_LEN: u64 = 48;
/// Inputs whose model makes more calls than this are skipped.
const MAX_CALLS: usize = 64;

const METHODS: [&str; 11] = [
    "every",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "forEach",
    "map",
    "reduce",
    "reduceRight",
    "some",
];

/// Indices for elements and for the callbacks' writes.
const INDICES: [u64; 20] = [
    0,
    1,
    2,
    3,
    4,
    5,
    6,
    7,
    9,
    12,
    31,
    MAX_ARRAY_LEN - 2,
    MAX_ARRAY_LEN - 1, // the largest array index
    MAX_ARRAY_LEN,     // not an array index
    MAX_ARRAY_LEN + 1,
    MAX_LEN - 2,
    MAX_LEN - 1, // the largest index below a ToLength length
    MAX_LEN,
    MAX_LEN + 1, // 2^53: a canonical numeric name no length reaches
    3,
];

/// Array-like `length` values: JavaScript source and ToLength. `None` is
/// no `length` property at all.
const LIKE_LENGTHS: [(Option<&str>, u64); 20] = [
    (Some("0"), 0),
    (Some("1"), 1),
    (Some("3"), 3),
    (Some("5"), 5),
    (Some("8"), 8),
    (Some("13"), 13),
    (Some("32"), 32),
    (Some("-1"), 0),
    (Some("-0"), 0),
    (Some("2.75"), 2),
    (Some("NaN"), 0),
    (Some("'4'"), 4),
    (Some("' 6 '"), 6),
    (Some("true"), 1),
    (Some("null"), 0),
    (None, 0),
    (Some("Infinity"), MAX_LEN),
    (Some("4294967296"), MAX_ARRAY_LEN + 1),
    (Some("4294967295"), MAX_ARRAY_LEN),
    (Some("9007199254740993"), MAX_LEN),
];

/// Explicit array lengths (`None` keeps the elements' extent).
const ARRAY_LENGTHS: [Option<u64>; 12] = [
    None,
    None,
    None,
    Some(0),
    Some(1),
    Some(2),
    Some(4),
    Some(6),
    Some(10),
    Some(33),
    Some(MAX_ARRAY_LEN - 1),
    Some(MAX_ARRAY_LEN),
];

/// `length` values the callbacks write to an array.
const SET_LENGTHS: [u64; 8] = [0, 1, 2, 3, 5, 8, 40, MAX_ARRAY_LEN];

#[derive(Arbitrary, Debug, Clone, Copy)]
enum Op {
    /// `O[i] = v`
    Set(u8, i8),
    /// `delete O[i]`
    Delete(u8),
    /// `P[i] = v`
    SetProto(u8, i8),
    /// `delete P[i]`
    DeleteProto(u8),
    /// `O.length = n`
    Length(u8),
    /// `throw 'stop'`
    Throw,
}

#[derive(Arbitrary, Debug)]
struct Action {
    /// The call (counted from 0) that does it.
    at: u8,
    op: Op,
}

#[derive(Arbitrary, Debug)]
struct Input {
    method: u8,
    /// Odd: an array-like receiver; even: an array.
    like: u8,
    length: u8,
    own: Vec<(u8, i8)>,
    proto: Vec<(u8, i8)>,
    actions: Vec<Action>,
    returns: Vec<i8>,
    /// `reduce`'s initial value.
    init: Option<i8>,
    /// 0xff: the callback is `{}`.
    callable: u8,
}

/// A value the host sees.
#[derive(Clone, Debug, PartialEq)]
enum V {
    U,
    N(f64),
    B(bool),
    S(String),
}

impl V {
    fn truthy(&self) -> bool {
        match self {
            V::U => false,
            V::N(x) => *x != 0.0 && !x.is_nan(),
            V::B(b) => *b,
            V::S(s) => !s.is_empty(),
        }
    }
}

/// `i8::MIN` stands for `undefined`.
fn value(v: i8) -> V {
    if v == i8::MIN {
        V::U
    } else {
        V::N(f64::from(v))
    }
}

fn value_source(v: i8) -> String {
    if v == i8::MIN {
        "undefined".into()
    } else {
        v.to_string()
    }
}

fn index(sel: u8) -> u64 {
    INDICES[usize::from(sel) % INDICES.len()]
}

fn n(x: u64) -> V {
    V::N(x as f64)
}

/// The receiver and its prototype, as the spec sees them: every property
/// is a writable, enumerable, configurable data property.
struct World {
    array: bool,
    own: BTreeMap<u64, V>,
    proto: BTreeMap<u64, V>,
    /// An array's `length`.
    len: u64,
}

impl World {
    fn get(&self, k: u64) -> V {
        self.own
            .get(&k)
            .or_else(|| self.proto.get(&k))
            .cloned()
            .unwrap_or(V::U)
    }

    /// `O[k] = v` (OrdinarySet, then the array's \[\[DefineOwnProperty\]\]).
    fn set(&mut self, k: u64, v: V) {
        self.own.insert(k, v);
        if self.array && k < MAX_ARRAY_LEN && k >= self.len {
            self.len = k + 1;
        }
    }

    /// `O.length = n` on an array (ArraySetLength): every element is
    /// configurable, so all at `n` or above go.
    fn set_length(&mut self, len: u64) {
        let gone: Vec<u64> = self
            .own
            .range(len..MAX_ARRAY_LEN)
            .map(|(k, _)| *k)
            .collect();
        for k in gone {
            self.own.remove(&k);
        }
        self.len = len;
    }
}

/// A thrown value: the callback's string, or an error's name.
struct Thrown(String);

/// The model of one input.
struct Model<'a> {
    input: &'a Input,
    method: &'static str,
    world: World,
    events: Vec<Vec<V>>,
    calls: usize,
}

impl Model<'_> {
    /// One callback call: what it logs, what it does, what it returns.
    fn call(&mut self, a: V, b: V, c: V, d: V) -> Result<V, Thrown> {
        let i = self.calls;
        self.calls += 1;
        self.events
            .push(vec![V::S("c".into()), n(i as u64), a, b, c, d]);
        for act in &self.input.actions {
            if usize::from(act.at) != i {
                continue;
            }
            match act.op {
                Op::Set(k, v) => self.world.set(index(k), value(v)),
                Op::Delete(k) => {
                    self.world.own.remove(&index(k));
                }
                Op::SetProto(k, v) => {
                    self.world.proto.insert(index(k), value(v));
                }
                Op::DeleteProto(k) => {
                    self.world.proto.remove(&index(k));
                }
                Op::Length(l) => {
                    let l = SET_LENGTHS[usize::from(l) % SET_LENGTHS.len()];
                    if self.world.array {
                        self.world.set_length(l);
                    }
                    // An array-like's `length` was read before the first
                    // call; writing it changes nothing the method sees.
                }
                Op::Throw => return Err(Thrown("stop".into())),
            }
        }
        Ok(self.input.returns.get(i).map_or(V::U, |&r| value(r)))
    }

    /// A call from a method that takes `thisArg`: logs the value, the
    /// index, whether the third argument is the receiver and whether
    /// `this` is `thisArg`.
    fn call_k(&mut self, k: u64) -> Result<V, Thrown> {
        let v = self.world.get(k);
        self.call(v, n(k), V::B(true), V::B(true))
    }

    /// The smallest present index in `k..len`.
    fn next_up(&self, k: u64, len: u64) -> Option<u64> {
        if k >= len {
            return None;
        }
        let a = self.world.own.range(k..len).next().map(|(i, _)| *i);
        let b = self.world.proto.range(k..len).next().map(|(i, _)| *i);
        match (a, b) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// The largest present index at or below `k`.
    fn next_down(&self, k: u64) -> Option<u64> {
        let a = self.world.own.range(..=k).next_back().map(|(i, _)| *i);
        let b = self.world.proto.range(..=k).next_back().map(|(i, _)| *i);
        match (a, b) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    }

    /// Runs the method; `Ok` holds the events that report its result.
    fn run(&mut self, len: u64) -> Result<Vec<Vec<V>>, Thrown> {
        let r = |v: V| vec![vec![V::S("r".into()), v]];
        if self.input.callable == 0xff {
            return Err(Thrown("E:TypeError".into()));
        }
        match self.method {
            "every" | "some" | "forEach" => {
                // Steps: for k in 0..len, if HasProperty, Get and call.
                let mut k = 0;
                while let Some(p) = self.next_up(k, len) {
                    // Every index in k..p is absent: HasProperty runs no
                    // code, so taking those steps changes nothing.
                    let t = self.call_k(p)?.truthy();
                    match self.method {
                        "every" if !t => return Ok(r(V::B(false))),
                        "some" if t => return Ok(r(V::B(true))),
                        _ => {}
                    }
                    k = p + 1;
                }
                Ok(r(match self.method {
                    "every" => V::B(true),
                    "some" => V::B(false),
                    _ => V::U,
                }))
            }
            "filter" => {
                let mut kept = Vec::new();
                let mut k = 0;
                while let Some(p) = self.next_up(k, len) {
                    let v = self.world.get(p);
                    if self.call_k(p)?.truthy() {
                        kept.push(v);
                    }
                    k = p + 1;
                }
                let mut out = vec![vec![V::S("r".into()), V::B(true), n(kept.len() as u64)]];
                for (i, v) in kept.into_iter().enumerate() {
                    out.push(vec![V::S("k".into()), n(i as u64), v]);
                }
                Ok(out)
            }
            "map" => {
                // ArraySpeciesCreate: an array receiver's `constructor` is
                // inherited from Array.prototype, so both cases are
                // ArrayCreate(len), which throws above 2^32 − 1.
                if len > MAX_ARRAY_LEN {
                    return Err(Thrown("E:RangeError".into()));
                }
                let mut a = BTreeMap::new();
                let mut k = 0;
                while let Some(p) = self.next_up(k, len) {
                    let m = self.call_k(p)?;
                    a.insert(p, m);
                    k = p + 1;
                }
                let mut out = vec![vec![V::S("r".into()), V::B(true), n(len)]];
                for (i, v) in a {
                    out.push(vec![V::S("k".into()), n(i), v]);
                }
                Ok(out)
            }
            "find" | "findIndex" | "findLast" | "findLastIndex" => {
                let last = self.method.starts_with("findLast");
                let want_index = self.method.ends_with("Index");
                for step in 0..len {
                    let k = if last { len - 1 - step } else { step };
                    let v = self.world.get(k);
                    if self.call_k(k)?.truthy() {
                        return Ok(r(if want_index { n(k) } else { v }));
                    }
                }
                Ok(r(if want_index { V::N(-1.0) } else { V::U }))
            }
            "reduce" => {
                let mut k = 0;
                let mut acc = match self.input.init {
                    Some(v) => value(v),
                    None => {
                        let Some(p) = self.next_up(0, len) else {
                            return Err(Thrown("E:TypeError".into()));
                        };
                        k = p + 1;
                        self.world.get(p)
                    }
                };
                while let Some(p) = self.next_up(k, len) {
                    let v = self.world.get(p);
                    acc = self.call(acc, v, n(p), V::B(true))?;
                    k = p + 1;
                }
                Ok(r(acc))
            }
            "reduceRight" => {
                // `k` is one past the next index to look at.
                let mut k = len;
                let mut acc = match self.input.init {
                    Some(v) => value(v),
                    None => {
                        let Some(p) = (if len == 0 {
                            None
                        } else {
                            self.next_down(len - 1)
                        }) else {
                            return Err(Thrown("E:TypeError".into()));
                        };
                        k = p;
                        self.world.get(p)
                    }
                };
                while k > 0 {
                    let Some(p) = self.next_down(k - 1) else {
                        break;
                    };
                    let v = self.world.get(p);
                    acc = self.call(acc, v, n(p), V::B(true))?;
                    k = p;
                }
                Ok(r(acc))
            }
            _ => unreachable!(),
        }
    }
}

/// The script for an input, and the length the method reads.
fn script(input: &Input, method: &str, like: bool) -> (String, World, u64) {
    let mut s = String::from("(function () {\n'use strict';\nvar n = 0, T = {};\n");
    let rets: Vec<String> = input.returns.iter().map(|&r| value_source(r)).collect();
    let _ = writeln!(s, "var R = [{}];", rets.join(", "));
    s.push_str(if like {
        "var P = {};\n"
    } else {
        "var P = Object.create(Array.prototype);\n"
    });
    let mut world = World {
        array: !like,
        own: BTreeMap::new(),
        proto: BTreeMap::new(),
        len: 0,
    };
    for &(k, v) in &input.proto {
        let k = index(k);
        let _ = writeln!(s, "P[{k}] = {};", value_source(v));
        world.proto.insert(k, value(v));
    }
    let len = if like {
        s.push_str("var O = Object.create(P);\n");
        let (src, l) = LIKE_LENGTHS[usize::from(input.length) % LIKE_LENGTHS.len()];
        if let Some(src) = src {
            let _ = writeln!(s, "O.length = {src};");
        }
        for &(k, v) in &input.own {
            let k = index(k);
            let _ = writeln!(s, "O[{k}] = {};", value_source(v));
            world.set(k, value(v));
        }
        l
    } else {
        s.push_str("var O = [];\n");
        for &(k, v) in &input.own {
            let k = index(k);
            let _ = writeln!(s, "O[{k}] = {};", value_source(v));
            world.set(k, value(v));
        }
        if let Some(l) = ARRAY_LENGTHS[usize::from(input.length) % ARRAY_LENGTHS.len()] {
            let _ = writeln!(s, "O.length = {l};");
            world.set_length(l);
        }
        s.push_str("Object.setPrototypeOf(O, P);\n");
        world.len
    };

    let reduce = method.starts_with("reduce");
    s.push_str("function cb(a, b, c, d) {\nvar i = n++;\n");
    if reduce {
        s.push_str("ev('c', i, a, b, c, d === O);\n");
    } else {
        s.push_str("ev('c', i, a, b, c === O, this === T);\n");
    }
    for act in &input.actions {
        let body = match act.op {
            Op::Set(k, v) => format!("O[{}] = {};", index(k), value_source(v)),
            Op::Delete(k) => format!("delete O[{}];", index(k)),
            Op::SetProto(k, v) => format!("P[{}] = {};", index(k), value_source(v)),
            Op::DeleteProto(k) => format!("delete P[{}];", index(k)),
            Op::Length(l) => format!(
                "O.length = {};",
                SET_LENGTHS[usize::from(l) % SET_LENGTHS.len()]
            ),
            Op::Throw => "throw 'stop';".into(),
        };
        let _ = writeln!(s, "if (i === {}) {{ {body} }}", act.at);
    }
    s.push_str("return R[i];\n}\n");

    let f = if input.callable == 0xff { "{}" } else { "cb" };
    let second = if reduce {
        input
            .init
            .map(|v| format!(", {}", value_source(v)))
            .unwrap_or_default()
    } else {
        ", T".into()
    };
    let _ = writeln!(
        s,
        "try {{\nvar r = Array.prototype.{method}.call(O, {f}{second});"
    );
    if method == "map" || method == "filter" {
        s.push_str(
            "ev('r', Array.isArray(r), r.length);\n\
             var ks = Object.keys(r);\n\
             for (var j = 0; j < ks.length; j++) ev('k', +ks[j], r[ks[j]]);\n",
        );
    } else {
        s.push_str("ev('r', r);\n");
    }
    s.push_str("} catch (e) {\nev('t', typeof e === 'string' ? e : 'E:' + e.name);\n}\n})();\n");
    (s, world, len)
}

type Log = Rc<RefCell<Vec<Vec<V>>>>;

/// An engine whose host function `ev` logs its arguments.
fn new_engine() -> (Engine, Log) {
    let options = Options {
        heap_size: 16 * 256 * 1024,
        stack_slots: 1 << 14,
        gc_stress: false,
    };
    let mut engine = Engine::with_options(options).expect("an engine");
    let log: Log = Rc::default();
    let l = log.clone();
    engine
        .register("ev", move |args| {
            let row = args
                .iter()
                .map(|a| match a {
                    JsValue::Undefined => V::U,
                    JsValue::Number(x) => V::N(*x),
                    JsValue::Bool(b) => V::B(*b),
                    JsValue::String(s) => V::S(s.clone()),
                    other => panic!("ev() got {other:?}"),
                })
                .collect();
            l.borrow_mut().push(row);
            Ok(JsValue::Undefined)
        })
        .expect("ev");
    (engine, log)
}

thread_local! {
    /// The engine every input reuses.
    static SHARED: RefCell<Option<(Engine, Log)>> = const { RefCell::new(None) };
}

fuzz_target!(|input: Input| {
    if input.own.len() > 12
        || input.proto.len() > 8
        || input.actions.len() > 16
        || input.returns.len() > 48
    {
        return;
    }
    let method = METHODS[usize::from(input.method) % METHODS.len()];
    let like = input.like % 2 == 1;
    let (source, world, len) = script(&input, method, like);
    if method.starts_with("find") && len > MAX_FIND_LEN && input.callable != 0xff {
        return;
    }

    let mut model = Model {
        input: &input,
        method,
        world,
        events: Vec::new(),
        calls: 0,
    };
    let tail = match model.run(len) {
        Ok(rows) => rows,
        Err(Thrown(t)) => vec![vec![V::S("t".into()), V::S(t)]],
    };
    if model.calls > MAX_CALLS {
        return;
    }
    let mut expected = std::mem::take(&mut model.events);
    expected.extend(tail);

    let (mut engine, log) = SHARED
        .with(|s| s.borrow_mut().take())
        .unwrap_or_else(new_engine);
    log.borrow_mut().clear();
    match engine.run(&source) {
        Ok(()) => {}
        // A full heap ends the input, and the engine with it.
        Err(Error::OutOfMemory) => return,
        Err(e) => panic!("script failed: {e}\n{source}"),
    }
    let got = log.borrow().clone();
    if got != expected {
        let mut msg = format!("{method} (len {len}) differs from the model\n{source}\n");
        let rows = got.len().max(expected.len());
        for i in 0..rows {
            let g = got.get(i);
            let e = expected.get(i);
            let mark = if g == e { "  " } else { "!!" };
            let _ = writeln!(msg, "{mark} got {g:?}\n   want {e:?}");
        }
        panic!("{msg}");
    }
    SHARED.with(|s| *s.borrow_mut() = Some((engine, log)));
});
