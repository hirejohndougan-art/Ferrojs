//! The `Math` object (ECMA-262 §21.3), task 1.13h (D-120).
//!
//! `Math` is an ordinary object (prototype `Object.prototype`) holding
//! the value properties of §21.3.1 and the functions of §21.3.2, each a
//! built-in function object (`Builtin::MathAbs` and on, in [`MathFn`]
//! order). `Math.random` asks the embedder's host hook (D-041). Clause
//! numbers are ECMAScript 2025's. The transcendental functions use Rust's
//! `f64` methods, which the spec allows ("implementation-approximated").
//!
//! Not here yet: `Math.sumPrecise` (it iterates its argument, which needs
//! iterators).

use ferrojs_bytecode::number::{exponentiate, to_uint32};
use ferrojs_bytecode::{Completion, Thrown};
use ferrojs_core::gc::{Global, Scope};
use ferrojs_value::Value;

use super::primitives::to_number;
use super::{define_value, new_builtin, value_of, Builtin, BUILTINS, METHOD};
use crate::interp::{Interp, Intrinsics};
use crate::shape::Attrs;
use crate::{object, Object, Tables};

/// The functions of `Math` (§21.3.2), by their index after
/// `Builtin::MathAbs` in a built-in's internal word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub(crate) enum MathFn {
    Abs,
    Acos,
    Acosh,
    Asin,
    Asinh,
    Atan,
    Atanh,
    Atan2,
    Cbrt,
    Ceil,
    Clz32,
    Cos,
    Cosh,
    Exp,
    Expm1,
    F16round,
    Floor,
    Fround,
    Hypot,
    Imul,
    Log,
    Log1p,
    Log10,
    Log2,
    Max,
    Min,
    Pow,
    Random,
    Round,
    Sign,
    Sin,
    Sinh,
    Sqrt,
    Tan,
    Tanh,
    Trunc,
}

/// Every function, in [`MathFn`] order, with its name and `length`.
const FUNCTIONS: [(MathFn, &str, u32); 36] = [
    (MathFn::Abs, "abs", 1),
    (MathFn::Acos, "acos", 1),
    (MathFn::Acosh, "acosh", 1),
    (MathFn::Asin, "asin", 1),
    (MathFn::Asinh, "asinh", 1),
    (MathFn::Atan, "atan", 1),
    (MathFn::Atanh, "atanh", 1),
    (MathFn::Atan2, "atan2", 2),
    (MathFn::Cbrt, "cbrt", 1),
    (MathFn::Ceil, "ceil", 1),
    (MathFn::Clz32, "clz32", 1),
    (MathFn::Cos, "cos", 1),
    (MathFn::Cosh, "cosh", 1),
    (MathFn::Exp, "exp", 1),
    (MathFn::Expm1, "expm1", 1),
    (MathFn::F16round, "f16round", 1),
    (MathFn::Floor, "floor", 1),
    (MathFn::Fround, "fround", 1),
    (MathFn::Hypot, "hypot", 2),
    (MathFn::Imul, "imul", 2),
    (MathFn::Log, "log", 1),
    (MathFn::Log1p, "log1p", 1),
    (MathFn::Log10, "log10", 1),
    (MathFn::Log2, "log2", 1),
    (MathFn::Max, "max", 2),
    (MathFn::Min, "min", 2),
    (MathFn::Pow, "pow", 2),
    (MathFn::Random, "random", 0),
    (MathFn::Round, "round", 1),
    (MathFn::Sign, "sign", 1),
    (MathFn::Sin, "sin", 1),
    (MathFn::Sinh, "sinh", 1),
    (MathFn::Sqrt, "sqrt", 1),
    (MathFn::Tan, "tan", 1),
    (MathFn::Tanh, "tanh", 1),
    (MathFn::Trunc, "trunc", 1),
];

/// The value properties of `Math` (§21.3.1.1-8).
const CONSTANTS: [(&str, f64); 8] = [
    ("E", std::f64::consts::E),
    ("LN10", std::f64::consts::LN_10),
    ("LN2", std::f64::consts::LN_2),
    ("LOG10E", std::f64::consts::LOG10_E),
    ("LOG2E", std::f64::consts::LOG2_E),
    ("PI", std::f64::consts::PI),
    ("SQRT1_2", std::f64::consts::FRAC_1_SQRT_2),
    ("SQRT2", std::f64::consts::SQRT_2),
];

impl MathFn {
    pub(crate) fn from_index(i: u32) -> Option<MathFn> {
        FUNCTIONS.get(i as usize).map(|f| f.0)
    }

    /// The initial value of its `name` property.
    pub(super) fn name(self) -> &'static str {
        FUNCTIONS[self as usize].1
    }
}

/// Makes the `Math` object and installs it as global `Math` (writable,
/// configurable, not enumerable, §19.4.2).
pub(super) fn install(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
    global: &Global<Object>,
) -> Result<(), ()> {
    // §21.3: an ordinary object whose [[Prototype]] is %Object.prototype%;
    // not a function object.
    let math = s.scope(|n| -> Result<Global<Object>, ()> {
        let p = n.root(intr.object_prototype.get(n.nogc()));
        // Room for every property inline: one cell, instead of growing
        // out-of-line storage through several size classes (D-121).
        let inline = (CONSTANTS.len() + FUNCTIONS.len() + 1) as u32;
        let o = object::new_object(n, tables, Some(p), inline)
            .map_err(|_| ())?
            .bind(n.nogc());
        Ok(n.nogc().global(o))
    })?;
    // §21.3.1: { [[Writable]]: false, [[Enumerable]]: false,
    // [[Configurable]]: false }.
    for (name, v) in CONSTANTS {
        define_value(s, tables, &math, name, Value::number(v), Attrs(0))?;
    }
    // §21.3.2 and §18: functions are writable and configurable, not
    // enumerable.
    for (f, name, length) in FUNCTIONS {
        let fo = new_builtin(
            s,
            tables,
            intr,
            BUILTINS[Builtin::MathAbs as usize + f as usize],
            name,
            length,
            None,
        )?;
        let fv = value_of(&fo, s);
        define_value(s, tables, &math, name, fv, METHOD)?;
    }
    // §21.3.1.9 Math [ @@toStringTag ].
    super::symbol::define_to_string_tag(s, tables, intr, &math, "Math")?;
    let v = value_of(&math, s);
    define_value(s, tables, global, "Math", v, METHOD)
}

/// Argument `i`, `undefined` if absent.
fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).copied().unwrap_or(Value::UNDEFINED)
}

/// Up to this many coerced arguments stay on the Rust stack.
const INLINE_ARGS: usize = 8;

/// The numbers of [`to_numbers`]: on the stack for short argument lists,
/// so `Math.max(a, b)` in a loop doesn't allocate.
enum Coerced {
    Inline([f64; INLINE_ARGS], usize),
    Heap(Vec<f64>),
}

impl Coerced {
    fn as_slice(&self) -> &[f64] {
        match self {
            Coerced::Inline(a, n) => &a[..*n],
            Coerced::Heap(v) => v,
        }
    }
}

/// Every argument through ToNumber, in order.
fn to_numbers(it: &mut Interp<'_, '_>, args: &[Value]) -> Result<Coerced, Thrown> {
    if args.len() <= INLINE_ARGS {
        let mut out = [0.0; INLINE_ARGS];
        for (o, &a) in out.iter_mut().zip(args) {
            *o = to_number(it, a)?;
        }
        return Ok(Coerced::Inline(out, args.len()));
    }
    let mut out = Vec::with_capacity(args.len());
    for &a in args {
        out.push(to_number(it, a)?);
    }
    Ok(Coerced::Heap(out))
}

/// Runs `Math` function `f`.
pub(super) fn call(it: &mut Interp<'_, '_>, f: MathFn, args: &[Value]) -> Completion {
    let r = match f {
        // §21.3.2.28 Math.random(): an implementation-approximated
        // Number in [0, 1), from the host (D-041).
        MathFn::Random => it.host.random(),
        // §21.3.2.25 Math.max(...args). Steps 1-2: coerce every argument
        // first. Steps 3-5.
        MathFn::Max => {
            let coerced = to_numbers(it, args)?;
            max(coerced.as_slice())
        }
        // §21.3.2.26 Math.min(...args), the same with the order reversed.
        MathFn::Min => {
            let coerced = to_numbers(it, args)?;
            min(coerced.as_slice())
        }
        // §21.3.2.19 Math.hypot(...args). Steps 1-2: coerce every
        // argument first. Steps 3-7.
        MathFn::Hypot => {
            let coerced = to_numbers(it, args)?;
            hypot(coerced.as_slice())
        }
        // §21.3.2.8 Math.atan2(y, x). Step 1. Let ny be ? ToNumber(y).
        // Step 2. Let nx be ? ToNumber(x). Steps 3-16 are IEEE 754 atan2.
        MathFn::Atan2 => {
            let ny = to_number(it, arg(args, 0))?;
            let nx = to_number(it, arg(args, 1))?;
            ny.atan2(nx)
        }
        // §21.3.2.27 Math.pow(base, exponent). Step 1. Set base to
        // ? ToNumber(base). Step 2. Set exponent to ? ToNumber(exponent).
        // Step 3. Return Number::exponentiate(base, exponent).
        MathFn::Pow => {
            let base = to_number(it, arg(args, 0))?;
            let exponent = to_number(it, arg(args, 1))?;
            exponentiate(base, exponent)
        }
        // §21.3.2.20 Math.imul(x, y). Step 1. Let a be ℝ(? ToUint32(x)).
        // Step 2. Let b be ℝ(? ToUint32(y)). Step 3. Let product be
        // (a × b) modulo 2^32. Step 4. If product ≥ 2^31, product - 2^32.
        MathFn::Imul => {
            let a = to_uint32(to_number(it, arg(args, 0))?);
            let b = to_uint32(to_number(it, arg(args, 1))?);
            f64::from(a.wrapping_mul(b) as i32)
        }
        // The rest take one argument. Step 1 of each: let n be
        // ? ToNumber(x).
        _ => {
            let n = to_number(it, arg(args, 0))?;
            unary(f, n)
        }
    };
    Ok(Value::number(r))
}

/// The one-argument functions after Step 1 (ToNumber).
fn unary(f: MathFn, n: f64) -> f64 {
    match f {
        // §21.3.2.1: NaN is NaN, -0 is +0, -∞ is +∞, negatives negated.
        MathFn::Abs => n.abs(),
        // §21.3.2.2: NaN, n > 1 or n < -1 give NaN; 1 gives +0.
        MathFn::Acos => n.acos(),
        // §21.3.2.3: NaN or +∞ is n; 1 is +0; n < 1 is NaN.
        MathFn::Acosh => acosh(n),
        // §21.3.2.4: NaN, +0, -0 are n; |n| > 1 is NaN.
        MathFn::Asin => n.asin(),
        // §21.3.2.5: not finite or zero is n.
        MathFn::Asinh => asinh(n),
        // §21.3.2.6: NaN, +0, -0 are n; ±∞ is ±π/2.
        MathFn::Atan => n.atan(),
        // §21.3.2.7: NaN, +0, -0 are n; |n| > 1 is NaN; ±1 is ±∞.
        MathFn::Atanh => atanh(n),
        // §21.3.2.9: not finite or zero is n.
        MathFn::Cbrt => n.cbrt(),
        // §21.3.2.10: not finite or integral is n; -1 < n < 0 is -0.
        MathFn::Ceil => n.ceil(),
        // §21.3.2.11 Math.clz32(x). Step 1. Let n be ? ToUint32(x).
        // Step 2. The number of leading zero bits in the 32-bit binary
        // representation of n.
        MathFn::Clz32 => f64::from(to_uint32(n).leading_zeros()),
        // §21.3.2.12: NaN or ±∞ is NaN; zero is 1.
        MathFn::Cos => n.cos(),
        // §21.3.2.13: NaN is NaN; ±∞ is +∞; zero is 1.
        MathFn::Cosh => n.cosh(),
        // §21.3.2.14: NaN or +∞ is n; zero is 1; -∞ is +0.
        MathFn::Exp => n.exp(),
        // §21.3.2.15: NaN, zero, +∞ are n; -∞ is -1.
        MathFn::Expm1 => n.exp_m1(),
        // §21.3.2.16 Math.f16round(x).
        MathFn::F16round => f16round(n),
        // §21.3.2.17: not finite or integral is n; 0 < n < 1 is +0.
        MathFn::Floor => n.floor(),
        // §21.3.2.18 Math.fround(x). Step 2. If n is NaN, return NaN.
        // Step 3. If n is zero or infinite, return n. Step 4. Let n32 be
        // the result of converting n to IEEE 754-2019 binary32 using
        // roundTiesToEven. Step 5. Return n32 as binary64.
        MathFn::Fround => f64::from(n as f32),
        // §21.3.2.21: NaN or +∞ is n; 1 is +0; zero is -∞; n < -0 is NaN.
        MathFn::Log => n.ln(),
        // §21.3.2.22: NaN, zero, +∞ are n; -1 is -∞; n < -1 is NaN.
        MathFn::Log1p => n.ln_1p(),
        // §21.3.2.23: as `log`.
        MathFn::Log10 => n.log10(),
        // §21.3.2.24: as `log`.
        MathFn::Log2 => n.log2(),
        MathFn::Round => round(n),
        MathFn::Sign => sign(n),
        // §21.3.2.31: NaN or zero is n; ±∞ is NaN.
        MathFn::Sin => n.sin(),
        // §21.3.2.32: not finite or zero is n.
        MathFn::Sinh => n.sinh(),
        // §21.3.2.33: NaN, zero, +∞ are n; n < -0 is NaN.
        MathFn::Sqrt => n.sqrt(),
        // §21.3.2.34: NaN or zero is n; ±∞ is NaN.
        MathFn::Tan => n.tan(),
        // §21.3.2.35: NaN or zero is n; ±∞ is ±1.
        MathFn::Tanh => n.tanh(),
        // §21.3.2.36: not finite or integral is n; 0 < n < 1 is +0,
        // -1 < n < 0 is -0.
        MathFn::Trunc => n.trunc(),
        MathFn::Random
        | MathFn::Max
        | MathFn::Min
        | MathFn::Hypot
        | MathFn::Atan2
        | MathFn::Pow
        | MathFn::Imul => unreachable!("handled by call"),
    }
}

/// Steps 3-5 of Math.max (§21.3.2.25).
fn max(coerced: &[f64]) -> f64 {
    // Step 3. Let highest be -∞.
    let mut highest = f64::NEG_INFINITY;
    // Step 4. For each element number of coerced:
    for &number in coerced {
        // a. If number is NaN, return NaN.
        if number.is_nan() {
            return f64::NAN;
        }
        // b. If number is +0 and highest is -0, set highest to +0.
        // c. If number > highest, set highest to number.
        if (number == 0.0 && highest == 0.0 && number.is_sign_positive()) || number > highest {
            highest = number;
        }
    }
    // Step 5. Return highest.
    highest
}

/// Steps 3-5 of Math.min (§21.3.2.26).
fn min(coerced: &[f64]) -> f64 {
    // Step 3. Let lowest be +∞.
    let mut lowest = f64::INFINITY;
    // Step 4. For each element number of coerced:
    for &number in coerced {
        // a. If number is NaN, return NaN.
        if number.is_nan() {
            return f64::NAN;
        }
        // b. If number is -0 and lowest is +0, set lowest to -0.
        // c. If number < lowest, set lowest to number.
        if (number == 0.0 && lowest == 0.0 && number.is_sign_negative()) || number < lowest {
            lowest = number;
        }
    }
    // Step 5. Return lowest.
    lowest
}

/// Steps 3-7 of Math.hypot (§21.3.2.19).
fn hypot(coerced: &[f64]) -> f64 {
    // Step 3. For each element number of coerced, if number is +∞ or -∞,
    // return +∞.
    if coerced.iter().any(|n| n.is_infinite()) {
        return f64::INFINITY;
    }
    // Step 4. Let onlyZero be true. Step 5. For each element number of
    // coerced: a. If number is NaN,
    // return NaN. b. If number is neither +0 nor -0, onlyZero is false.
    if coerced.iter().any(|n| n.is_nan()) {
        return f64::NAN;
    }
    // Step 6. If onlyZero is true, return +0 (also for no arguments).
    let m = coerced.iter().fold(0.0_f64, |m, n| m.max(n.abs()));
    if m == 0.0 {
        return 0.0;
    }
    // Step 7. The square root of the sum of squares,
    // implementation-approximated. Two arguments use the library's
    // correctly scaled hypot; more are scaled by the largest magnitude so
    // the squares neither overflow nor underflow.
    match coerced {
        [a] => a.abs(),
        [a, b] => a.hypot(*b),
        _ => {
            let sum: f64 = coerced.iter().map(|n| (n / m) * (n / m)).sum();
            m * sum.sqrt()
        }
    }
}

/// Math.round (§21.3.2.29) after Step 1.
fn round(n: f64) -> f64 {
    // Step 2. If n is not finite or n is an integral Number, return n.
    if !n.is_finite() || n.fract() == 0.0 {
        return n;
    }
    // Step 3. If n < 0.5 and n > +0, return +0. Step 4. If n < -0 and
    // n ≥ -0.5, return -0. Step 5. The integral Number closest to n,
    // preferring the one closer to +∞ on a tie. `n - floor(n)` is exact
    // for a double with a fraction, so the tie test is exact too.
    let f = n.floor();
    let r = if n - f >= 0.5 { f + 1.0 } else { f };
    if r == 0.0 && n < 0.0 {
        -0.0
    } else {
        r
    }
}

/// Math.sign (§21.3.2.30) after Step 1.
fn sign(n: f64) -> f64 {
    // Step 2. If n is NaN, +0 or -0, return n.
    if n.is_nan() || n == 0.0 {
        return n;
    }
    // Step 3. If n < -0, return -1. Step 4. Return 1.
    if n < 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// acosh, with the spec's special values (§21.3.2.3).
fn acosh(n: f64) -> f64 {
    // NaN, +∞, 1 and n < 1 are exact in the library function too, but
    // spell them out: `acosh` of exactly 1 must be +0.
    if n.is_nan() || n < 1.0 {
        return f64::NAN;
    }
    if n == 1.0 {
        return 0.0;
    }
    n.acosh()
}

/// asinh, with the spec's special values (§21.3.2.5).
fn asinh(n: f64) -> f64 {
    // Step 2. If n is not finite or n is +0 or -0, return n.
    if !n.is_finite() || n == 0.0 {
        return n;
    }
    n.asinh()
}

/// atanh, with the spec's special values (§21.3.2.7).
fn atanh(n: f64) -> f64 {
    // Step 2. NaN, +0, -0 are n. Step 3. |n| > 1 is NaN. Step 4-5. ±1 is
    // ±∞.
    if n.is_nan() || n == 0.0 {
        return n;
    }
    if n.abs() > 1.0 {
        return f64::NAN;
    }
    if n.abs() == 1.0 {
        return f64::INFINITY.copysign(n);
    }
    n.atanh()
}

/// Math.f16round (§21.3.2.16) after Step 1: n rounded to the nearest
/// IEEE 754 binary16 value (ties to even), as a Number. Rounds once,
/// straight from binary64, so there is no double-rounding error.
fn f16round(n: f64) -> f64 {
    // Step 2. If n is NaN, return NaN. Step 3. If n is one of +0, -0,
    // +∞, -∞, return n.
    if !n.is_finite() || n == 0.0 {
        return n;
    }
    // Step 4. Let n16 be the result of converting n to IEEE 754-2019
    // binary16 using roundTiesToEven.
    let a = n.abs();
    // The unbiased exponent of `a` (an f64 subnormal is far below the
    // binary16 range; -1023 stands in for it). Binary16 subnormals share
    // the spacing of the smallest normal exponent, -14.
    let e = (((a.to_bits() >> 52) & 0x7ff) as i32 - 1023).clamp(-14, 16);
    // One unit in the last place of a binary16 value with exponent e
    // (10 fraction bits); dividing and multiplying by it is exact.
    let ulp = f64::from_bits(((e - 10 + 1023) as u64) << 52);
    let r = (a / ulp).round_ties_even() * ulp;
    // The largest finite binary16 value is 65504; anything that rounds
    // above it overflows to ∞.
    let r = if r > 65504.0 { f64::INFINITY } else { r };
    // Step 5. Return 𝔽(n16 as binary64), with n's sign (a value that
    // rounds to zero keeps it).
    r.copysign(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indices_round_trip() {
        for (i, (f, _, _)) in FUNCTIONS.iter().enumerate() {
            assert_eq!(*f as usize, i);
            assert_eq!(MathFn::from_index(i as u32), Some(*f));
        }
        assert_eq!(MathFn::from_index(FUNCTIONS.len() as u32), None);
        // Every built-in's index round-trips, and the `Math` ones map to
        // their functions.
        for (i, &b) in BUILTINS.iter().enumerate() {
            assert_eq!(b as usize, i);
            assert_eq!(Builtin::from_index(i as u32), Some(b));
        }
        let math: Vec<MathFn> = BUILTINS.iter().filter_map(|b| b.math_fn()).collect();
        assert!(math.iter().eq(FUNCTIONS.iter().map(|(f, _, _)| f)));
    }

    #[test]
    fn round_edges() {
        assert_eq!(round(0.5), 1.0);
        assert_eq!(round(-0.5).to_bits(), (-0.0f64).to_bits());
        assert_eq!(round(-0.4).to_bits(), (-0.0f64).to_bits());
        assert_eq!(round(0.49999999999999994), 0.0);
        assert_eq!(round(-1.5), -1.0);
        assert_eq!(round(2.5), 3.0);
        assert_eq!(round(4503599627370495.5), 4503599627370496.0);
        assert_eq!(round(-4503599627370495.5), -4503599627370495.0);
        assert!(round(f64::NAN).is_nan());
    }

    #[test]
    fn max_min_zeros() {
        assert!(max(&[-0.0, 0.0]).is_sign_positive());
        assert!(max(&[0.0, -0.0]).is_sign_positive());
        assert!(min(&[0.0, -0.0]).is_sign_negative());
        assert!(min(&[-0.0, 0.0]).is_sign_negative());
        assert_eq!(max(&[]), f64::NEG_INFINITY);
        assert_eq!(min(&[]), f64::INFINITY);
        assert!(max(&[1.0, f64::NAN, 3.0]).is_nan());
    }

    #[test]
    fn hypot_values() {
        assert_eq!(hypot(&[]), 0.0);
        assert!(hypot(&[-0.0]).is_sign_positive());
        assert_eq!(hypot(&[3.0, 4.0]), 5.0);
        assert_eq!(hypot(&[f64::NAN, f64::INFINITY]), f64::INFINITY);
        assert!(hypot(&[f64::NAN, 1.0]).is_nan());
        assert_eq!(hypot(&[1e300, 1e300, 1e300]), 1e300 * 3f64.sqrt());
        assert_eq!(hypot(&[2.0, 3.0, 6.0]), 7.0);
    }

    #[test]
    fn f16round_values() {
        assert_eq!(f16round(1.0), 1.0);
        assert_eq!(f16round(65504.0), 65504.0);
        assert_eq!(f16round(65519.99), 65504.0);
        assert_eq!(f16round(65520.0), f64::INFINITY);
        assert_eq!(f16round(-65520.0), f64::NEG_INFINITY);
        assert_eq!(f16round(1e300), f64::INFINITY);
        // The smallest subnormal, and half of it (a tie to even: zero).
        assert_eq!(f16round(5.960464477539063e-8), 5.960464477539063e-8);
        assert_eq!(f16round(2.9802322387695312e-8).to_bits(), 0);
        assert_eq!(
            f16round(-2.9802322387695312e-8).to_bits(),
            (-0.0f64).to_bits()
        );
        assert_eq!(f16round(2.980232238769532e-8), 5.960464477539063e-8);
        assert_eq!(f16round(1e-300), 0.0);
        // 1 + 2^-11 is a tie between 1 and 1 + 2^-10: even is 1. Just
        // above it rounds up, which rounding through binary32 first would
        // get wrong for 1 + 2^-11 + 2^-40.
        assert_eq!(f16round(1.0 + 2f64.powi(-11)), 1.0);
        assert_eq!(
            f16round(1.0 + 2f64.powi(-11) + 2f64.powi(-40)),
            1.0 + 2f64.powi(-10)
        );
        assert_eq!(f16round(1.337), 1.3369140625);
        assert!(f16round(f64::NAN).is_nan());
    }

    #[test]
    fn special_values() {
        assert_eq!(acosh(1.0).to_bits(), 0);
        assert!(acosh(0.5).is_nan());
        assert_eq!(asinh(-0.0).to_bits(), (-0.0f64).to_bits());
        assert_eq!(atanh(-1.0), f64::NEG_INFINITY);
        assert_eq!(atanh(-0.0).to_bits(), (-0.0f64).to_bits());
        assert!(atanh(1.5).is_nan());
        assert_eq!(sign(-3.0), -1.0);
        assert_eq!(sign(-0.0).to_bits(), (-0.0f64).to_bits());
    }
}
