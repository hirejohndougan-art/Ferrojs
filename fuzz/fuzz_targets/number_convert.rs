//! Number ↔ string conversions (`ferrojs_bytecode::number`) against
//! references written separately here, so a shared mistake is unlikely:
//!
//! - `string_to_number` (StringToNumber, ECMA-262 §7.1.4.1.1) against a
//!   grammar matcher for StringNumericLiteral with the spec's whitespace
//!   list, decimal values from Rust's correctly rounded parser, and
//!   non-decimal values converted exactly to a decimal string first;
//! - `to_js_string` (Number::toString, §6.1.6.1.20) round-trips through
//!   `string_to_number`, picks the digits Note 2 asks for (closest of the
//!   shortest, the even one on an exact tie: a reference built here from
//!   the exact decimal expansion), and its layout matches Rust's
//!   shortest digits wherever those are the same;
//! - `array_index_of_number` and `array_index_of_units` agree with each
//!   other and with CanonicalNumericIndexString, so a property key names
//!   the same array index whether it arrives as a number or a string.
//!
//! The first byte picks the mode: an f64's bits, raw UTF-8 text, or text
//! built from a token alphabet that reaches the interesting grammar and
//! whitespace cases far faster than raw bytes do.
#![no_main]

use ferrojs_bytecode::number::{
    array_index_of_number, array_index_of_units, string_to_number, to_js_string, MAX_ARRAY_INDEX,
};
use libfuzzer_sys::fuzz_target;

/// WhiteSpace and LineTerminator code points (§12.2, §12.3): the listed
/// ones plus every Unicode category Zs code point.
const SPEC_WHITESPACE: &[char] = &[
    '\u{0009}', '\u{000B}', '\u{000C}', '\u{FEFF}', '\u{000A}', '\u{000D}', '\u{2028}', '\u{2029}',
    // Zs
    '\u{0020}', '\u{00A0}', '\u{1680}', '\u{2000}', '\u{2001}', '\u{2002}', '\u{2003}', '\u{2004}',
    '\u{2005}', '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}', '\u{200A}', '\u{202F}', '\u{205F}',
    '\u{3000}',
];

/// Tokens for the structured mode: grammar pieces, digits of every radix,
/// near-misses, and whitespace look-alikes that must not be trimmed
/// (U+0085 NEL, U+180E, U+200B).
const TOKENS: &[&str] = &[
    "0", "1", "7", "9", "a", "f", "F", "g", ".", "e", "E", "+", "-", "x", "X", "o", "O", "b", "B",
    "0x", "0o", "0b", "Infinity", "infinity", "Inf", "NaN", "_", "00000000", "ffffffff",
    "11111111", "99999999", " ", "\t", "\n", "\u{a0}", "\u{feff}", "\u{1680}", "\u{2000}",
    "\u{200a}", "\u{2028}", "\u{3000}", "\u{85}", "\u{180e}", "\u{200b}", "\u{0}", "\u{663}",
    "\u{ff10}",
];

fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}

/// Exact decimal string of the non-negative integer whose digits in
/// `radix` are `digits` (already validated), by schoolbook arithmetic in
/// base 10^9.
fn exact_decimal(digits: &str, radix: u32) -> String {
    const BASE: u64 = 1_000_000_000;
    let mut limbs: Vec<u64> = vec![0]; // little-endian, base 10^9
    for c in digits.chars() {
        let mut carry = u64::from(c.to_digit(radix).unwrap());
        for limb in &mut limbs {
            let v = *limb * u64::from(radix) + carry;
            *limb = v % BASE;
            carry = v / BASE;
        }
        while carry > 0 {
            limbs.push(carry % BASE);
            carry /= BASE;
        }
    }
    let mut out = limbs.last().unwrap().to_string();
    for limb in limbs.iter().rev().skip(1) {
        out.push_str(&format!("{limb:09}"));
    }
    out
}

/// StringToNumber as a grammar matcher (§7.1.4.1): trim, then
/// StrWhiteSpace? | NonDecimalIntegerLiteral | StrDecimalLiteral.
fn reference_string_to_number(text: &str) -> f64 {
    let t = text.trim_matches(|c| SPEC_WHITESPACE.contains(&c));
    if t.is_empty() {
        return 0.0;
    }
    let chars: Vec<char> = t.chars().collect();
    if chars.len() >= 2 && chars[0] == '0' {
        let radix = match chars[1] {
            'x' | 'X' => Some(16),
            'o' | 'O' => Some(8),
            'b' | 'B' => Some(2),
            _ => None,
        };
        if let Some(r) = radix {
            let digits = &chars[2..];
            // Only ASCII digits count: `char::is_digit` is ASCII-only.
            if digits.is_empty() || !digits.iter().all(|c| c.is_digit(r)) {
                return f64::NAN;
            }
            let digits: String = digits.iter().collect();
            return exact_decimal(&digits, r).parse::<f64>().unwrap();
        }
    }
    // StrDecimalLiteral: sign? (Infinity | digits [. digits?] | . digits)
    // with an optional exponent after a numeric part.
    let mut i = 0;
    if matches!(chars.first(), Some('+' | '-')) {
        i = 1;
    }
    let rest: String = chars[i..].iter().collect();
    if rest == "Infinity" {
        return if chars[0] == '-' {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let digit_run = |from: usize| {
        let mut j = from;
        while j < chars.len() && chars[j].is_ascii_digit() {
            j += 1;
        }
        j
    };
    let int_end = digit_run(i);
    let mut j = int_end;
    let mut frac_digits = 0;
    if j < chars.len() && chars[j] == '.' {
        let frac_end = digit_run(j + 1);
        frac_digits = frac_end - (j + 1);
        j = frac_end;
    }
    if int_end == i && frac_digits == 0 {
        return f64::NAN;
    }
    if j < chars.len() && matches!(chars[j], 'e' | 'E') {
        let mut k = j + 1;
        if k < chars.len() && matches!(chars[k], '+' | '-') {
            k += 1;
        }
        let exp_end = digit_run(k);
        if exp_end == k {
            return f64::NAN;
        }
        j = exp_end;
    }
    if j != chars.len() {
        return f64::NAN;
    }
    // Everything left is ASCII that Rust's parser reads the same way.
    t.parse::<f64>().unwrap()
}

fn check_string(text: &str) {
    let got = string_to_number(text);
    let want = reference_string_to_number(text);
    assert!(
        same(got, want),
        "StringToNumber({text:?}) = {got:?}, reference {want:?}"
    );
    // Surrounding whitespace never changes the value.
    let padded = format!("\u{3000} {text}\u{feff}\n");
    assert!(same(string_to_number(&padded), got), "padding {text:?}");

    // The string path of property keys: an array index exactly when the
    // string is canonical (ToString(ToNumber(s)) is s) and names an
    // integer in 0 ..= 2^32 − 2.
    let units: Vec<u16> = text.encode_utf16().collect();
    let canonical =
        !text.is_empty() && to_js_string(got) == text && got.fract() == 0.0 && got >= 0.0;
    let want_index =
        (canonical && got <= f64::from(MAX_ARRAY_INDEX) && text != "-0").then_some(got as u32);
    assert_eq!(
        array_index_of_units(&units),
        want_index,
        "array index of {text:?}"
    );
}

/// Significant digits of Rust's shortest round-trip positional form, and
/// the decimal exponent n with value = 0.d1d2... × 10^n.
fn shortest_digits(x: f64) -> (String, i32) {
    let s = format!("{}", x.abs());
    let (int, frac) = s.split_once('.').unwrap_or((&s, ""));
    let all = format!("{int}{frac}");
    let lead = all.len() - all.trim_start_matches('0').len();
    let digits = all.trim_matches('0').to_string();
    (digits, int.len() as i32 - lead as i32)
}

/// The digits Number::toString must pick for finite nonzero `x` (Note 2 of
/// §6.1.6.1.20), as `shortest_digits` gives them: of the `k`-digit
/// decimals that round-trip (`k` the shortest length, from Rust), the one
/// closest to `x`, and on an exact tie the even one. Closeness comes from
/// the exact decimal expansion (at most 767 significant digits).
fn note2_digits(x: f64) -> (String, i32) {
    let a = x.abs();
    let (rust, n) = shortest_digits(x);
    let k = rust.len();
    let exact = format!("{a:.1100e}");
    let (mantissa, exp) = exact.split_once('e').unwrap();
    let all: String = mantissa.chars().filter(|c| *c != '.').collect();
    if exp.parse::<i32>().unwrap() + 1 != n {
        // Rust's digits carried into a new leading digit (…999 → 1000…):
        // only one candidate has k digits there.
        return (rust, n);
    }
    let down = all[..k].to_string();
    let rest = &all[k..];
    let up = {
        let mut d: Vec<u8> = down.bytes().collect();
        let mut i = d.len();
        loop {
            if i == 0 {
                break None; // 10^k: not a k-digit candidate
            }
            i -= 1;
            if d[i] == b'9' {
                d[i] = b'0';
            } else {
                d[i] += 1;
                break Some(String::from_utf8(d).unwrap());
            }
        }
    };
    let reads_back = |d: &str| format!("0.{d}e{n}").parse::<f64>().unwrap() == a;
    let tail = rest.trim_end_matches('0');
    let prefer_up = match tail.cmp("5") {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        // Exactly half: the even one.
        std::cmp::Ordering::Equal => (down.as_bytes()[k - 1] - b'0') % 2 == 1,
    };
    let (first, second) = if prefer_up {
        (up.clone(), Some(down.clone()))
    } else {
        (Some(down.clone()), up.clone())
    };
    let pick = [first, second]
        .into_iter()
        .flatten()
        .find(|d| reads_back(d))
        .unwrap_or(rust.clone());
    (pick.trim_end_matches('0').to_string(), n)
}

/// The significant digits and exponent (value = 0.d1d2… × 10^n) that the
/// text `s` of a finite nonzero Number spells, whatever its layout.
fn layout_digits(s: &str) -> (String, i32) {
    let body = s.strip_prefix('-').unwrap_or(s);
    let (mantissa, exp) = body.split_once('e').unwrap_or((body, "0"));
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let all = format!("{int}{frac}");
    let lead = all.len() - all.trim_start_matches('0').len();
    let digits = all.trim_matches('0').to_string();
    let exp: i32 = exp.trim_start_matches('+').parse().unwrap();
    (digits, int.len() as i32 - lead as i32 + exp)
}

fn check_number(x: f64) {
    let s = to_js_string(x);
    let back = string_to_number(&s);
    let expect = if x == 0.0 { 0.0 } else { x };
    assert!(same(back, expect), "{x:?} -> {s:?} -> {back:?}");

    if x.is_finite() && x != 0.0 {
        let want = note2_digits(x);
        assert_eq!(layout_digits(&s), want, "Note 2 digits of {x:?} ({s:?})");
    }
    // Where Note 2 agrees with Rust's digits (all but exact ties), the
    // layout matches Rust's too.
    if x.is_finite() && x != 0.0 && note2_digits(x) == shortest_digits(x) {
        let a = x.abs();
        if (1e-6..1e21).contains(&a) {
            assert_eq!(s, format!("{x}"), "positional layout of {x:?}");
        } else {
            let (digits, n) = shortest_digits(x);
            let body = s.strip_prefix('-').unwrap_or(&s);
            assert_eq!(s.starts_with('-'), x < 0.0);
            let (mantissa, exp) = body.split_once('e').expect("exponent form");
            let want_mantissa = if digits.len() == 1 {
                digits.clone()
            } else {
                format!("{}.{}", &digits[..1], &digits[1..])
            };
            assert_eq!(mantissa, want_mantissa, "digits of {x:?}");
            let e = n - 1;
            assert_eq!(exp, format!("{}{}", if e < 0 { '-' } else { '+' }, e.abs()));
        }
    }

    // The number path of property keys agrees with the string path.
    let units: Vec<u16> = s.encode_utf16().collect();
    assert_eq!(
        array_index_of_number(x),
        array_index_of_units(&units),
        "array index of {x:?} ({s:?})"
    );
}

fuzz_target!(|data: &[u8]| {
    let Some((&mode, rest)) = data.split_first() else {
        return;
    };
    match mode % 4 {
        0 => {
            let mut bits = [0u8; 8];
            let n = rest.len().min(8);
            bits[..n].copy_from_slice(&rest[..n]);
            let x = f64::from_le_bytes(bits);
            check_number(x);
            // Neighbours and integer-valued numbers hit the layout edges.
            check_number(x.trunc());
            check_number(f64::from_bits(x.to_bits().wrapping_add(1)));
        }
        1 => {
            if let Ok(text) = std::str::from_utf8(rest) {
                check_string(text);
            }
        }
        _ => {
            let text: String = rest
                .iter()
                .take(256)
                .map(|&b| TOKENS[usize::from(b) % TOKENS.len()])
                .collect();
            check_string(&text);
        }
    }
});
