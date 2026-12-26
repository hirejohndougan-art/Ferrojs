//! `Number.prototype.toFixed`, `toExponential`, `toPrecision` and
//! `toString` (ECMA-262 §21.1.3.3, .4, .5, .6; task 1.13d) called from
//! scripts and checked against a model written here from the spec text
//! (side task `side-numfmt-fuzz`).
//!
//! The model works on the exact value of the double, `m × 2^e`, with a
//! small big-integer type of its own: "the integer n for which
//! n / 10^f - x is as close to zero as possible, the larger n on a tie"
//! is computed as an exact rational rounded half up, so it shares no code
//! (and no reliance on Rust's float formatter) with the engine's
//! `number_format.rs`. Only Number::toString's shortest digits come from
//! Rust's `{:e}`, which the `number_convert` target already checks.
//!
//! The input is a list of calls. Each picks a number (a table of edge
//! values: signed zeros, NaN, the infinities, rounding ties such as 2.5
//! and 1.005, 10^21 and its neighbours, the subnormal limits; a small
//! integer; an integer over a power of ten; or any bits), a method, an
//! argument (an integer from -2 to 102 so both range limits are reached,
//! a value with a fraction for ToIntegerOrInfinity, `undefined`, no
//! argument, NaN, ±Infinity) and a way to call it (on the primitive, on a
//! Number object, through `call`, or with a `this` that is not a number).
//!
//! For every call the target checks the exact result string, or that the
//! right error was thrown in the spec's order: thisNumberValue's
//! TypeError first; then `toFixed` checks its range before looking at a
//! non-finite `x`, while `toExponential` and `toPrecision` return
//! Number::toString for NaN and the infinities before their range check,
//! and `toPrecision(undefined)` is plain ToString.
//!
//! `toString(radix)` for radix other than 10 is implementation-defined in
//! its digits, so the target checks properties instead: only digits of
//! the radix, an optional fraction, the sign; the exact value of the
//! text is within a relative 2^-40 or 16 ulp of `x` (V8's digits, which FerroJS
//! follows, are not exact either: rounding errors add up over long
//! fractions and over the zeros written past 2^53); an integer below
//! 2^53 is printed exactly, and nothing from 2^53 up has a fraction.
#![no_main]

use std::cell::RefCell;
use std::cmp::Ordering;
use std::rc::Rc;

use arbitrary::Arbitrary;
use ferrojs::{Engine, Error, JsValue, Options};
use libfuzzer_sys::fuzz_target;

// ---------------------------------------------------------------------------
// A minimal unsigned big integer (little-endian base 2^32 limbs, no
// trailing zero limbs), enough for exact rounding of m × 2^e × 10^k.

#[derive(Clone, Debug, PartialEq, Eq)]
struct Big(Vec<u32>);

impl Big {
    fn from_u64(v: u64) -> Big {
        let mut b = Big(vec![v as u32, (v >> 32) as u32]);
        b.trim();
        b
    }

    fn trim(&mut self) {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    fn mul_small(&mut self, k: u32) {
        let mut carry = 0u64;
        for limb in &mut self.0 {
            let v = u64::from(*limb) * u64::from(k) + carry;
            *limb = v as u32;
            carry = v >> 32;
        }
        if carry != 0 {
            self.0.push(carry as u32);
        }
        self.trim();
    }

    fn mul_pow(&mut self, base: u32, mut exp: u32) {
        while exp > 0 {
            // base^3 for base <= 36 fits in a u32 limb multiplier.
            let step = exp.min(3);
            self.mul_small(base.pow(step));
            exp -= step;
        }
    }

    fn add_small(&mut self, k: u32) {
        let mut carry = u64::from(k);
        for limb in &mut self.0 {
            if carry == 0 {
                break;
            }
            let v = u64::from(*limb) + carry;
            *limb = v as u32;
            carry = v >> 32;
        }
        if carry != 0 {
            self.0.push(carry as u32);
        }
    }

    fn add(&self, other: &Big) -> Big {
        let n = self.0.len().max(other.0.len());
        let mut out = Vec::with_capacity(n + 1);
        let mut carry = 0u64;
        for i in 0..n {
            let v = u64::from(*self.0.get(i).unwrap_or(&0))
                + u64::from(*other.0.get(i).unwrap_or(&0))
                + carry;
            out.push(v as u32);
            carry = v >> 32;
        }
        out.push(carry as u32);
        let mut b = Big(out);
        b.trim();
        b
    }

    /// `self - other`, which must not be negative.
    fn sub(&self, other: &Big) -> Big {
        assert!(*self >= *other, "Big::sub underflow");
        let mut out = Vec::with_capacity(self.0.len());
        let mut borrow = 0i64;
        for (i, &limb) in self.0.iter().enumerate() {
            let mut v = i64::from(limb) - i64::from(*other.0.get(i).unwrap_or(&0)) - borrow;
            borrow = 0;
            if v < 0 {
                v += 1 << 32;
                borrow = 1;
            }
            out.push(v as u32);
        }
        let mut b = Big(out);
        b.trim();
        b
    }

    fn shl(&self, bits: u32) -> Big {
        if self.is_zero() {
            return self.clone();
        }
        let words = (bits / 32) as usize;
        let rest = bits % 32;
        let mut out = vec![0u32; words];
        let mut carry = 0u32;
        for &limb in &self.0 {
            if rest == 0 {
                out.push(limb);
            } else {
                out.push((limb << rest) | carry);
                carry = limb >> (32 - rest);
            }
        }
        out.push(carry);
        let mut b = Big(out);
        b.trim();
        b
    }

    fn bits(&self) -> u32 {
        match self.0.last() {
            None => 0,
            Some(&top) => (self.0.len() as u32 - 1) * 32 + (32 - top.leading_zeros()),
        }
    }

    fn bit(&self, i: u32) -> bool {
        self.0
            .get((i / 32) as usize)
            .is_some_and(|l| (l >> (i % 32)) & 1 == 1)
    }

    /// `floor(self / d)` by shift and subtract (d nonzero).
    fn div(&self, d: &Big) -> Big {
        assert!(!d.is_zero());
        let mut q = Big(Vec::new());
        let mut r = Big(Vec::new());
        for i in (0..self.bits()).rev() {
            r = r.shl(1);
            if self.bit(i) {
                r.add_small(1);
            }
            q = q.shl(1);
            if r >= *d {
                r = r.sub(d);
                q.add_small(1);
            }
        }
        q
    }

    /// Divides in place by a small `k`, returning the remainder.
    fn divmod_small(&mut self, k: u32) -> u32 {
        let mut rem = 0u64;
        for limb in self.0.iter_mut().rev() {
            let cur = (rem << 32) | u64::from(*limb);
            *limb = (cur / u64::from(k)) as u32;
            rem = cur % u64::from(k);
        }
        self.trim();
        rem as u32
    }

    fn decimal(&self) -> String {
        if self.is_zero() {
            return "0".to_owned();
        }
        let mut v = self.clone();
        let mut out = Vec::new();
        while !v.is_zero() {
            out.push(b'0' + v.divmod_small(10) as u8);
        }
        out.reverse();
        String::from_utf8(out).expect("ASCII")
    }

    fn pow(base: u32, exp: u32) -> Big {
        let mut b = Big::from_u64(1);
        b.mul_pow(base, exp);
        b
    }
}

impl PartialOrd for Big {
    fn partial_cmp(&self, other: &Big) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Big {
    fn cmp(&self, other: &Big) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }
}

/// Finite `x > 0` as `(m, e)` with `x = m × 2^e` exactly.
fn decompose(x: f64) -> (u64, i32) {
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1 << 52) - 1);
    if exp == 0 {
        (frac, -1074)
    } else {
        (frac | (1 << 52), exp - 1075)
    }
}

/// `x × 10^k` for finite `x > 0` as an exact fraction `(num, den)`.
fn scaled(x: f64, k: i32) -> (Big, Big) {
    let (m, e) = decompose(x);
    let mut num = Big::from_u64(m);
    let mut den = Big::from_u64(1);
    if k >= 0 {
        num.mul_pow(10, k as u32);
    } else {
        den.mul_pow(10, (-k) as u32);
    }
    if e >= 0 {
        num = num.shl(e as u32);
    } else {
        den = den.shl((-e) as u32);
    }
    (num, den)
}

/// The integer nearest to `x × 10^k`, the larger one on a tie.
fn round_half_up(x: f64, k: i32) -> Big {
    let (num, den) = scaled(x, k);
    // floor((2 num + den) / (2 den))
    num.shl(1).add(&den).div(&den.shl(1))
}

// ---------------------------------------------------------------------------
// The model, step by step from §6.1.6.1.20 and §21.1.3.

/// Number::toString(x) with radix 10 (§6.1.6.1.20).
fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x == 0.0 {
        return "0".into();
    }
    if x < 0.0 {
        return format!("-{}", number_to_string(-x));
    }
    if x.is_infinite() {
        return "Infinity".into();
    }
    // Shortest digits s (k of them) and n with s × 10^(n-k) = x.
    let text = format!("{x:e}");
    let (mantissa, exp) = text.split_once('e').expect("exponent form");
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let k = digits.len() as i32;
    let n = exp.parse::<i32>().expect("exponent") + 1;
    if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        let (a, b) = digits.split_at(n as usize);
        format!("{a}.{b}")
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let sign = if n - 1 < 0 { '-' } else { '+' };
        let (a, b) = digits.split_at(1);
        if b.is_empty() {
            format!("{a}e{sign}{}", (n - 1).abs())
        } else {
            format!("{a}.{b}e{sign}{}", (n - 1).abs())
        }
    }
}

/// The digits (exactly `f + 1` of them) and exponent `e` of finite
/// `x > 0` for toExponential / toPrecision: 10^f <= n < 10^(f+1) and
/// n × 10^(e-f) - x closest to zero, the larger on a tie.
fn exp_digits(x: f64, f: u32) -> (String, i32) {
    // e = floor(log10 x) exactly: 10^e <= x < 10^(e+1). Rust's shortest
    // digits give a start, at most one off (1e23 prints as 1e23 but is
    // below it).
    let text = format!("{x:e}");
    let mut e: i32 = text
        .split_once('e')
        .expect("exponent")
        .1
        .parse()
        .expect("int");
    for _ in 0..4 {
        let (num, den) = scaled(x, -e);
        let mut ten_den = den.clone();
        ten_den.mul_small(10);
        if num < den {
            e -= 1;
        } else if num >= ten_den {
            e += 1;
        } else {
            // With that e, n lies in [10^f, 10^(f+1)] and is the closest;
            // rounding up to 10^(f+1) means e + 1 with n = 10^f, which is
            // closer than any n with this e.
            let n = round_half_up(x, f as i32 - e);
            if n == Big::pow(10, f + 1) {
                return (Big::pow(10, f).decimal(), e + 1);
            }
            return (n.decimal(), e);
        }
    }
    panic!("model: no exponent found for {x:e}");
}

fn exp_form(sign: &str, digits: &str, e: i32) -> String {
    let (a, b) = digits.split_at(1);
    let es = if e < 0 { '-' } else { '+' };
    if b.is_empty() {
        format!("{sign}{a}e{es}{}", e.abs())
    } else {
        format!("{sign}{a}.{b}e{es}{}", e.abs())
    }
}

/// ToIntegerOrInfinity of an argument: `None` for ±Infinity.
fn to_integer(arg: Arg) -> Option<i64> {
    match arg {
        Arg::Int(i) => Some(i64::from(i)),
        // trunc(i ± 0.5) is i (or 0 for -0.5).
        Arg::Frac(i) => Some(i64::from(i)),
        Arg::Missing | Arg::Undefined | Arg::NaN => Some(0),
        Arg::Inf | Arg::NegInf => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Outcome {
    Str(String),
    Threw(String),
    /// toString with a radix other than 10: checked by `radix_ok`.
    Radix(f64, u32),
}

fn range_error() -> Outcome {
    Outcome::Threw("RangeError".into())
}

fn model(x: f64, method: Method, arg: Arg, style: Style) -> Outcome {
    if style == Style::BadThis {
        return Outcome::Threw("TypeError".into());
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let ax = x.abs();
    match method {
        Method::Fixed => {
            // Steps 2-5: the range check comes before x's finiteness.
            let Some(f) = to_integer(arg).filter(|f| (0..=100).contains(f)) else {
                return range_error();
            };
            let f = f as u32;
            if !x.is_finite() || ax >= 1e21 {
                return Outcome::Str(number_to_string(x));
            }
            let m = if ax == 0.0 {
                "0".to_owned()
            } else {
                round_half_up(ax, f as i32).decimal()
            };
            let body = if f == 0 {
                m
            } else {
                let padded = format!("{:0>w$}", m, w = f as usize + 1);
                let (a, b) = padded.split_at(padded.len() - f as usize);
                format!("{a}.{b}")
            };
            Outcome::Str(format!("{sign}{body}"))
        }
        Method::Exponential => {
            let f = to_integer(arg);
            // Step 4: NaN and the infinities first.
            if !x.is_finite() {
                return Outcome::Str(number_to_string(x));
            }
            let Some(f) = f.filter(|f| (0..=100).contains(f)) else {
                return range_error();
            };
            let f = f as u32;
            let (digits, e) = if ax == 0.0 {
                ("0".repeat(f as usize + 1), 0)
            } else if matches!(arg, Arg::Missing | Arg::Undefined) {
                // As many digits as needed: Number::toString's.
                let text = format!("{ax:e}");
                let (mantissa, exp) = text.split_once('e').expect("exponent");
                (
                    mantissa.chars().filter(char::is_ascii_digit).collect(),
                    exp.parse().expect("int"),
                )
            } else {
                exp_digits(ax, f)
            };
            Outcome::Str(exp_form(sign, &digits, e))
        }
        Method::Precision => {
            // Step 2: undefined is plain ToString.
            if matches!(arg, Arg::Missing | Arg::Undefined) {
                return Outcome::Str(number_to_string(x));
            }
            let p = to_integer(arg);
            if !x.is_finite() {
                return Outcome::Str(number_to_string(x));
            }
            let Some(p) = p.filter(|p| (1..=100).contains(p)) else {
                return range_error();
            };
            let p = p as u32;
            let (m, e) = if ax == 0.0 {
                ("0".repeat(p as usize), 0)
            } else {
                exp_digits(ax, p - 1)
            };
            let p = p as i32;
            let body = if e < -6 || e >= p {
                return Outcome::Str(exp_form(sign, &m, e));
            } else if e == p - 1 {
                m
            } else if e >= 0 {
                let (a, b) = m.split_at(e as usize + 1);
                format!("{a}.{b}")
            } else {
                format!("0.{}{m}", "0".repeat((-(e + 1)) as usize))
            };
            Outcome::Str(format!("{sign}{body}"))
        }
        Method::Radix => {
            // Steps 2-4: radix 10 when undefined, else 2..=36.
            let r = match arg {
                Arg::Missing | Arg::Undefined => 10,
                a => match to_integer(a) {
                    Some(r) if (2..=36).contains(&r) => r as u32,
                    _ => return range_error(),
                },
            };
            if r == 10 || !x.is_finite() || x == 0.0 {
                // Number::toString's steps 1-4 apply to every radix.
                Outcome::Str(number_to_string(x))
            } else {
                Outcome::Radix(x, r)
            }
        }
    }
}

/// Whether `s` is an acceptable `x.toString(r)` (finite nonzero `x`,
/// radix other than 10); an explanation when it is not.
fn radix_ok(x: f64, r: u32, s: &str) -> Result<(), String> {
    let (neg, body) = match s.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, s),
    };
    if neg != (x < 0.0) {
        return Err("wrong sign".into());
    }
    let (int, frac) = match body.split_once('.') {
        Some((a, b)) => (a, b),
        None => (body, ""),
    };
    let digit = |c: char| c.to_digit(36).filter(|&d| d < r && !c.is_ascii_uppercase());
    if int.is_empty()
        || (body.contains('.') && frac.is_empty())
        || !int.chars().chain(frac.chars()).all(|c| digit(c).is_some())
    {
        return Err("not digits of the radix".into());
    }
    if int.len() > 1 && int.starts_with('0') {
        return Err("leading zero".into());
    }
    // The exact value of the text: num / r^k.
    let mut num = Big(Vec::new());
    for c in int.chars().chain(frac.chars()) {
        num.mul_small(r);
        num.add_small(digit(c).expect("checked"));
    }
    let k = frac.len() as u32;
    let ax = x.abs();
    let (m, e) = decompose(ax);
    // Put both over den = r^k × 2^max(0, -e).
    let mut xs = Big::from_u64(m);
    xs.mul_pow(r, k);
    if e >= 0 {
        xs = xs.shl(e as u32);
    } else {
        num = num.shl((-e) as u32);
    }
    let diff = if num >= xs {
        num.sub(&xs)
    } else {
        xs.sub(&num)
    };
    if ax < 9007199254740992.0 {
        // |v - x| <= x / 2^40 (see the large-number case below): the
        // fraction digits come from repeated float multiplication, as in
        // V8, whose `(1e-7).toString(13)` is 1.6 ulp off and
        // `(4.778309726805743e-299).toString(5)` 9.7 ulp; the error grows
        // with the number of digits, so exact round-tripping isn't
        // guaranteed. A wrong digit is still far outside this. Digits
        // stop once they tell x from its neighbours, so a subnormal (few
        // significant bits) is only good to a few ulp: allow 16 ulp
        // (ulp = 2^e, which is r^k over den when e < 0).
        let mut ulp16 = Big::from_u64(16);
        ulp16.mul_pow(r, k);
        if e >= 0 {
            ulp16 = ulp16.shl(e as u32);
        }
        if diff.shl(40) > xs && diff > ulp16 {
            return Err("error above both 2^-40 relative and 16 ulp".into());
        }
        if ax.fract() == 0.0 {
            // An integer: the integer part is exact (no fraction at all
            // is expected, but a fraction of zeros only would also be
            // exact; demand the plain form).
            if !frac.is_empty() {
                return Err("an integer printed with a fraction".into());
            }
            let mut exact = Big::from_u64(ax as u64);
            let mut want = String::new();
            while !exact.is_zero() {
                let d = exact.divmod_small(r);
                want.push(char::from_digit(d, 36).expect("digit"));
            }
            let want: String = want.chars().rev().collect();
            if int != want {
                return Err(format!("integer digits {int} instead of {want}"));
            }
        }
    } else {
        if !frac.is_empty() {
            return Err("a fraction on a number >= 2^53".into());
        }
        // |v - x| × 2^40 <= x (both sides over den = 1 here). The digits
        // past 2^53 are zeros after repeated float division, so a few
        // hundred roundings may add up; 2^-40 still catches a wrong digit.
        if diff.shl(40) > xs {
            return Err("relative error above 2^-40".into());
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Input and scripts.

#[derive(Arbitrary, Clone, Copy, Debug)]
enum Num {
    Special(u8),
    Small(i16),
    /// `int / 10^(scale % 25)`.
    Decimal(i64, u8),
    Bits(u64),
}

const SPECIALS: &[f64] = &[
    0.0,
    -0.0,
    f64::NAN,
    f64::INFINITY,
    f64::NEG_INFINITY,
    0.5,
    1.5,
    2.5,
    -2.5,
    1.005,
    1.45,
    0.000001,
    0.0000001,
    1e21,
    999999999999999900000.0,
    1.0000000000000001e21,
    1e-7,
    123.456,
    -1.5e-10,
    1e100,
    1.7976931348623157e308,
    5e-324,
    2.2250738585072014e-308,
    9007199254740992.0,
    9007199254740993.0,
    4294967296.5,
    0.1,
    0.3,
    1e23,
    25.0,
    0.05,
    -0.0000005,
];

impl Num {
    fn value(self) -> f64 {
        match self {
            Num::Special(i) => SPECIALS[usize::from(i) % SPECIALS.len()],
            Num::Small(i) => f64::from(i),
            Num::Decimal(i, s) => {
                (i % 1_000_000_000_000_000) as f64 / 10f64.powi(i32::from(s % 25))
            }
            Num::Bits(b) => f64::from_bits(b),
        }
    }
}

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq)]
enum Method {
    Fixed,
    Exponential,
    Precision,
    Radix,
}

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq)]
enum Arg {
    /// Clamped to -2..=102.
    Int(i8),
    /// The integer plus or minus one half (the sign of the integer).
    Frac(i8),
    Missing,
    Undefined,
    NaN,
    Inf,
    NegInf,
}

impl Arg {
    fn normalize(self) -> Arg {
        match self {
            Arg::Int(i) => Arg::Int(i.clamp(-2, 102)),
            Arg::Frac(i) => Arg::Frac(i.clamp(-2, 102)),
            a => a,
        }
    }

    fn source(self) -> String {
        match self {
            Arg::Int(i) => i.to_string(),
            Arg::Frac(i) => format!("{i}.5"),
            Arg::Missing => String::new(),
            Arg::Undefined => "undefined".into(),
            Arg::NaN => "NaN".into(),
            Arg::Inf => "Infinity".into(),
            Arg::NegInf => "-Infinity".into(),
        }
    }
}

#[derive(Arbitrary, Clone, Copy, Debug, PartialEq)]
enum Style {
    Primitive,
    Object,
    Call,
    BadThis,
}

#[derive(Arbitrary, Debug)]
struct Call {
    num: Num,
    method: Method,
    arg: Arg,
    style: Style,
}

#[derive(Arbitrary, Debug)]
struct Input {
    calls: Vec<Call>,
}

fn literal(x: f64) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        if x > 0.0 { "Infinity" } else { "-Infinity" }.into()
    } else if x == 0.0 && x.is_sign_negative() {
        "-0".into()
    } else {
        // Rust's shortest digits read back as the same double.
        format!("{x:e}")
    }
}

fn call_source(i: usize, x: f64, method: Method, arg: Arg, style: Style) -> String {
    let name = match method {
        Method::Fixed => "toFixed",
        Method::Exponential => "toExponential",
        Method::Precision => "toPrecision",
        Method::Radix => "toString",
    };
    let a = arg.source();
    let lit = literal(x);
    let expr = match style {
        Style::Primitive => format!("({lit}).{name}({a})"),
        Style::Object => format!("new Number({lit}).{name}({a})"),
        Style::Call => {
            let comma = if a.is_empty() { "" } else { ", " };
            format!("Number.prototype.{name}.call({lit}{comma}{a})")
        }
        Style::BadThis => {
            let comma = if a.is_empty() { "" } else { ", " };
            format!("Number.prototype.{name}.call('{lit}'{comma}{a})")
        }
    };
    format!("try {{ rec({i}, {expr}); }} catch (e) {{ fail({i}, e.name); }}\n")
}

#[derive(Clone, Debug, PartialEq)]
enum Event {
    Str(u32, String),
    Threw(u32, String),
}

type Log = Rc<RefCell<Vec<Event>>>;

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
        .register("rec", move |args| {
            let (Some(JsValue::Number(i)), Some(JsValue::String(s))) = (args.first(), args.get(1))
            else {
                panic!("rec() with {args:?}");
            };
            l.borrow_mut().push(Event::Str(*i as u32, s.clone()));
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
    /// The engine every input reuses: the scripts declare nothing.
    static SHARED: RefCell<Option<(Engine, Log)>> = const { RefCell::new(None) };
}

fuzz_target!(|input: Input| {
    if input.calls.len() > 16 {
        return;
    }
    let (mut engine, log) = SHARED
        .with(|s| s.borrow_mut().take())
        .unwrap_or_else(new_engine);
    log.borrow_mut().clear();

    let mut source = String::new();
    let mut expected = Vec::new();
    for (i, call) in input.calls.iter().enumerate() {
        let x = call.num.value();
        let arg = call.arg.normalize();
        source.push_str(&call_source(i, x, call.method, arg, call.style));
        expected.push((x, call.method, arg, model(x, call.method, arg, call.style)));
    }

    match engine.run(&source) {
        Ok(()) => {}
        Err(Error::OutOfMemory) => return,
        Err(e) => panic!("script failed: {e}\n{source}"),
    }

    let got = log.borrow();
    assert_eq!(
        got.len(),
        expected.len(),
        "one event per call\n{source}\n{got:?}"
    );
    for (i, (g, (x, method, arg, want))) in got.iter().zip(&expected).enumerate() {
        let ok = match (g, want) {
            (Event::Str(j, s), Outcome::Str(w)) => *j as usize == i && s == w,
            (Event::Threw(j, s), Outcome::Threw(w)) => *j as usize == i && s == w,
            (Event::Str(j, s), Outcome::Radix(x, r)) => {
                *j as usize == i
                    && match radix_ok(*x, *r, s) {
                        Ok(()) => true,
                        Err(why) => panic!("call {i}: ({x:e}).toString({r}) = {s:?}: {why}"),
                    }
            }
            _ => false,
        };
        assert!(
            ok,
            "call {i}: {method:?} of {x:e} ({}) with {arg:?}: got {g:?}, expected {want:?}\n{source}",
            x.to_bits()
        );
    }
    drop(got);
    SHARED.with(|s| *s.borrow_mut() = Some((engine, log)));
});
