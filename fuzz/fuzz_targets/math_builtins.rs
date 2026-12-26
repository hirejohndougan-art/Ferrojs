//! The `Math` functions (ECMA-262 §21.3.2, task 1.13h) called from
//! scripts and checked against a model written here from the spec text
//! (side task `side-math-fuzz`).
//!
//! The input is a list of calls. Each picks one of the 36 functions, a
//! way to call it (directly, through `call`, `apply`, a spread or as a
//! plain function value with `this` undefined) and up to 12 arguments:
//! numbers (any bits, or a table of edge values: signed zeros, the
//! infinities, NaN, rounding ties, the binary16 and binary32 limits and
//! halfway points, the int32 and uint32 limits), strings with known
//! StringToNumber values, booleans, `null`, `undefined`, symbols, and
//! objects whose `valueOf` (or `toString`, after a `valueOf` that returns
//! an object) reports to the host when it runs, returns a number or
//! throws.
//!
//! For every call the target checks:
//!
//! - which arguments were converted, in which order, and that conversion
//!   stopped at the first throw: unary functions convert only their first
//!   argument, `atan2`, `pow` and `imul` the first two, `max`, `min` and
//!   `hypot` all of them before looking at any value (so a NaN early on
//!   doesn't skip later `valueOf` calls), `random` none;
//! - the thrown value when a conversion throws (a symbol is a TypeError);
//! - the result. Functions the spec defines exactly (`abs`, `ceil`,
//!   `floor`, `trunc`, `round`, `sign`, `sqrt`, `fround`, `f16round`,
//!   `clz32`, `imul`, `max`, `min`) must match the model bit for bit,
//!   signed zeros included; `fround` and `f16round` use one rounding
//!   routine written here for both formats. For the
//!   implementation-approximated functions every special value the spec
//!   lists (NaN, the zeros, the infinities, exact results such as
//!   `cos(0)` = 1 and `log(1)` = +0) must match exactly, and any other
//!   result must be within a few units in the last place of Rust's
//!   `f64` method (an n-argument `hypot` is compared with a chain of
//!   two-argument ones). `random` must be in [0, 1).
//!
//! The engine gets a 4 MiB heap and a small stack, and is reused from
//! one input to the next (the scripts declare nothing): setting one up
//! is most of the cost of a short input. There is no GC stress mode:
//! stress also applies while the engine installs its built-ins, which
//! then takes about a second, and the `gc_stress` and `gen_script`
//! targets already collect during calls and `valueOf`. Running out of
//! heap ends the input (and the engine); any other failure is a bug.
#![no_main]

use std::cell::RefCell;
use std::rc::Rc;

use arbitrary::Arbitrary;
use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

/// The functions, in the order of §21.3.2 (alphabetical).
const NAMES: [&str; 36] = [
    "abs", "acos", "acosh", "asin", "asinh", "atan", "atanh", "atan2", "cbrt", "ceil", "clz32",
    "cos", "cosh", "exp", "expm1", "f16round", "floor", "fround", "hypot", "imul", "log", "log1p",
    "log10", "log2", "max", "min", "pow", "random", "round", "sign", "sin", "sinh", "sqrt", "tan",
    "tanh", "trunc",
];

/// Edge values for arguments.
const SPECIALS: [f64; 48] = [
    0.0,
    -0.0,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
    1.0,
    -1.0,
    0.5,
    -0.5,
    1.5,
    -1.5,
    2.5,
    -2.5,
    0.49999999999999994,
    -0.49999999999999994,
    4503599627370495.5,
    -4503599627370495.5,
    4503599627370497.0,
    9007199254740993.0,
    1.0000000000000002,
    0.9999999999999999,
    -0.9999999999999999,
    2.0,
    3.0,
    0.1,
    -0.7,
    65504.0,
    65519.99,
    65520.0,
    -65520.0,
    1.00048828125, // 1 + 2^-11: a binary16 tie
    1.0004882812500002,
    5.960464477539063e-8, // the smallest binary16 subnormal
    2.9802322387695312e-8,
    1.0000000596046448, // 1 + 2^-24: a binary32 tie
    3.4028235677973366e38,
    3.4028234663852886e38, // the largest binary32
    1.401298464324817e-45,
    2147483647.0,
    2147483648.0,
    -2147483648.0,
    4294967295.0,
    4294967296.0,
    -4294967297.0,
    1e300,
    -1e-300,
    5e-324,
    f64::MAX,
];

/// Strings and their ToNumber values (StringToNumber, §7.1.4.1.1), as
/// JavaScript source and value.
const STRINGS: [(&str, f64); 14] = [
    ("''", 0.0),
    ("' 12 '", 12.0),
    ("'0x1F'", 31.0),
    ("'-0'", -0.0),
    ("'1e3'", 1000.0),
    ("'abc'", f64::NAN),
    ("'Infinity'", f64::INFINITY),
    ("'-Infinity'", f64::NEG_INFINITY),
    ("'\\t\\n 0.5\\u2028'", 0.5),
    ("'0b101'", 5.0),
    ("'1_0'", f64::NAN),
    ("'+.5'", 0.5),
    ("'-0x10'", f64::NAN),
    ("'4294967297'", 4294967297.0),
];

#[derive(Arbitrary, Debug)]
enum Arg {
    Special(u8),
    Bits(u64),
    Int(i32),
    Str(u8),
    Bool(bool),
    Null,
    Undefined,
    Symbol,
    /// `{ valueOf() { seen(j); return SPECIALS[k]; } }`
    ValueOf(u8),
    /// `valueOf` reports and returns an object; `toString` reports
    /// (as 100 + j) and returns `STRINGS[k]`.
    ToStringObj(u8),
    /// `valueOf` reports and throws the string `'T' + j`.
    Throws,
}

#[derive(Arbitrary, Debug)]
struct Call {
    f: u8,
    style: u8,
    args: Vec<Arg>,
}

#[derive(Arbitrary, Debug)]
struct Input {
    calls: Vec<Call>,
}

/// What the host saw, in order.
#[derive(Debug, Clone)]
enum Event {
    /// An argument's `valueOf` (j) or `toString` (100 + j) ran.
    Seen(u32),
    /// Call i returned a number.
    Number(u32, f64),
    /// Call i threw: a string thrown by `valueOf`, or `E:` and an error's
    /// name.
    Threw(u32, String),
}

/// The result the model predicts for a call that doesn't throw.
#[derive(Debug, Clone, Copy)]
enum Expect {
    /// Bit for bit (any NaN matches NaN).
    Exact(f64),
    /// Within `ulps` units in the last place of the reference.
    Approx(f64, u64),
    /// In [0, 1).
    Unit,
}

fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}

/// The distance between two finite doubles in units in the last place,
/// counting both zeros as one point.
fn ulp_distance(a: f64, b: f64) -> u64 {
    fn key(x: f64) -> i64 {
        let bits = (x.to_bits() & !(1 << 63)) as i64;
        if x.is_sign_negative() {
            -bits
        } else {
            bits
        }
    }
    key(a).abs_diff(key(b))
}

fn matches(e: Expect, r: f64) -> bool {
    match e {
        Expect::Exact(x) => same(x, r),
        Expect::Approx(x, ulps) => {
            if x.is_nan() || !x.is_finite() || x == 0.0 {
                // Never produced: special values are always Exact.
                same(x, r)
            } else {
                r.is_finite() && ulp_distance(x, r) <= ulps
            }
        }
        Expect::Unit => (0.0..1.0).contains(&r),
    }
}

/// JavaScript source for a number, without any global (`NaN` and
/// `Infinity` could be shadowed).
fn lit(x: f64) -> String {
    if x.is_nan() {
        "(0/0)".into()
    } else if x == f64::INFINITY {
        "(1/0)".into()
    } else if x == f64::NEG_INFINITY {
        "(-1/0)".into()
    } else if x == 0.0 && x.is_sign_negative() {
        "(-0)".into()
    } else {
        // Rust's shortest round-trip digits; JavaScript reads them back to
        // the same double.
        format!("({x:?})")
    }
}

fn special(k: u8) -> f64 {
    SPECIALS[usize::from(k) % SPECIALS.len()]
}

fn string(k: u8) -> (&'static str, f64) {
    STRINGS[usize::from(k) % STRINGS.len()]
}

/// The outcome of ToNumber on an argument.
enum Conv {
    Num(f64),
    Throw(String),
}

impl Arg {
    /// Source for argument `j`.
    fn source(&self, j: usize) -> String {
        match *self {
            Arg::Special(k) => lit(special(k)),
            Arg::Bits(b) => lit(f64::from_bits(b)),
            Arg::Int(i) => lit(f64::from(i)),
            Arg::Str(k) => string(k).0.into(),
            Arg::Bool(b) => b.to_string(),
            Arg::Null => "null".into(),
            Arg::Undefined => "void 0".into(),
            Arg::Symbol => "Symbol()".into(),
            Arg::ValueOf(k) => format!("{{ valueOf() {{ seen({j}); return {}; }} }}", lit(special(k))),
            Arg::ToStringObj(k) => format!(
                "{{ valueOf() {{ seen({j}); return {{}}; }}, toString() {{ seen({}); return {}; }} }}",
                100 + j,
                string(k).0
            ),
            Arg::Throws => format!("{{ valueOf() {{ seen({j}); throw 'T{j}'; }} }}"),
        }
    }

    /// ToNumber (§7.1.4) on argument `j`, recording the host calls it
    /// makes.
    fn to_number(&self, j: usize, events: &mut Vec<Event>) -> Conv {
        let j32 = j as u32;
        Conv::Num(match *self {
            Arg::Special(k) => special(k),
            Arg::Bits(b) => f64::from_bits(b),
            Arg::Int(i) => f64::from(i),
            Arg::Str(k) => string(k).1,
            Arg::Bool(b) => f64::from(u8::from(b)),
            Arg::Null => 0.0,
            Arg::Undefined => f64::NAN,
            // Step 2 of ToNumber: a Symbol throws a TypeError.
            Arg::Symbol => return Conv::Throw("E:TypeError".into()),
            // ToPrimitive with hint number: OrdinaryToPrimitive tries
            // valueOf, then toString if valueOf gave an object.
            Arg::ValueOf(k) => {
                events.push(Event::Seen(j32));
                special(k)
            }
            Arg::ToStringObj(k) => {
                events.push(Event::Seen(j32));
                events.push(Event::Seen(100 + j32));
                string(k).1
            }
            Arg::Throws => {
                events.push(Event::Seen(j32));
                return Conv::Throw(format!("T{j}"));
            }
        })
    }
}

/// ToUint32 (§7.1.7), from the spec's steps: not finite or zero is +0;
/// otherwise truncate and take the value modulo 2^32.
fn to_uint32(n: f64) -> u32 {
    if !n.is_finite() || n == 0.0 {
        return 0;
    }
    // `rem_euclid` on doubles is exact (fmod is), and the result is an
    // integer in [0, 2^32).
    n.trunc().rem_euclid(4294967296.0) as u32
}

/// `x` rounded to a binary format with `frac` fraction bits, smallest
/// normal exponent `emin` and largest finite value `max`, ties to even.
/// Dividing and multiplying by a power of two is exact, so this rounds
/// once.
fn round_to_format(x: f64, frac: i32, emin: i32, max: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let a = x.abs();
    // The exponent of `a`; values below the format's normal range are
    // spaced like its smallest normals.
    let e = (a.log2().floor() as i32).max(emin);
    // `log2` can be off by one just below a power of two; fix it.
    let e = if e > emin && 2f64.powi(e) > a {
        e - 1
    } else if 2f64.powi(e + 1) <= a {
        e + 1
    } else {
        e
    };
    let quantum = 2f64.powi(e - frac);
    let r = (a / quantum).round_ties_even() * quantum;
    // A value that rounds past the largest finite one overflows.
    let r = if r > max { f64::INFINITY } else { r };
    r.copysign(x)
}

/// Number::exponentiate (§6.1.6.1.3), the special cases in the spec's
/// order.
fn exponentiate(base: f64, exponent: f64) -> Expect {
    use Expect::Exact;
    let odd_integer = |x: f64| x.is_finite() && x.trunc() == x && (x % 2.0).abs() == 1.0;
    if exponent.is_nan() {
        return Exact(f64::NAN);
    }
    if exponent == 0.0 {
        return Exact(1.0);
    }
    if base.is_nan() {
        return Exact(f64::NAN);
    }
    if base == f64::INFINITY {
        return Exact(if exponent > 0.0 { f64::INFINITY } else { 0.0 });
    }
    if base == f64::NEG_INFINITY {
        return Exact(match (exponent > 0.0, odd_integer(exponent)) {
            (true, true) => f64::NEG_INFINITY,
            (true, false) => f64::INFINITY,
            (false, true) => -0.0,
            (false, false) => 0.0,
        });
    }
    if base == 0.0 && base.is_sign_positive() {
        return Exact(if exponent > 0.0 { 0.0 } else { f64::INFINITY });
    }
    if base == 0.0 {
        return Exact(match (exponent > 0.0, odd_integer(exponent)) {
            (true, true) => -0.0,
            (true, false) => 0.0,
            (false, true) => f64::NEG_INFINITY,
            (false, false) => f64::INFINITY,
        });
    }
    if exponent == f64::INFINITY {
        let a = base.abs();
        return Exact(if a > 1.0 {
            f64::INFINITY
        } else if a == 1.0 {
            f64::NAN
        } else {
            0.0
        });
    }
    if exponent == f64::NEG_INFINITY {
        let a = base.abs();
        return Exact(if a > 1.0 {
            0.0
        } else if a == 1.0 {
            f64::NAN
        } else {
            f64::INFINITY
        });
    }
    if base < 0.0 && exponent.trunc() != exponent {
        return Exact(f64::NAN);
    }
    approx(base.powf(exponent), 16)
}

/// An approximated result: overflow, underflow to zero and NaN are
/// whatever the reference gives, exactly.
fn approx(reference: f64, ulps: u64) -> Expect {
    if reference.is_finite() && reference != 0.0 {
        Expect::Approx(reference, ulps)
    } else {
        Expect::Exact(reference)
    }
}

/// Math.atan2 (§21.3.2.8) steps 3-16.
fn atan2(y: f64, x: f64) -> Expect {
    use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};
    use Expect::Exact;
    let pos = |v: f64| v == 0.0 && v.is_sign_positive();
    let a = |v: f64| Expect::Approx(v, 4);
    if y.is_nan() || x.is_nan() {
        return Exact(f64::NAN);
    }
    if y == f64::INFINITY {
        return a(match x {
            f64::INFINITY => FRAC_PI_4,
            f64::NEG_INFINITY => 3.0 * FRAC_PI_4,
            _ => FRAC_PI_2,
        });
    }
    if y == f64::NEG_INFINITY {
        return a(match x {
            f64::INFINITY => -FRAC_PI_4,
            f64::NEG_INFINITY => -3.0 * FRAC_PI_4,
            _ => -FRAC_PI_2,
        });
    }
    if pos(y) {
        return if x > 0.0 || pos(x) { Exact(0.0) } else { a(PI) };
    }
    if y == 0.0 {
        return if x > 0.0 || pos(x) {
            Exact(-0.0)
        } else {
            a(-PI)
        };
    }
    // y is finite and not zero.
    if y > 0.0 {
        if x == f64::INFINITY {
            return Exact(0.0);
        }
        if x == f64::NEG_INFINITY {
            return a(PI);
        }
        if x == 0.0 {
            return a(FRAC_PI_2);
        }
    } else {
        if x == f64::INFINITY {
            return Exact(-0.0);
        }
        if x == f64::NEG_INFINITY {
            return a(-PI);
        }
        if x == 0.0 {
            return a(-FRAC_PI_2);
        }
    }
    let r = y.atan2(x);
    // The result has y's sign; underflow keeps it.
    if r == 0.0 {
        return Exact(0.0f64.copysign(y));
    }
    approx(r, 4)
}

/// Math.max / Math.min (§21.3.2.25-26) steps 3-5.
fn extreme(coerced: &[f64], max: bool) -> f64 {
    let mut best = if max {
        f64::NEG_INFINITY
    } else {
        f64::INFINITY
    };
    for &n in coerced {
        if n.is_nan() {
            return f64::NAN;
        }
        let better = if max {
            n > best || (n == 0.0 && best == 0.0 && best.is_sign_negative())
        } else {
            n < best || (n == 0.0 && best == 0.0 && n.is_sign_negative())
        };
        if better {
            best = n;
        }
    }
    best
}

/// Math.hypot (§21.3.2.19) steps 3-7.
fn hypot(coerced: &[f64]) -> Expect {
    if coerced.iter().any(|n| n.is_infinite()) {
        return Expect::Exact(f64::INFINITY);
    }
    if coerced.iter().any(|n| n.is_nan()) {
        return Expect::Exact(f64::NAN);
    }
    if coerced.iter().all(|&n| n == 0.0) {
        return Expect::Exact(0.0);
    }
    // A chain of two-argument hypots: each step is within an ulp or so.
    let r = coerced.iter().fold(0.0f64, |acc, &n| acc.hypot(n));
    approx(r, 8 * coerced.len() as u64)
}

/// Math.round (§21.3.2.29) steps 2-5.
fn round(n: f64) -> f64 {
    if !n.is_finite() || n.trunc() == n {
        return n;
    }
    if n > 0.0 && n < 0.5 {
        return 0.0;
    }
    if (-0.5..0.0).contains(&n) {
        return -0.0;
    }
    // The two integers around n; `n - lo` is exact for a double with a
    // fraction. Ties go up (toward +∞).
    // A negative n in (-1, -0.5) rounds to -1, never to a zero, so the
    // tests above cover every zero result.
    let lo = n.floor();
    if n - lo >= 0.5 {
        lo + 1.0
    } else {
        lo
    }
}

/// A one-argument function after ToNumber, from its clause's special
/// values.
fn unary(name: &str, n: f64) -> Expect {
    use Expect::Exact;
    let nan = Exact(f64::NAN);
    let zero = n == 0.0;
    let a = |r: f64| approx(r, 4);
    match name {
        "abs" => Exact(n.abs()),
        "acos" if n.is_nan() || n.abs() > 1.0 => nan,
        "acos" if n == 1.0 => Exact(0.0),
        "acos" => a(n.acos()),
        "acosh" if n.is_nan() || n == f64::INFINITY => Exact(n),
        "acosh" if n == 1.0 => Exact(0.0),
        "acosh" if n < 1.0 => nan,
        "acosh" => a(n.acosh()),
        "asin" if n.is_nan() || zero => Exact(n),
        "asin" if n.abs() > 1.0 => nan,
        "asin" => a(n.asin()),
        "asinh" if !n.is_finite() || zero => Exact(n),
        "asinh" => a(n.asinh()),
        "atan" if n.is_nan() || zero => Exact(n),
        "atan" => a(n.atan()),
        "atanh" if n.is_nan() || zero => Exact(n),
        "atanh" if n.abs() > 1.0 => nan,
        "atanh" if n.abs() == 1.0 => Exact(f64::INFINITY.copysign(n)),
        "atanh" => a(n.atanh()),
        "cbrt" if !n.is_finite() || zero => Exact(n),
        "cbrt" => a(n.cbrt()),
        "ceil" if !n.is_finite() || n.trunc() == n => Exact(n),
        "ceil" if n < 0.0 && n > -1.0 => Exact(-0.0),
        "ceil" => Exact(if n > 0.0 { n.trunc() + 1.0 } else { n.trunc() }),
        "clz32" => Exact(f64::from(to_uint32(n).leading_zeros())),
        "cos" if !n.is_finite() => nan,
        "cos" if zero => Exact(1.0),
        "cos" => a(n.cos()),
        "cosh" if n.is_nan() => nan,
        "cosh" if n.is_infinite() => Exact(f64::INFINITY),
        "cosh" if zero => Exact(1.0),
        "cosh" => a(n.cosh()),
        "exp" if n.is_nan() || n == f64::INFINITY => Exact(n),
        "exp" if zero => Exact(1.0),
        "exp" if n == f64::NEG_INFINITY => Exact(0.0),
        "exp" => a(n.exp()),
        "expm1" if n.is_nan() || zero || n == f64::INFINITY => Exact(n),
        "expm1" if n == f64::NEG_INFINITY => Exact(-1.0),
        "expm1" => a(n.exp_m1()),
        "f16round" => Exact(round_to_format(n, 10, -14, 65504.0)),
        "floor" if !n.is_finite() || n.trunc() == n => Exact(n),
        "floor" if n > 0.0 && n < 1.0 => Exact(0.0),
        "floor" => Exact(if n > 0.0 { n.trunc() } else { n.trunc() - 1.0 }),
        "fround" => Exact(round_to_format(n, 23, -126, f64::from(f32::MAX))),
        "log" | "log10" | "log2" if n.is_nan() || n == f64::INFINITY => Exact(n),
        "log" | "log10" | "log2" if n == 1.0 => Exact(0.0),
        "log" | "log10" | "log2" if zero => Exact(f64::NEG_INFINITY),
        "log" | "log10" | "log2" if n < 0.0 => nan,
        "log" => a(n.ln()),
        "log10" => a(n.log10()),
        "log2" => a(n.log2()),
        "log1p" if n.is_nan() || zero || n == f64::INFINITY => Exact(n),
        "log1p" if n == -1.0 => Exact(f64::NEG_INFINITY),
        "log1p" if n < -1.0 => nan,
        "log1p" => a(n.ln_1p()),
        "round" => Exact(round(n)),
        "sign" if n.is_nan() || zero => Exact(n),
        "sign" => Exact(if n < 0.0 { -1.0 } else { 1.0 }),
        "sin" if n.is_nan() || zero => Exact(n),
        "sin" if n.is_infinite() => nan,
        "sin" => a(n.sin()),
        "sinh" if !n.is_finite() || zero => Exact(n),
        "sinh" => a(n.sinh()),
        // IEEE 754 square root is correctly rounded, so exact.
        "sqrt" if n.is_nan() || zero || n == f64::INFINITY => Exact(n),
        "sqrt" if n < 0.0 => nan,
        "sqrt" => Exact(n.sqrt()),
        "tan" if n.is_nan() || zero => Exact(n),
        "tan" if n.is_infinite() => nan,
        "tan" => a(n.tan()),
        "tanh" if n.is_nan() || zero => Exact(n),
        "tanh" if n.is_infinite() => Exact(1.0f64.copysign(n)),
        "tanh" => a(n.tanh()),
        "trunc" if !n.is_finite() || n.trunc() == n => Exact(n),
        "trunc" => Exact(if n > -1.0 && n < 1.0 {
            0.0f64.copysign(n)
        } else {
            n.trunc()
        }),
        _ => unreachable!("not a one-argument function: {name}"),
    }
}

/// How many leading arguments `name` converts (`usize::MAX`: all).
fn converted(name: &str) -> usize {
    match name {
        "random" => 0,
        "max" | "min" | "hypot" => usize::MAX,
        "atan2" | "pow" | "imul" => 2,
        _ => 1,
    }
}

/// The model of call `i`: the host events it causes, in order.
fn model(i: u32, name: &str, args: &[Arg], events: &mut Vec<Event>) -> Option<Expect> {
    let take = converted(name).min(args.len());
    let mut nums = Vec::new();
    for (j, arg) in args.iter().enumerate().take(take) {
        match arg.to_number(j, events) {
            Conv::Num(n) => nums.push(n),
            Conv::Throw(t) => {
                events.push(Event::Threw(i, t));
                return None;
            }
        }
    }
    // Missing arguments are undefined, which converts to NaN without
    // running anything.
    let arg = |k: usize| nums.get(k).copied().unwrap_or(f64::NAN);
    Some(match name {
        "random" => Expect::Unit,
        "max" => Expect::Exact(extreme(&nums, true)),
        "min" => Expect::Exact(extreme(&nums, false)),
        "hypot" => hypot(&nums),
        "atan2" => atan2(arg(0), arg(1)),
        "pow" => exponentiate(arg(0), arg(1)),
        "imul" => {
            // (a × b) modulo 2^32, then as a signed 32-bit integer.
            let p = (u64::from(to_uint32(arg(0))) * u64::from(to_uint32(arg(1)))) % (1 << 32);
            let p = if p >= 1 << 31 {
                p as i64 - (1 << 32)
            } else {
                p as i64
            };
            Expect::Exact(p as f64)
        }
        _ => unary(name, arg(0)),
    })
}

fn report(
    why: &str,
    source: &str,
    expected: &[Event],
    results: &[Option<Expect>],
    got: &[Event],
) -> ! {
    panic!(
        "{why}\nsource:\n{source}\nexpected events: {expected:?}\n\
         predicted results: {results:?}\ngot: {got:?}"
    )
}

/// The source of call `i`.
fn call_source(i: u32, name: &str, style: u8, args: &[Arg]) -> String {
    let list: Vec<String> = args.iter().enumerate().map(|(j, a)| a.source(j)).collect();
    let list = list.join(", ");
    let expr = match style % 5 {
        0 => format!("Math.{name}({list})"),
        1 if list.is_empty() => format!("Math.{name}.call(null)"),
        1 => format!("Math.{name}.call(null, {list})"),
        2 => format!("Math.{name}.apply(void 0, [{list}])"),
        3 => format!("(0, Math.{name})({list})"),
        _ => format!("Math.{name}(...[{list}])"),
    };
    format!(
        "try {{ rec({i}, {expr}); }} catch (e) {{ \
         fail({i}, typeof e === 'string' ? e : 'E:' + e.name); }}\n"
    )
}

/// The host's record of what a script did.
type Log = Rc<RefCell<Vec<Event>>>;

/// An engine with the host functions `seen`, `rec` and `fail` writing to
/// the returned log.
fn new_engine() -> (Engine, Log) {
    // A small heap and stack keep engine setup cheap.
    let options = Options {
        heap_size: 16 * 256 * 1024,
        stack_slots: 1 << 14,
        gc_stress: false,
    };
    let mut engine = Engine::with_options(options).expect("an engine");
    let log: Log = Rc::default();
    let l = log.clone();
    engine
        .register("seen", move |args| {
            let Some(JsValue::Number(j)) = args.first() else {
                panic!("seen() without a number: {args:?}");
            };
            l.borrow_mut().push(Event::Seen(*j as u32));
            Ok(JsValue::Undefined)
        })
        .expect("seen");
    let l = log.clone();
    engine
        .register("rec", move |args| {
            let (Some(JsValue::Number(i)), Some(v)) = (args.first(), args.get(1)) else {
                panic!("rec() with {args:?}");
            };
            let JsValue::Number(r) = v else {
                panic!("call {i} returned a non-number: {v:?}");
            };
            l.borrow_mut().push(Event::Number(*i as u32, *r));
            Ok(JsValue::Undefined)
        })
        .expect("rec");
    let l = log.clone();
    engine
        .register("fail", move |args| {
            let (Some(JsValue::Number(i)), Some(JsValue::String(s))) = (args.first(), args.get(1))
            else {
                panic!("fail() with {args:?}");
            };
            l.borrow_mut().push(Event::Threw(*i as u32, s.clone()));
            Ok(JsValue::Undefined)
        })
        .expect("fail");
    (engine, log)
}

thread_local! {
    /// The engine every input reuses. Setting one up is
    /// most of the cost of a short input, and the scripts leave nothing
    /// behind: they declare no globals and only read `Math`.
    static SHARED: RefCell<Option<(Engine, Log)>> = const { RefCell::new(None) };
}

fuzz_target!(|input: Input| {
    if input.calls.len() > 24 || input.calls.iter().any(|c| c.args.len() > 12) {
        return;
    }
    let (mut engine, log) = SHARED
        .with(|s| s.borrow_mut().take())
        .unwrap_or_else(new_engine);
    log.borrow_mut().clear();

    let mut source = String::new();
    let mut expected = Vec::new();
    let mut results = Vec::new();
    for (i, call) in input.calls.iter().enumerate() {
        let i = i as u32;
        let name = NAMES[usize::from(call.f) % NAMES.len()];
        source.push_str(&call_source(i, name, call.style, &call.args));
        results.push(model(i, name, &call.args, &mut expected));
        if let Some(e) = results[i as usize] {
            // A placeholder: the number is compared with `matches` below.
            expected.push(Event::Number(
                i,
                match e {
                    Expect::Exact(x) | Expect::Approx(x, _) => x,
                    Expect::Unit => 0.0,
                },
            ));
        }
    }

    match engine.run(&source) {
        Ok(()) => {}
        // A full heap ends the input, and the engine with it.
        Err(Error::OutOfMemory) => return,
        Err(e) => panic!("script failed: {e}\n{source}"),
    }

    let got = log.borrow();
    if got.len() != expected.len() {
        report(
            "different number of host events",
            &source,
            &expected,
            &results,
            &got,
        );
    }
    for (g, e) in got.iter().zip(&expected) {
        let ok = match (g, e) {
            (Event::Seen(a), Event::Seen(b)) => a == b,
            (Event::Threw(i, a), Event::Threw(j, b)) => i == j && a == b,
            (Event::Number(i, r), Event::Number(j, _)) => {
                i == j && results[*i as usize].is_some_and(|x| matches(x, *r))
            }
            _ => false,
        };
        if !ok {
            report(
                &format!("mismatch at {g:?}"),
                &source,
                &expected,
                &results,
                &got,
            );
        }
    }
    drop(got);
    SHARED.with(|s| *s.borrow_mut() = Some((engine, log)));
});
