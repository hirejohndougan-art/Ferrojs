//! Number-to-string conversions of `Number.prototype` (ECMA-262
//! §21.1.3): `toFixed`, `toExponential`, `toPrecision` and `toString`
//! with a radix, task 1.13d (D-075). Pure functions on `f64`.
//!
//! The decimal ones work on the exact decimal expansion of the double
//! (every finite double has one, at most 767 significant digits), taken
//! from Rust's formatter at a precision past that, then round half up as
//! the spec asks ("if there are two such n, pick the larger n").

/// The significant decimal digits of finite `x > 0` (no trailing zeros)
/// and the decimal exponent of the first: `x = d0.d1d2… × 10^exp`.
fn exact_digits(x: f64) -> (Vec<u8>, i32) {
    exact_digits_up_to(x, 800)
}

/// Digits of `x` as [`exact_digits`] gives them, exact at least through
/// index `n`, without formatting the whole expansion: a shorter format
/// rounds only at its end, and that can only reach index `n` through a
/// run of 9s that it turns into (stripped) zeros. So when a nonzero digit
/// remains after index `n`, the first `n + 1` are exact; otherwise the
/// full expansion decides.
fn digits_for(x: f64, n: usize) -> (Vec<u8>, i32) {
    let prec = n + 24;
    if prec >= 800 {
        return exact_digits(x);
    }
    let (d, e) = exact_digits_up_to(x, prec);
    if d.len() > n + 1 {
        return (d, e);
    }
    exact_digits(x)
}

fn exact_digits_up_to(x: f64, prec: usize) -> (Vec<u8>, i32) {
    debug_assert!(x.is_finite() && x > 0.0);
    let text = format!("{:.prec$e}", x);
    let (mantissa, exp) = text.split_once('e').expect("exponent form");
    let mut digits: Vec<u8> = mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| b - b'0')
        .collect();
    while digits.len() > 1 && digits.last() == Some(&0) {
        digits.pop();
    }
    (digits, exp.parse().expect("an integer exponent"))
}

/// The shortest digits that round-trip to `x > 0` and their exponent
/// (what Number::toString uses).
fn shortest_digits(x: f64) -> (Vec<u8>, i32) {
    let text = format!("{:e}", x);
    let (mantissa, exp) = text.split_once('e').expect("exponent form");
    let digits = mantissa
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| b - b'0')
        .collect();
    (digits, exp.parse().expect("an integer exponent"))
}

/// `digits` (exponent `exp`) rounded half up to `n` significant digits:
/// the digits (exactly `n`, or one more `1` followed by zeros when the
/// rounding carried, with the exponent raised) and the exponent.
fn round_to(digits: &[u8], exp: i32, n: usize) -> (Vec<u8>, i32) {
    let mut out: Vec<u8> = digits.iter().copied().take(n).collect();
    out.resize(n, 0);
    if digits.get(n).is_some_and(|&d| d >= 5) {
        let mut i = n;
        loop {
            if i == 0 {
                out.insert(0, 1);
                out.truncate(n.max(1));
                return (out, exp + 1);
            }
            i -= 1;
            if out[i] == 9 {
                out[i] = 0;
            } else {
                out[i] += 1;
                break;
            }
        }
    }
    (out, exp)
}

fn digit_string(d: &[u8]) -> String {
    d.iter().map(|&b| char::from(b'0' + b)).collect()
}

/// `x.toFixed(f)` steps 6-12 for finite `x` with `|x| < 10^21` and
/// `0 <= f <= 100`.
pub(super) fn to_fixed(x: f64, f: usize) -> String {
    let (sign, x) = if x < 0.0 { ("-", -x) } else { ("", x) };
    // Step 10a. Let n be the integer for which n / 10^f - x is closest to
    // zero (the larger on a tie); m its digits.
    let m = if x == 0.0 {
        "0".to_owned()
    } else {
        // Digits of n: those of x down to the f-th fraction digit (the
        // exponent from a short look first).
        let (_, e0) = digits_for(x, 1);
        let need = (e0 + 2 + f as i32).max(1) as usize;
        let (digits, exp) = digits_for(x, need);
        let keep = exp + 1 + f as i32;
        if keep < 0 {
            "0".to_owned()
        } else {
            let (r, e) = round_to(&digits, exp, keep as usize);
            let keep_after = (e + 1 + f as i32) as usize;
            let mut s = digit_string(&r);
            // A carry adds a digit; zeros fill to the integer's length.
            while s.len() < keep_after {
                s.push('0');
            }
            s.truncate(keep_after);
            let trimmed = s.trim_start_matches('0');
            if trimmed.is_empty() {
                "0".to_owned()
            } else {
                trimmed.to_owned()
            }
        }
    };
    // Steps 10b-11. With a fraction: at least f+1 digits, a point before
    // the last f.
    let body = if f == 0 {
        m
    } else {
        let padded = format!("{:0>width$}", m, width = f + 1);
        let (a, b) = padded.split_at(padded.len() - f);
        format!("{a}.{b}")
    };
    format!("{sign}{body}")
}

/// `x.toExponential(fd)` steps 7-13 for finite `x`: `fd` fraction digits,
/// or as many as needed to tell `x` apart for `None`.
pub(super) fn to_exponential(x: f64, fd: Option<usize>) -> String {
    let (sign, x) = if x < 0.0 { ("-", -x) } else { ("", x) };
    let (digits, e) = if x == 0.0 {
        (vec![0; fd.unwrap_or(0) + 1], 0)
    } else {
        match fd {
            None => shortest_digits(x),
            Some(f) => {
                let (d, exp) = digits_for(x, f + 1);
                round_to(&d, exp, f + 1)
            }
        }
    };
    let m = digit_string(&digits);
    let (a, b) = m.split_at(1);
    let mantissa = if b.is_empty() {
        a.to_owned()
    } else {
        format!("{a}.{b}")
    };
    let exp_sign = if e < 0 { '-' } else { '+' };
    format!("{sign}{mantissa}e{exp_sign}{}", e.abs())
}

/// `x.toPrecision(p)` steps 7-13 for finite `x` and `1 <= p <= 100`.
pub(super) fn to_precision(x: f64, p: usize) -> String {
    let (sign, x) = if x < 0.0 { ("-", -x) } else { ("", x) };
    let (digits, e) = if x == 0.0 {
        (vec![0; p], 0)
    } else {
        let (d, exp) = digits_for(x, p);
        round_to(&d, exp, p)
    };
    let m = digit_string(&digits);
    // Step 10c. Exponential notation for e < -6 or e >= p.
    let body = if e < -6 || e >= p as i32 {
        let (a, b) = m.split_at(1);
        let mantissa = if b.is_empty() {
            a.to_owned()
        } else {
            format!("{a}.{b}")
        };
        let exp_sign = if e < 0 { '-' } else { '+' };
        format!("{mantissa}e{exp_sign}{}", e.abs())
    } else if e == p as i32 - 1 {
        // Step 11. All digits before the point.
        m
    } else if e >= 0 {
        // Step 12. A point after e+1 digits.
        let (a, b) = m.split_at(e as usize + 1);
        format!("{a}.{b}")
    } else {
        // Step 13. "0." and -(e+1) zeros, then the digits.
        format!("0.{}{m}", "0".repeat((-(e + 1)) as usize))
    };
    format!("{sign}{body}")
}

/// `x.toString(radix)` for finite `x` and `2 <= radix <= 36`, radix not
/// 10: the integer part exactly, then fraction digits until they tell
/// `x` apart from its neighbours (the spec leaves the digits to the
/// implementation; this follows the usual shortest-within-half-an-ulp
/// approach).
pub(super) fn to_radix(x: f64, radix: u32) -> String {
    const CHARS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if x == 0.0 {
        return "0".to_owned();
    }
    let negative = x < 0.0;
    let x = x.abs();
    let r = f64::from(radix);
    let mut integer = x.floor();
    let mut fraction = x - integer;
    // Half the distance to the next double: digits past it can't change
    // which double the text reads back as.
    let next = f64::from_bits(x.to_bits() + 1);
    let mut delta = (0.5 * (next - x)).max(f64::from_bits(1));
    let mut frac_digits: Vec<u8> = Vec::new();
    if fraction >= delta {
        loop {
            fraction *= r;
            delta *= r;
            let digit = fraction.floor();
            frac_digits.push(digit as u8);
            fraction -= digit;
            if (fraction > 0.5 || (fraction == 0.5 && (digit as u8) & 1 == 1))
                && fraction + delta > 1.0
            {
                // Round up, carrying into the integer part if needed.
                loop {
                    match frac_digits.pop() {
                        None => {
                            integer += 1.0;
                            break;
                        }
                        Some(d) if u32::from(d) + 1 < radix => {
                            frac_digits.push(d + 1);
                            break;
                        }
                        Some(_) => {}
                    }
                }
                break;
            }
            if fraction < delta {
                break;
            }
        }
    }
    // The integer part: exact digits while it is an integer, zeros once
    // dividing would lose precision.
    let mut int_digits: Vec<u8> = Vec::new();
    while integer / r >= 2f64.powi(53) {
        integer = (integer / r).floor();
        int_digits.push(0);
    }
    loop {
        let rem = integer % r;
        int_digits.push(rem as u8);
        integer = (integer - rem) / r;
        if integer < 1.0 {
            break;
        }
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.extend(
        int_digits
            .iter()
            .rev()
            .map(|&d| char::from(CHARS[d as usize])),
    );
    if !frac_digits.is_empty() {
        out.push('.');
        out.extend(frac_digits.iter().map(|&d| char::from(CHARS[d as usize])));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed() {
        for (x, f, want) in [
            (1.005, 2, "1.00"),
            (0.5, 0, "1"),
            (2.5, 0, "3"),
            (1.45, 1, "1.4"),
            (1.55, 1, "1.6"),
            (123.456, 2, "123.46"),
            (0.0, 2, "0.00"),
            (-1.5, 0, "-2"),
            (0.000001, 2, "0.00"),
            (-0.0000001, 2, "-0.00"),
            (999.999, 2, "1000.00"),
            (0.0005, 3, "0.001"),
            (1e20, 2, "100000000000000000000.00"),
            (42.0, 0, "42"),
            (0.1, 20, "0.10000000000000000555"),
        ] {
            assert_eq!(to_fixed(x, f), want, "{x}.toFixed({f})");
        }
    }

    #[test]
    fn exponential() {
        for (x, f, want) in [
            (123456.0, Some(2), "1.23e+5"),
            (123456.0, None, "1.23456e+5"),
            (0.00015, Some(1), "1.5e-4"),
            (0.0, None, "0e+0"),
            (0.0, Some(2), "0.00e+0"),
            (-5.0, Some(0), "-5e+0"),
            (9.99, Some(1), "1.0e+1"),
            (1.0, None, "1e+0"),
            (25.0, Some(0), "3e+1"),
        ] {
            assert_eq!(to_exponential(x, f), want, "{x}.toExponential({f:?})");
        }
    }

    #[test]
    fn precision() {
        for (x, p, want) in [
            (123.456, 4, "123.5"),
            (0.000123, 2, "0.00012"),
            (123456.0, 2, "1.2e+5"),
            (1e-7, 1, "1e-7"),
            (0.0, 3, "0.00"),
            (99.99, 3, "100"),
            (99.99, 2, "1.0e+2"),
            (1.0, 1, "1"),
            (-1.5, 1, "-2"),
            (5e-7, 2, "5.0e-7"),
        ] {
            assert_eq!(to_precision(x, p), want, "{x}.toPrecision({p})");
        }
    }

    #[test]
    fn radix() {
        for (x, r, want) in [
            (255.0, 16, "ff"),
            (-255.0, 2, "-11111111"),
            (0.5, 2, "0.1"),
            (
                0.1,
                2,
                "0.0001100110011001100110011001100110011001100110011001101",
            ),
            (3.75, 16, "3.c"),
            (35.0, 36, "z"),
            (1e21, 16, "3635c9adc5dea00000"),
            (0.3, 3, "0.0220022002200220022002200220022002"),
        ] {
            assert_eq!(to_radix(x, r), want, "{x}.toString({r})");
        }
    }
}
