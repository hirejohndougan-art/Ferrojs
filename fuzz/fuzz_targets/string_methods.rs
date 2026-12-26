//! The `String.prototype` methods that need no RegExp (task 1.13e,
//! D-076) against a model written from the spec text (ECMA-262 §22.1.3).
//!
//! The input picks a haystack and a needle from an alphabet chosen for
//! its traps: ASCII, every WhiteSpace and LineTerminator code point
//! (and U+180E, U+200B and U+0085, which are not white space), lone
//! high and low surrogates, a surrogate pair, `ß`, `İ`, `Σ`, U+0000 and
//! U+FFFF. Then a list of method calls, each with arguments from a pool
//! of numbers and non-numbers (negative, fractional, `NaN`, the
//! infinities, `-0`, `undefined`, `null`, `true`, numeric strings, a
//! billion).
//!
//! Every call runs on three receivers that hold the same text and must
//! give the same answer:
//!
//! 1. a flat primitive string (the in-place fast paths of `at`,
//!    `slice`, `indexOf`, ...);
//! 2. a rope of the same units, made by `+` from two halves (D-067), so
//!    the first method call on it has to flatten it;
//! 3. a `String` wrapper object, which takes the general path (ToString
//!    of the this value, then the method on a copy).
//!
//! And for every method but the case mappings, the answer must also be
//! the model's: a string, number, boolean, `undefined`, an array of
//! strings or a thrown error's name. The case mappings depend on the
//! Unicode version, so for them only the three receivers are compared,
//! along with the length of the result against the input's for ASCII.
//!
//! GC stress is on for short inputs, so every allocation the methods
//! make collects first. Running out of heap ends the input; anything
//! else that fails is a bug.
#![no_main]

use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

use arbitrary::Arbitrary;
use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

/// The code units haystacks and needles are made of.
const ALPHABET: [u16; 40] = [
    0x61, 0x62, 0x63, 0x61, 0x62, 0x41, 0x5A, 0x30, // a b c a b A Z 0
    0x20, 0x09, 0x0A, 0x0B, 0x0C, 0x0D, 0xA0, 0xFEFF, // white space
    0x2028, 0x2029, 0x1680, 0x2000, 0x200A, 0x202F, 0x205F, 0x3000, // more
    0x180E, 0x200B, 0x85, // not white space
    0xD83D, 0xDE00, 0xD800, 0xDFFF, // surrogates (D83D DE00 is a pair)
    0xDF, 0x130, 0x3A3, 0x3C3, 0xE9, // ß İ Σ σ é
    0x00, 0xFFFF, 0x2C, 0x78, // NUL, U+FFFF, comma, x
];

/// Longest haystack, needle and call list taken from one input.
const MAX_HAY: usize = 48;
const MAX_NEEDLE: usize = 6;
const MAX_CALLS: usize = 24;

/// The engine's longest string (`MAX_STRING_UNITS`): longer results are
/// a `RangeError`.
const MAX_STRING_UNITS: f64 = (1u64 << 28) as f64;

#[derive(Arbitrary, Debug)]
struct Input {
    hay: Vec<u8>,
    /// Where the rope is cut (modulo the length plus one).
    cut: u8,
    needle: Needle,
    calls: Vec<Call>,
    stress: bool,
}

#[derive(Arbitrary, Debug)]
enum Needle {
    /// A slice of the haystack (start, length), so searches often hit.
    Slice(u8, u8),
    /// Units of its own.
    Own(Vec<u8>),
}

#[derive(Arbitrary, Debug, Clone, Copy)]
struct Call {
    method: u8,
    a: u8,
    b: u8,
}

/// An argument: its source text and the value it is.
#[derive(Clone, Copy, Debug)]
enum Arg {
    Undefined,
    /// A number, or a non-number whose ToNumber is this (`null`, `true`,
    /// a numeric string).
    Num(f64, &'static str),
}

const ARGS: [Arg; 24] = [
    Arg::Undefined,
    Arg::Num(0.0, "0"),
    Arg::Num(1.0, "1"),
    Arg::Num(2.0, "2"),
    Arg::Num(3.0, "3"),
    Arg::Num(5.0, "5"),
    Arg::Num(8.0, "8"),
    Arg::Num(13.0, "13"),
    Arg::Num(40.0, "40"),
    Arg::Num(-1.0, "-1"),
    Arg::Num(-2.0, "-2"),
    Arg::Num(-7.0, "-7"),
    Arg::Num(-100.0, "-100"),
    Arg::Num(1.5, "1.5"),
    Arg::Num(-0.5, "-0.5"),
    Arg::Num(2.9, "2.9"),
    Arg::Num(f64::NAN, "NaN"),
    Arg::Num(f64::INFINITY, "Infinity"),
    Arg::Num(f64::NEG_INFINITY, "-Infinity"),
    Arg::Num(-0.0, "-0"),
    Arg::Num(0.0, "null"),
    Arg::Num(1.0, "true"),
    Arg::Num(4.0, "'4'"),
    Arg::Num(1e9, "1e9"),
];

/// A method call's result, encoded the same way the script encodes it.
#[derive(Debug)]
enum Out {
    Str(Vec<u16>),
    Num(f64),
    Bool(bool),
    Undefined,
    Strs(Vec<Vec<u16>>),
    Throw(&'static str),
}

fn enc_str(o: &mut String, s: &[u16]) {
    o.push('s');
    for u in s {
        write!(o, ".{u}").unwrap();
    }
}

impl Out {
    fn encode(&self) -> String {
        let mut o = String::new();
        match self {
            Out::Str(s) => enc_str(&mut o, s),
            Out::Num(n) if n.is_nan() => o.push_str("nNaN"),
            Out::Num(n) => write!(o, "n{}", *n as i64).unwrap(),
            Out::Bool(b) => o.push(if *b { 'T' } else { 'F' }),
            Out::Undefined => o.push('U'),
            Out::Strs(v) => {
                o.push('[');
                for s in v {
                    enc_str(&mut o, s);
                    o.push(',');
                }
                o.push(']');
            }
            Out::Throw(name) => write!(o, "E{name}").unwrap(),
        }
        o
    }
}

/// The script's half: `enc` writes a result the way [`Out::encode`]
/// does, `run` calls method `k` on three receivers and reports them.
const PRELUDE: &str = "
function enc(v) {
  var o, i;
  if (typeof v === 'string') { o = 's'; for (i = 0; i < v.length; i++) o += '.' + v.charCodeAt(i); return o; }
  if (typeof v === 'number') return v !== v ? 'nNaN' : 'n' + v;
  if (typeof v === 'boolean') return v ? 'T' : 'F';
  if (v === undefined) return 'U';
  if (Array.isArray(v)) { o = '['; for (i = 0; i < v.length; i++) o += enc(v[i]) + ','; return o + ']'; }
  return '?';
}
function one(f, x) { try { return enc(f(x)); } catch (e) { return 'E' + e.name; } }
function mk(a) { return String.fromCharCode.apply(String, a); }
";

/// ToIntegerOrInfinity (§7.1.5).
fn to_int(x: f64) -> f64 {
    if x.is_nan() {
        0.0
    } else {
        x.trunc() + 0.0
    }
}

/// ToIntegerOrInfinity of an argument (`undefined` is `NaN`, so 0).
fn int(a: Arg) -> f64 {
    match a {
        Arg::Undefined => 0.0,
        Arg::Num(x, _) => to_int(x),
    }
}

/// ToNumber of an argument.
fn num(a: Arg) -> f64 {
    match a {
        Arg::Undefined => f64::NAN,
        Arg::Num(x, _) => x,
    }
}

/// ToUint32 (§7.1.7) of a ToNumber result.
fn to_uint32(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    x.trunc().rem_euclid(4_294_967_296.0) as u32
}

/// WhiteSpace or LineTerminator (§12.2, §12.3): the units `trim` drops.
fn is_space(u: u16) -> bool {
    matches!(
        u,
        0x09 | 0x0A | 0x0B | 0x0C | 0x0D | 0x20 | 0xA0 | 0x1680 | 0x2000
            ..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 | 0xFEFF
    )
}

fn is_high(u: u16) -> bool {
    (0xD800..0xDC00).contains(&u)
}

fn is_low(u: u16) -> bool {
    (0xDC00..0xE000).contains(&u)
}

/// The first index `>= from` where `t` occurs in `s`.
fn find(s: &[u16], t: &[u16], from: usize) -> Option<usize> {
    (from..=s.len()).find(|&i| s[i..].starts_with(t))
}

/// A relative index (negative from the end) clamped to `0..=len`.
fn rel(x: f64, len: f64) -> f64 {
    if x < 0.0 {
        (len + x).max(0.0)
    } else {
        x.min(len)
    }
}

/// Method `m` on `s`, with needle `t` and arguments `a`, `b`, as the
/// source text the script calls and the model's answer (`None`: no model,
/// a case mapping).
fn model(m: u8, s: &[u16], t: &[u16], a: Arg, b: Arg) -> (String, Option<Out>) {
    let len = s.len() as f64;
    let (at, bt) = (arg_text(a), arg_text(b));
    let unit = |k: f64| s[k as usize];
    let found = |o: Option<usize>| Out::Num(o.map_or(-1.0, |i| i as f64));
    match m % 27 {
        0 => {
            let k = int(a);
            let k = if k < 0.0 { len + k } else { k };
            let r = if k < 0.0 || k >= len {
                Out::Undefined
            } else {
                Out::Str(vec![unit(k)])
            };
            (format!("x.at({at})"), Some(r))
        }
        1 => {
            let k = int(a);
            let r = Out::Str(if k < 0.0 || k >= len {
                vec![]
            } else {
                vec![unit(k)]
            });
            (format!("x.charAt({at})"), Some(r))
        }
        2 => {
            let k = int(a);
            let r = Out::Num(if k < 0.0 || k >= len {
                f64::NAN
            } else {
                f64::from(unit(k))
            });
            (format!("x.charCodeAt({at})"), Some(r))
        }
        3 => {
            let k = int(a);
            let r = if k < 0.0 || k >= len {
                Out::Undefined
            } else {
                let (hi, i) = (unit(k), k as usize);
                let cp = match s.get(i + 1) {
                    Some(&lo) if is_high(hi) && is_low(lo) => {
                        0x10000 + ((u32::from(hi) - 0xD800) << 10) + (u32::from(lo) - 0xDC00)
                    }
                    _ => u32::from(hi),
                };
                Out::Num(f64::from(cp))
            };
            (format!("x.codePointAt({at})"), Some(r))
        }
        4 => {
            // indexOf(t, a): from ToIntegerOrInfinity(a) clamped.
            let pos = int(a).clamp(0.0, len) as usize;
            (format!("x.indexOf(t, {at})"), Some(found(find(s, t, pos))))
        }
        5 => {
            // lastIndexOf(t, a): NaN position means +Infinity.
            let n = num(a);
            let pos = if n.is_nan() { f64::INFINITY } else { to_int(n) };
            let start = pos.clamp(0.0, len) as usize;
            let r = (0..=start)
                .rev()
                .find(|&i| i + t.len() <= s.len() && s[i..].starts_with(t));
            (format!("x.lastIndexOf(t, {at})"), Some(found(r)))
        }
        6 => {
            let pos = int(a).clamp(0.0, len) as usize;
            let r = Out::Bool(find(s, t, pos).is_some());
            (format!("x.includes(t, {at})"), Some(r))
        }
        7 => {
            let start = int(a).clamp(0.0, len) as usize;
            let r = Out::Bool(s[start..].starts_with(t));
            (format!("x.startsWith(t, {at})"), Some(r))
        }
        8 => {
            let end = match a {
                Arg::Undefined => s.len(),
                _ => int(a).clamp(0.0, len) as usize,
            };
            let r = Out::Bool(s[..end].ends_with(t));
            (format!("x.endsWith(t, {at})"), Some(r))
        }
        9 => {
            let from = rel(int(a), len);
            let to = match b {
                Arg::Undefined => len,
                _ => rel(int(b), len),
            };
            let r = if from >= to {
                vec![]
            } else {
                s[from as usize..to as usize].to_vec()
            };
            (format!("x.slice({at}, {bt})"), Some(Out::Str(r)))
        }
        10 => {
            let from = int(a).clamp(0.0, len);
            let to = match b {
                Arg::Undefined => len,
                _ => int(b).clamp(0.0, len),
            };
            let (lo, hi) = (from.min(to) as usize, from.max(to) as usize);
            (
                format!("x.substring({at}, {bt})"),
                Some(Out::Str(s[lo..hi].to_vec())),
            )
        }
        11 => {
            // Annex B substr(start, length).
            let start = rel(int(a), len);
            let size = match b {
                Arg::Undefined => f64::INFINITY,
                _ => int(b),
            };
            let end = (start + size).min(len);
            let r = if start >= end {
                vec![]
            } else {
                s[start as usize..end as usize].to_vec()
            };
            (format!("x.substr({at}, {bt})"), Some(Out::Str(r)))
        }
        m @ (12 | 13) => {
            // padStart / padEnd(a, t), and with no fill (a space).
            let name = if m == 12 { "padStart" } else { "padEnd" };
            let fill_space = matches!(b, Arg::Num(x, _) if x < 0.0);
            let fill: Vec<u16> = if fill_space { vec![0x20] } else { t.to_vec() };
            let max = int(a).clamp(0.0, 9_007_199_254_740_991.0);
            let r = if max <= len || fill.is_empty() {
                Out::Str(s.to_vec())
            } else if max > MAX_STRING_UNITS {
                Out::Throw("RangeError")
            } else {
                let pad: Vec<u16> = fill
                    .iter()
                    .copied()
                    .cycle()
                    .take(max as usize - s.len())
                    .collect();
                Out::Str(if m == 12 {
                    [pad, s.to_vec()].concat()
                } else {
                    [s.to_vec(), pad].concat()
                })
            };
            let src = if fill_space {
                format!("x.{name}({at})")
            } else {
                format!("x.{name}({at}, t)")
            };
            (src, Some(r))
        }
        14 => {
            let n = int(a);
            let r = if n < 0.0 || n.is_infinite() {
                Out::Throw("RangeError")
            } else if n == 0.0 || s.is_empty() {
                Out::Str(vec![])
            } else if n * len > MAX_STRING_UNITS {
                Out::Throw("RangeError")
            } else {
                Out::Str(s.repeat(n as usize))
            };
            (format!("x.repeat({at})"), Some(r))
        }
        m @ (15 | 16) => {
            // split(t, a), or split(undefined, a).
            let lim = match a {
                Arg::Undefined => u32::MAX,
                _ => to_uint32(num(a)),
            } as usize;
            let undef = m == 16;
            let mut v: Vec<Vec<u16>> = Vec::new();
            if lim == 0 {
            } else if undef {
                v.push(s.to_vec());
            } else if t.is_empty() {
                v.extend(s.iter().take(lim).map(|&u| vec![u]));
            } else if s.is_empty() {
                v.push(vec![]);
            } else {
                let mut p = 0;
                while let Some(i) = find(s, t, p).filter(|&i| i + t.len() <= s.len()) {
                    v.push(s[p..i].to_vec());
                    p = i + t.len();
                    if v.len() == lim {
                        break;
                    }
                }
                if v.len() < lim {
                    v.push(s[p..].to_vec());
                }
            }
            let sep = if undef { "undefined" } else { "t" };
            (format!("x.split({sep}, {at})"), Some(Out::Strs(v)))
        }
        17 => {
            let ok = (0..s.len()).all(|i| {
                let u = s[i];
                if is_high(u) {
                    s.get(i + 1).is_some_and(|&l| is_low(l))
                } else if is_low(u) {
                    i > 0 && is_high(s[i - 1])
                } else {
                    true
                }
            });
            ("x.isWellFormed()".into(), Some(Out::Bool(ok)))
        }
        18 => {
            let mut r = s.to_vec();
            let mut i = 0;
            while i < r.len() {
                if is_high(r[i]) && r.get(i + 1).is_some_and(|&l| is_low(l)) {
                    i += 2;
                    continue;
                }
                if is_high(r[i]) || is_low(r[i]) {
                    r[i] = 0xFFFD;
                }
                i += 1;
            }
            ("x.toWellFormed()".into(), Some(Out::Str(r)))
        }
        m @ (19..=21) => {
            let mut a0 = 0;
            let mut b0 = s.len();
            if m != 21 {
                while a0 < b0 && is_space(s[a0]) {
                    a0 += 1;
                }
            }
            if m != 20 {
                while b0 > a0 && is_space(s[b0 - 1]) {
                    b0 -= 1;
                }
            }
            let name = ["trim", "trimStart", "trimEnd"][usize::from(m - 19)];
            (format!("x.{name}()"), Some(Out::Str(s[a0..b0].to_vec())))
        }
        22 => {
            let r = [s, t, s].concat();
            ("x.concat(t, x)".into(), Some(Out::Str(r)))
        }
        23 => {
            // trimLeft / trimRight are trimStart / trimEnd (Annex B).
            let r = Out::Bool(true);
            (
                "x.trimLeft === x.trimStart && x.trimRight === x.trimEnd".into(),
                Some(r),
            )
        }
        m => {
            let name = ["toUpperCase", "toLowerCase", "toLocaleUpperCase"][usize::from(m - 24)];
            (format!("x.{name}()"), None)
        }
    }
}

fn arg_text(a: Arg) -> &'static str {
    match a {
        Arg::Undefined => "undefined",
        Arg::Num(_, text) => text,
    }
}

fn units(bytes: &[u8], max: usize) -> Vec<u16> {
    bytes
        .iter()
        .take(max)
        .map(|&b| ALPHABET[usize::from(b) % ALPHABET.len()])
        .collect()
}

fn js_array(u: &[u16]) -> String {
    let parts: Vec<String> = u.iter().map(|u| u.to_string()).collect();
    format!("[{}]", parts.join(","))
}

fuzz_target!(|input: Input| {
    let s = units(&input.hay, MAX_HAY);
    let t = match &input.needle {
        Needle::Slice(a, n) => {
            let a = usize::from(*a) % (s.len() + 1);
            let n = usize::from(*n) % (MAX_NEEDLE + 1);
            s[a..(a + n).min(s.len())].to_vec()
        }
        Needle::Own(b) => units(b, MAX_NEEDLE),
    };
    let cut = usize::from(input.cut) % (s.len() + 1);
    let calls: Vec<Call> = input.calls.iter().take(MAX_CALLS).copied().collect();
    if calls.is_empty() {
        return;
    }

    let mut script = String::from(PRELUDE);
    writeln!(
        script,
        "var A = {}, s = mk(A), r = mk(A.slice(0, {cut})) + mk(A.slice({cut})), \
         w = new String(s), t = mk({});",
        js_array(&s),
        js_array(&t)
    )
    .unwrap();
    let mut want = Vec::new();
    for c in &calls {
        let (a, b) = (
            ARGS[usize::from(c.a) % ARGS.len()],
            ARGS[usize::from(c.b) % ARGS.len()],
        );
        let (src, out) = model(c.method, &s, &t, a, b);
        writeln!(
            script,
            "(function (f) {{ out(one(f, r), one(f, s), one(f, w)); }})(function (x) {{ return {src}; }});"
        )
        .unwrap();
        want.push((src, out));
    }

    let mut engine = Engine::with_options(Options {
        heap_size: 16 * 256 * 1024,
        stack_slots: 1 << 14,
        gc_stress: input.stress && s.len() + calls.len() < 40,
    })
    .expect("engine");
    let got: Rc<RefCell<Vec<[String; 3]>>> = Rc::default();
    let sink = got.clone();
    engine
        .register("out", move |args| {
            let text = |i: usize| match args.get(i) {
                Some(JsValue::String(s)) => s.clone(),
                other => format!("{other:?}"),
            };
            sink.borrow_mut().push([text(0), text(1), text(2)]);
            Ok(JsValue::Undefined)
        })
        .expect("out");
    match engine.run(&script) {
        Ok(()) => {}
        Err(Error::OutOfMemory) => return,
        Err(e) => panic!("{e}\n{script}"),
    }
    let got = got.borrow();
    assert_eq!(got.len(), want.len(), "{script}");
    for ([rope, flat, wrapper], (src, out)) in got.iter().zip(&want) {
        assert_eq!(rope, flat, "rope and flat string differ on {src}\n{script}");
        assert_eq!(
            wrapper, flat,
            "wrapper and flat string differ on {src}\n{script}"
        );
        match out {
            Some(out) => assert_eq!(*flat, out.encode(), "{src} on {s:?}, t = {t:?}"),
            None => {
                // A case mapping: a string, and for ASCII the same length.
                assert!(flat.starts_with('s'), "{src}: {flat}");
                if s.iter().all(|&u| u < 0x80) {
                    assert_eq!(flat.matches('.').count(), s.len(), "{src} on {s:?}");
                }
            }
        }
    }
});
