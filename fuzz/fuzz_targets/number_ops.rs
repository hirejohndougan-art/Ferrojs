//! Number arithmetic shared by every tier (`ferrojs_bytecode::number`,
//! ECMA-262 §6.1.6.1) against references written separately here:
//!
//! - `to_uint32` / `to_int32` (§7.1.6, §7.1.7) against exact integer
//!   arithmetic on the double's bits, with no float rounding anywhere;
//! - the bitwise and shift operators against that reference;
//! - `%` (Number::remainder, §6.1.6.1.6) against an exact remainder computed
//!   on the operands' integer significands, so every bit of the result is
//!   checked, subnormals included;
//! - `**` (Number::exponentiate, §6.1.6.1.3) against the spec's table of
//!   special cases, the sign rule for negative bases, and exact integer
//!   powers where the result fits in 53 bits;
//! - the relational operators and the unary operators;
//! - the int32 fast paths (`numeric_int`, `unary_int`): whenever one
//!   answers, the double path gives the same `Value`, bit for bit, and it
//!   declines only when the result isn't an int32 (or for `/` and `**`,
//!   which have no int fast path).
//!
//! Each operand is read from the input in one of four forms (a special
//! value, a small integer, an int32, or raw bits), chosen by a tag byte, so
//! the corner cases are reached at once instead of by chance.
#![no_main]

use std::cmp::Ordering;

use ferrojs_bytecode::number::{
    compare, exponentiate, numeric, numeric_int, to_int32, to_uint32, unary, unary_int, CompareOp,
    NumericOp, UnaryOp,
};
use ferrojs_value::Value;
use libfuzzer_sys::fuzz_target;

const SPECIALS: &[f64] = &[
    0.0,
    -0.0,
    1.0,
    -1.0,
    0.5,
    -0.5,
    1.5,
    -1.5,
    2.0,
    -2.0,
    3.0,
    -3.0,
    f64::INFINITY,
    f64::NEG_INFINITY,
    f64::NAN,
    f64::MAX,
    f64::MIN,
    f64::MIN_POSITIVE,
    -f64::MIN_POSITIVE,
    5e-324,
    -5e-324,
    2147483647.0,
    2147483648.0,
    -2147483648.0,
    -2147483649.0,
    4294967295.0,
    4294967296.0,
    4294967297.0,
    -4294967296.0,
    9007199254740991.0,
    9007199254740992.0,
    -9007199254740993.0,
    1e21,
    1.7976931348623155e308,
    0.9999999999999999,
    1.0000000000000002,
    31.0,
    32.0,
    33.0,
    -31.0,
];

/// Reads one operand: a tag byte, then up to 8 bytes for its value.
fn operand(data: &mut &[u8]) -> Option<f64> {
    let (&tag, rest) = data.split_first()?;
    *data = rest;
    let mut take = |n: usize| -> Option<u64> {
        if data.len() < n {
            return None;
        }
        let (head, rest) = data.split_at(n);
        *data = rest;
        let mut buf = [0u8; 8];
        buf[..n].copy_from_slice(head);
        Some(u64::from_le_bytes(buf))
    };
    Some(match tag % 4 {
        0 => SPECIALS[take(1)? as usize % SPECIALS.len()],
        1 => f64::from(take(1)? as u8 as i8),
        2 => f64::from(take(4)? as u32 as i32),
        _ => f64::from_bits(take(8)?),
    })
}

/// `|f|` as `significand × 2^exponent`, for finite nonzero `f`.
fn decompose(f: f64) -> (u64, i32) {
    let bits = f.to_bits();
    let field = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1 << 52) - 1);
    if field == 0 {
        (frac, -1074)
    } else {
        (frac | (1 << 52), field - 1075)
    }
}

/// `±int × 2^exp` as a double, built from bits. Panics unless the value is
/// exactly representable: the callers only build exact results.
fn compose(negative: bool, int: u128, exp: i32) -> f64 {
    let sign = if negative { 1u64 << 63 } else { 0 };
    if int == 0 {
        return f64::from_bits(sign);
    }
    let top = 127 - int.leading_zeros() as i32;
    let lead = top + exp;
    let shift_exact = |v: u128, by: i32| -> u64 {
        let r = if by >= 0 {
            v << by
        } else {
            let s = -by;
            assert!(v & ((1u128 << s) - 1) == 0, "inexact compose");
            v >> s
        };
        u64::try_from(r).expect("compose overflow")
    };
    if lead >= -1022 {
        assert!(lead <= 1023, "compose overflow");
        let mant = shift_exact(int, 52 - top);
        f64::from_bits(sign | (((lead + 1023) as u64) << 52) | (mant & ((1 << 52) - 1)))
    } else {
        f64::from_bits(sign | shift_exact(int, exp + 1074))
    }
}

/// ToUint32 by exact integer arithmetic on the bits.
fn ref_uint32(d: f64) -> u32 {
    if !d.is_finite() || d == 0.0 {
        return 0;
    }
    let (m, e) = decompose(d);
    let low = if e >= 32 {
        0
    } else if e >= 0 {
        ((u128::from(m)) << e) as u32
    } else if -e >= 64 {
        0
    } else {
        (m >> -e) as u32
    };
    if d < 0.0 {
        low.wrapping_neg()
    } else {
        low
    }
}

fn ref_int32(d: f64) -> i32 {
    ref_uint32(d) as i32
}

/// Number::remainder, exactly.
fn ref_rem(n: f64, d: f64) -> f64 {
    if n.is_nan() || d.is_nan() || n.is_infinite() || d == 0.0 {
        return f64::NAN;
    }
    if d.is_infinite() || n == 0.0 {
        return n;
    }
    let (mn, en) = decompose(n);
    let (md, ed) = decompose(d);
    let negative = n.is_sign_negative();
    if en >= ed {
        // |n| = (mn × 2^(en−ed)) × 2^ed: reduce the scaled significand
        // modulo md one doubling at a time.
        let md = u128::from(md);
        let mut r = u128::from(mn) % md;
        for _ in 0..(en - ed) {
            r = (r * 2) % md;
        }
        compose(negative, r, ed)
    } else {
        // |d| = (md × 2^(ed−en)) × 2^en.
        let k = ed - en;
        if k > 70 {
            return n; // |d| > 2^123 × 2^en > |n|
        }
        let r = u128::from(mn) % (u128::from(md) << k);
        compose(negative, r, en)
    }
}

fn is_integral(x: f64) -> bool {
    x.is_finite() && x.trunc() == x
}

fn is_odd_integer(x: f64) -> bool {
    is_integral(x) && (x % 2.0).abs() == 1.0
}

/// The special cases of Number::exponentiate; `None` for the
/// implementation-approximated rest.
fn ref_exp_special(base: f64, exponent: f64) -> Option<f64> {
    let inf = f64::INFINITY;
    Some(if exponent.is_nan() {
        f64::NAN
    } else if exponent == 0.0 {
        1.0
    } else if base.is_nan() {
        f64::NAN
    } else if base == inf {
        if exponent > 0.0 {
            inf
        } else {
            0.0
        }
    } else if base == -inf {
        match (exponent > 0.0, is_odd_integer(exponent)) {
            (true, true) => -inf,
            (true, false) => inf,
            (false, true) => -0.0,
            (false, false) => 0.0,
        }
    } else if base == 0.0 && base.is_sign_positive() {
        if exponent > 0.0 {
            0.0
        } else {
            inf
        }
    } else if base == 0.0 {
        match (exponent > 0.0, is_odd_integer(exponent)) {
            (true, true) => -0.0,
            (true, false) => 0.0,
            (false, true) => -inf,
            (false, false) => inf,
        }
    } else if exponent.is_infinite() {
        let (above, below) = if exponent > 0.0 {
            (inf, 0.0)
        } else {
            (0.0, inf)
        };
        match base.abs().partial_cmp(&1.0) {
            Some(Ordering::Greater) => above,
            Some(Ordering::Equal) => f64::NAN,
            _ => below,
        }
    } else if base < 0.0 && !is_integral(exponent) {
        f64::NAN
    } else {
        return None;
    })
}

/// The same number, NaNs equal to each other, zeros by sign.
fn same(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

fn check_exp(base: f64, exponent: f64) {
    let got = exponentiate(base, exponent);
    if let Some(want) = ref_exp_special(base, exponent) {
        assert!(same(got, want), "{base} ** {exponent} = {got}, want {want}");
        return;
    }
    // base and exponent are finite and nonzero here, and a negative base
    // has an integral exponent.
    if !got.is_nan() {
        let want_negative = base < 0.0 && is_odd_integer(exponent);
        assert_eq!(
            got.is_sign_negative(),
            want_negative,
            "{base} ** {exponent} = {got}: wrong sign"
        );
    }
    // Small exact integer powers must be exact.
    if is_integral(base) && base.abs() <= 1e6 && is_integral(exponent) && exponent > 0.0 {
        if let Ok(e) = u32::try_from(exponent as i64) {
            let exact = (base.abs() as i128).checked_pow(e);
            if let Some(p) = exact.filter(|p| *p <= 1 << 53) {
                let p = if base < 0.0 && e % 2 == 1 { -p } else { p };
                assert!(
                    same(got, p as f64),
                    "{base} ** {exponent} = {got}, want {p}"
                );
            }
        }
    }
}

const NUMERIC_OPS: [NumericOp; 9] = [
    NumericOp::Div,
    NumericOp::Rem,
    NumericOp::Exp,
    NumericOp::BitAnd,
    NumericOp::BitOr,
    NumericOp::BitXor,
    NumericOp::Shl,
    NumericOp::Shr,
    NumericOp::UShr,
];

const UNARY_OPS: [UnaryOp; 6] = [
    UnaryOp::ToNumber,
    UnaryOp::ToNumeric,
    UnaryOp::Negate,
    UnaryOp::BitNot,
    UnaryOp::Inc,
    UnaryOp::Dec,
];

fn check_binary(a: f64, b: f64) {
    assert_eq!(to_uint32(a), ref_uint32(a), "ToUint32({a})");
    assert_eq!(to_int32(a), ref_int32(a), "ToInt32({a})");

    let (ia, ib) = (ref_int32(a), ref_int32(b));
    let count = ref_uint32(b) & 31;
    for op in NUMERIC_OPS {
        let got = numeric(op, a, b);
        let want = match op {
            NumericOp::Div => a / b,
            NumericOp::Rem => ref_rem(a, b),
            NumericOp::Exp => {
                check_exp(a, b);
                got
            }
            NumericOp::BitAnd => f64::from(ia & ib),
            NumericOp::BitOr => f64::from(ia | ib),
            NumericOp::BitXor => f64::from(ia ^ ib),
            NumericOp::Shl => f64::from(((ia as u32) << count) as i32),
            NumericOp::Shr => f64::from(ia >> count),
            NumericOp::UShr => f64::from((ia as u32) >> count),
        };
        assert!(same(got, want), "{op:?}({a}, {b}) = {got}, want {want}");
    }

    // IsLessThan with undefined for NaN: `a > b` is IsLessThan(b, a) is
    // true; `a <= b` is IsLessThan(b, a) is false (not undefined).
    let order = a.partial_cmp(&b);
    let greater = order == Some(Ordering::Greater);
    let less = order == Some(Ordering::Less);
    assert_eq!(compare(CompareOp::Greater, a, b), greater, "{a} > {b}");
    assert_eq!(
        compare(CompareOp::LessEq, a, b),
        order.is_some() && !greater,
        "{a} <= {b}"
    );
    assert_eq!(
        compare(CompareOp::GreaterEq, a, b),
        order.is_some() && !less,
        "{a} >= {b}"
    );
}

fn check_unary(a: f64) {
    for op in UNARY_OPS {
        let got = unary(op, a);
        let want = match op {
            UnaryOp::ToNumber | UnaryOp::ToNumeric => a,
            UnaryOp::Negate => f64::from_bits(a.to_bits() ^ (1 << 63)),
            UnaryOp::BitNot => f64::from(!ref_int32(a)),
            UnaryOp::Inc => a + 1.0,
            UnaryOp::Dec => a - 1.0,
        };
        assert!(same(got, want), "{op:?}({a}) = {got}, want {want}");
    }
}

/// The int32 fast paths agree with the double paths whenever they answer,
/// and decline only when they must.
fn check_int_paths(x: i32, y: i32) {
    let (a, b) = (f64::from(x), f64::from(y));
    for op in NUMERIC_OPS {
        let slow = Value::number(numeric(op, a, b));
        match numeric_int(op, x, y) {
            Some(r) => assert_eq!(
                Value::from_i32(r).to_bits(),
                slow.to_bits(),
                "{op:?}({x}, {y}): int path {r}, double path {:?}",
                slow.as_number()
            ),
            None => assert!(
                matches!(op, NumericOp::Div | NumericOp::Exp) || !slow.is_int32(),
                "{op:?}({x}, {y}): int path declined an int32 result"
            ),
        }
    }
    for op in UNARY_OPS {
        let slow = Value::number(unary(op, a));
        match unary_int(op, x) {
            Some(r) => assert_eq!(
                Value::from_i32(r).to_bits(),
                slow.to_bits(),
                "{op:?}({x}): int path {r}, double path {:?}",
                slow.as_number()
            ),
            None => assert!(
                !slow.is_int32(),
                "{op:?}({x}): int path declined an int32 result"
            ),
        }
    }
}

fuzz_target!(|data: &[u8]| {
    let mut data = data;
    let Some(a) = operand(&mut data) else {
        return;
    };
    let b = operand(&mut data).unwrap_or(a);
    check_binary(a, b);
    check_binary(b, a);
    check_unary(a);
    check_unary(b);
    check_int_paths(ref_int32(a), ref_int32(b));
    if let (Some(x), Some(y)) = (Value::number(a).as_int32(), Value::number(b).as_int32()) {
        check_int_paths(x, y);
    }
});
