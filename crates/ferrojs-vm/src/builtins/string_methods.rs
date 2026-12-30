//! `String.fromCharCode`, `String.fromCodePoint` and the
//! `String.prototype` methods that need no RegExp (ECMA-262 §22.1.2,
//! §22.1.3, Annex B §B.2.2), task 1.13e (D-076). Strings are worked on
//! as UTF-16 code units, as the spec defines them.

use ferrojs_bytecode::number;
use ferrojs_bytecode::{Completion, Thrown};
use ferrojs_value::Value;

use super::primitives::{to_integer_or_infinity, to_number};
use super::props::{self, keep, type_error, PropKey};
use super::{Builtin, ErrorType, WellKnown};
use crate::interp::{Interp, MAX_STRING_UNITS};

/// Runs one of this module's built-ins.
pub(super) fn call(it: &mut Interp<'_, '_>, b: Builtin, this: Value, args: &[Value]) -> Completion {
    let arg = |i: usize| args.get(i).copied().unwrap_or(Value::UNDEFINED);
    match b {
        Builtin::StringFromCharCode => {
            // Steps 1-3. Each code unit is ToUint16(? ToNumber(next)).
            let mut units = Vec::with_capacity(args.len());
            for &a in args {
                let x = to_number(it, a)?;
                units.push(number::to_uint32(x) as u16);
            }
            string(it, units)
        }
        Builtin::StringFromCodePoint => {
            let mut units = Vec::with_capacity(args.len());
            for &a in args {
                // Step 2b. Let nextCP be ? ToNumber(next).
                let cp = to_number(it, a)?;
                // Steps 2c-d. An integral number in 0..=0x10FFFF, else a
                // RangeError.
                if cp.trunc() != cp || !(0.0..=1_114_111.0).contains(&cp) {
                    return Err(it.throw_error(ErrorType::Range, "invalid code point"));
                }
                // Step 2e. UTF16EncodeCodePoint.
                push_code_point(&mut units, cp as u32);
                if units.len() > MAX_STRING_UNITS {
                    return Err(it.throw_error(ErrorType::Range, "invalid string length"));
                }
            }
            string(it, units)
        }
        Builtin::StringAt
        | Builtin::StringCharAt
        | Builtin::StringCharCodeAt
        | Builtin::StringCodePointAt
            if this.is_string() =>
        {
            unit_method(it, b, this, arg(0))
        }
        Builtin::StringSlice
        | Builtin::StringSubstring
        | Builtin::StringSubstr
        | Builtin::StringStartsWith
        | Builtin::StringEndsWith
        | Builtin::StringIncludes
        | Builtin::StringIndexOf
        | Builtin::StringLastIndexOf
            if this.is_string() =>
        {
            in_place(it, b, this, arg(0), arg(1))
        }
        _ => {
            // Every prototype method starts with RequireObjectCoercible
            // (this value) and ToString of it.
            let s = this_string(it, this)?;
            method(it, b, s, args, arg)
        }
    }
}

/// `at`, `charAt`, `charCodeAt` and `codePointAt` on a string `this`,
/// reading its units in place instead of copying it (the this value is
/// a primitive in a register, so it stays reachable).
fn unit_method(it: &mut Interp<'_, '_>, b: Builtin, this: Value, pos: Value) -> Completion {
    // Reachable whoever called (a register today; kept anyway).
    keep(it, this)?;
    let rel = to_integer_or_infinity(it, pos)?;
    // A rope is flattened once, so reading a unit doesn't copy it.
    it.flatten_value(this);
    let nogc = it.s.nogc();
    let cell = it.string_cell_of(this).expect("a string");
    let len = f64::from(crate::string::len(nogc, cell));
    let k = if b == Builtin::StringAt && rel < 0.0 {
        len + rel
    } else {
        rel
    };
    if k < 0.0 || k >= len {
        return match b {
            Builtin::StringCharAt => string(it, Vec::new()),
            Builtin::StringCharCodeAt => Ok(Value::number(f64::NAN)),
            _ => Ok(Value::UNDEFINED),
        };
    }
    let k = k as u32;
    let unit = |i: u32| crate::string::unit_at(nogc, cell, i).expect("below the length");
    let u = unit(k);
    match b {
        Builtin::StringCharCodeAt => Ok(Value::from_i32(i32::from(u))),
        Builtin::StringCodePointAt => {
            let mut cp = u32::from(u);
            if (0xD800..0xDC00).contains(&cp) && f64::from(k + 1) < len {
                let lo = u32::from(unit(k + 1));
                if (0xDC00..0xE000).contains(&lo) {
                    cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                }
            }
            Ok(Value::from_i32(cp as i32))
        }
        _ => string(it, vec![u]),
    }
}

/// The unit at `i` of string `this` (flat, `i` below its length).
fn unit_of(it: &Interp<'_, '_>, this: Value, i: usize) -> u16 {
    let nogc = it.s.nogc();
    let cell = it.string_cell_of(this).expect("a string");
    crate::string::unit_at(nogc, cell, i as u32).expect("below the length")
}

/// Units `a..b` of string `this` (flat): unit by unit for a short
/// range, else one bulk copy (much cheaper per unit).
fn range_of(it: &Interp<'_, '_>, this: Value, a: usize, b: usize) -> Vec<u16> {
    if b - a <= 32 {
        return (a..b).map(|i| unit_of(it, this, i)).collect();
    }
    let nogc = it.s.nogc();
    let cell = it.string_cell_of(this).expect("a string");
    crate::string::units(nogc, cell)[a..b].to_vec()
}

/// Position-taking methods on a string `this`, reading it in place
/// instead of copying it: ToString of a string has no effect, so the
/// arguments convert first (the same observable order); the receiver is
/// a primitive in a register, reachable and unchanged meanwhile.
fn in_place(it: &mut Interp<'_, '_>, b: Builtin, this: Value, a0: Value, a1: Value) -> Completion {
    // Reachable whoever called (a register today; kept anyway).
    keep(it, this)?;
    let cell_len = |it: &Interp<'_, '_>| {
        let nogc = it.s.nogc();
        crate::string::len(nogc, it.string_cell_of(this).expect("a string")) as f64
    };
    let len = cell_len(it);
    match b {
        Builtin::StringSlice | Builtin::StringSubstring | Builtin::StringSubstr => {
            let (from, to) = match b {
                Builtin::StringSlice => {
                    let start = relative(to_integer_or_infinity(it, a0)?, len);
                    let end = if a1.is_undefined() {
                        len
                    } else {
                        relative(to_integer_or_infinity(it, a1)?, len)
                    };
                    (start, end.max(start))
                }
                Builtin::StringSubstring => {
                    let start = to_integer_or_infinity(it, a0)?.clamp(0.0, len);
                    let end = if a1.is_undefined() {
                        len
                    } else {
                        to_integer_or_infinity(it, a1)?.clamp(0.0, len)
                    };
                    (start.min(end), start.max(end))
                }
                _ => {
                    let start = relative(to_integer_or_infinity(it, a0)?, len);
                    let length = if a1.is_undefined() {
                        len
                    } else {
                        to_integer_or_infinity(it, a1)?
                    };
                    let end = (start + length).min(len);
                    (start, end.max(start))
                }
            };
            it.flatten_value(this);
            let units = range_of(it, this, from as usize, to as usize);
            string(it, units)
        }
        Builtin::StringLastIndexOf => {
            // §22.1.3.11 steps 3-6: searchStr = ? ToString(searchString),
            // numPos = ? ToNumber(position); NaN means +∞.
            let search = props::to_string(it, a0)?;
            let num = to_number(it, a1)?;
            let pos = if num.is_nan() {
                f64::INFINITY
            } else {
                num.trunc()
            };
            let total = len as usize;
            let n = search.len();
            // Steps 7-10: start is pos clamped to 0..=len - searchLen; an
            // empty searchStr is found at start.
            let found = if n > total {
                None
            } else if n == 0 {
                Some(pos.clamp(0.0, len) as usize)
            } else {
                let last = (pos.clamp(0.0, len) as usize).min(total - n);
                it.flatten_value(this);
                // Step 11, from start down: a last window in place (a
                // near match costs no copy), then one bulk copy of the
                // units the remaining candidates cover.
                let window_low = last.saturating_sub(64);
                let near = (window_low..=last)
                    .rev()
                    .find(|&i| (0..n).all(|k| unit_of(it, this, i + k) == search[k]));
                match near {
                    Some(i) => Some(i),
                    None if window_low == 0 => None,
                    None => {
                        let head = range_of(it, this, 0, window_low - 1 + n);
                        last_index_of(&head, &search, window_low - 1)
                    }
                }
            };
            Ok(Value::number(found.map_or(-1.0, |i| i as f64)))
        }
        _ => {
            // startsWith, endsWith, includes: a RegExp is a TypeError.
            if b != Builtin::StringIndexOf && is_regexp(it, a0)? {
                return type_error(it, "the search string can't be a regular expression");
            }
            let search = props::to_string(it, a0)?;
            let n = search.len();
            let found: Option<usize> = match b {
                Builtin::StringEndsWith => {
                    let end = if a1.is_undefined() {
                        len
                    } else {
                        to_integer_or_infinity(it, a1)?.clamp(0.0, len)
                    } as usize;
                    it.flatten_value(this);
                    let ok =
                        end >= n && (0..n).all(|k| unit_of(it, this, end - n + k) == search[k]);
                    return Ok(Value::from_bool(ok));
                }
                Builtin::StringStartsWith => {
                    let start = to_integer_or_infinity(it, a1)?.clamp(0.0, len) as usize;
                    it.flatten_value(this);
                    let ok = start + n <= len as usize
                        && (0..n).all(|k| unit_of(it, this, start + k) == search[k]);
                    return Ok(Value::from_bool(ok));
                }
                _ => {
                    let pos = to_integer_or_infinity(it, a1)?.clamp(0.0, len) as usize;
                    it.flatten_value(this);
                    let total = len as usize;
                    if n == 0 {
                        Some(pos)
                    } else if n > total || pos > total - n {
                        None
                    } else {
                        // A first window in place (an early match costs no
                        // copy), then one bulk copy of the rest.
                        let window_end = (pos + 64).min(total - n);
                        let near = (pos..=window_end)
                            .find(|&i| (0..n).all(|k| unit_of(it, this, i + k) == search[k]));
                        match near {
                            Some(i) => Some(i),
                            None if window_end == total - n => None,
                            None => {
                                let from = window_end + 1;
                                let tail = range_of(it, this, from, total);
                                index_of(&tail, &search, 0).map(|i| i + from)
                            }
                        }
                    }
                }
            };
            Ok(match b {
                Builtin::StringIncludes => Value::from_bool(found.is_some()),
                _ => Value::number(found.map_or(-1.0, |i| i as f64)),
            })
        }
    }
}

/// `String.prototype` method `b` on `s`, the this value's ToString.
fn method(
    it: &mut Interp<'_, '_>,
    b: Builtin,
    s: Vec<u16>,
    args: &[Value],
    arg: impl Fn(usize) -> Value,
) -> Completion {
    let len = s.len() as f64;
    match b {
        Builtin::StringAt => {
            // Steps 4-7. Relative index, negative from the end.
            let rel = to_integer_or_infinity(it, arg(0))?;
            let k = if rel >= 0.0 { rel } else { len + rel };
            if k < 0.0 || k >= len {
                return Ok(Value::UNDEFINED);
            }
            string(it, vec![s[k as usize]])
        }
        Builtin::StringCharAt => {
            // Steps 3-6.
            let pos = to_integer_or_infinity(it, arg(0))?;
            if pos < 0.0 || pos >= len {
                return string(it, Vec::new());
            }
            string(it, vec![s[pos as usize]])
        }
        Builtin::StringCharCodeAt => {
            let pos = to_integer_or_infinity(it, arg(0))?;
            if pos < 0.0 || pos >= len {
                return Ok(Value::number(f64::NAN));
            }
            Ok(Value::from_i32(i32::from(s[pos as usize])))
        }
        Builtin::StringCodePointAt => {
            let pos = to_integer_or_infinity(it, arg(0))?;
            if pos < 0.0 || pos >= len {
                return Ok(Value::UNDEFINED);
            }
            // Step 6. CodePointAt(S, position).[[CodePoint]].
            let (cp, _) = code_point_at(&s, pos as usize);
            Ok(Value::from_i32(cp as i32))
        }
        Builtin::StringConcat => {
            // Steps 3-4. ToString of each argument, appended.
            let mut out = s;
            for &a in args {
                let next = props::to_string(it, a)?;
                if out.len() + next.len() > MAX_STRING_UNITS {
                    return Err(it.throw_error(ErrorType::Range, "invalid string length"));
                }
                out.extend(next);
            }
            string(it, out)
        }
        Builtin::StringEndsWith | Builtin::StringStartsWith | Builtin::StringIncludes => {
            // Steps 3-5. A RegExp argument is a TypeError (IsRegExp).
            if is_regexp(it, arg(0))? {
                return type_error(it, "the search string can't be a regular expression");
            }
            let search = props::to_string(it, arg(0))?;
            let found = match b {
                Builtin::StringEndsWith => {
                    // Steps 6-8. end = len, or clamp(ToIntegerOrInfinity).
                    let end = if arg(1).is_undefined() {
                        len
                    } else {
                        to_integer_or_infinity(it, arg(1))?.clamp(0.0, len)
                    } as usize;
                    // Steps 9-13.
                    end >= search.len() && s[end - search.len()..end] == search[..]
                }
                Builtin::StringStartsWith => {
                    let start = to_integer_or_infinity(it, arg(1))?.clamp(0.0, len) as usize;
                    start + search.len() <= s.len() && s[start..start + search.len()] == search[..]
                }
                _ => {
                    let start = to_integer_or_infinity(it, arg(1))?.clamp(0.0, len) as usize;
                    index_of(&s, &search, start).is_some()
                }
            };
            Ok(Value::from_bool(found))
        }
        Builtin::StringIndexOf => {
            // Steps 3-7.
            let search = props::to_string(it, arg(0))?;
            let pos = to_integer_or_infinity(it, arg(1))?.clamp(0.0, len) as usize;
            Ok(Value::number(
                index_of(&s, &search, pos).map_or(-1.0, |i| i as f64),
            ))
        }
        Builtin::StringLastIndexOf => {
            // Steps 3-10.
            let search = props::to_string(it, arg(0))?;
            let num = to_number(it, arg(1))?;
            let pos = if num.is_nan() {
                f64::INFINITY
            } else {
                num.trunc()
            };
            let start = pos.clamp(0.0, len) as usize;
            let found = if search.len() > s.len() {
                None
            } else if search.is_empty() {
                Some(start)
            } else {
                last_index_of(&s, &search, start.min(s.len() - search.len()))
            };
            Ok(Value::number(found.map_or(-1.0, |i| i as f64)))
        }
        Builtin::StringIsWellFormed => Ok(Value::from_bool(String::from_utf16(&s).is_ok())),
        Builtin::StringToWellFormed => {
            // Lone surrogates become U+FFFD.
            let out: Vec<u16> = char::decode_utf16(s.iter().copied())
                .flat_map(|r| {
                    let c = r.unwrap_or('\u{FFFD}');
                    let mut buf = [0u16; 2];
                    c.encode_utf16(&mut buf).to_vec()
                })
                .collect();
            string(it, out)
        }
        Builtin::StringPadEnd | Builtin::StringPadStart => {
            // StringPaddingBuiltinsImpl: ? ToLength(maxLength).
            let max = to_length(it, arg(0))?;
            // StringPad steps 2-3. Nothing to do if maxLength <= len.
            if max <= len {
                return string(it, s);
            }
            // Step 3-4. The filler: " ", or ? ToString(fillString).
            let fill = if arg(1).is_undefined() {
                vec![u16::from(b' ')]
            } else {
                props::to_string(it, arg(1))?
            };
            if fill.is_empty() {
                return string(it, s);
            }
            if max > MAX_STRING_UNITS as f64 {
                return Err(it.throw_error(ErrorType::Range, "invalid string length"));
            }
            // Steps 5-7.
            let fill_len = max as usize - s.len();
            let filler: Vec<u16> = fill.iter().copied().cycle().take(fill_len).collect();
            let out = if b == Builtin::StringPadStart {
                [filler, s].concat()
            } else {
                [s, filler].concat()
            };
            string(it, out)
        }
        Builtin::StringRepeat => {
            // Steps 3-5. n: ToIntegerOrInfinity, a RangeError if negative
            // or infinite.
            let n = to_integer_or_infinity(it, arg(0))?;
            if n < 0.0 || n.is_infinite() {
                return Err(it.throw_error(ErrorType::Range, "invalid count value"));
            }
            // Step 6. Zero repetitions: the empty String.
            if n == 0.0 || s.is_empty() {
                return string(it, Vec::new());
            }
            if n * len > MAX_STRING_UNITS as f64 {
                return Err(it.throw_error(ErrorType::Range, "invalid string length"));
            }
            string(it, s.repeat(n as usize))
        }
        Builtin::StringSlice => {
            // Steps 3-12.
            let start = relative(to_integer_or_infinity(it, arg(0))?, len);
            let end = if arg(1).is_undefined() {
                len
            } else {
                relative(to_integer_or_infinity(it, arg(1))?, len)
            };
            if start >= end {
                return string(it, Vec::new());
            }
            string(it, s[start as usize..end as usize].to_vec())
        }
        Builtin::StringSubstring => {
            // Steps 3-10. Clamp both, then the smaller first.
            let start = to_integer_or_infinity(it, arg(0))?.clamp(0.0, len);
            let end = if arg(1).is_undefined() {
                len
            } else {
                to_integer_or_infinity(it, arg(1))?.clamp(0.0, len)
            };
            let (from, to) = (start.min(end) as usize, start.max(end) as usize);
            string(it, s[from..to].to_vec())
        }
        Builtin::StringSubstr => {
            // Annex B §B.2.2.1 steps 3-11.
            let start = relative(to_integer_or_infinity(it, arg(0))?, len);
            let length = if arg(1).is_undefined() {
                len
            } else {
                to_integer_or_infinity(it, arg(1))?
            };
            let end = (start + length).min(len);
            if start >= end {
                return string(it, Vec::new());
            }
            string(it, s[start as usize..end as usize].to_vec())
        }
        Builtin::StringToLowerCase | Builtin::StringToLocaleLowerCase => {
            string(it, map_case(&s, false))
        }
        Builtin::StringToUpperCase | Builtin::StringToLocaleUpperCase => {
            string(it, map_case(&s, true))
        }
        Builtin::StringTrim => string(it, trim(&s, true, true)),
        Builtin::StringTrimStart => string(it, trim(&s, true, false)),
        Builtin::StringTrimEnd => string(it, trim(&s, false, true)),
        _ => unreachable!("not a String built-in"),
    }
}

/// `String.prototype.split(separator, limit)` (§22.1.3.23), which
/// starts with the separator's `@@split` before converting `this`.
pub(super) fn split(it: &mut Interp<'_, '_>, this: Value, args: &[Value]) -> Completion {
    let arg = |i: usize| args.get(i).copied().unwrap_or(Value::UNDEFINED);
    let (separator, limit) = (arg(0), arg(1));
    // Step 1. Let O be ? RequireObjectCoercible(this value).
    if this.is_undefined() || this.is_null() {
        return Err(it.error(ferrojs_bytecode::ErrorKind::NullishBase));
    }
    // Step 2. If separator is an Object (the current draft; ES2025 said
    // "neither undefined nor null"), its @@split method, if any, decides.
    if !separator.is_undefined() && !separator.is_null() {
        if let Some(f) = get_method(it, separator, WellKnown::Split)? {
            keep(it, f)?;
            return it.call_value(f, separator, &[this, limit]);
        }
    }
    // Step 3. Let S be ? ToString(O).
    let s = props::to_string(it, this)?;
    // Step 4. lim: 2^32 - 1 if undefined, else ℝ(? ToUint32(limit)).
    let lim = if limit.is_undefined() {
        u32::MAX
    } else {
        number::to_uint32(to_number(it, limit)?)
    };
    // Step 5. Let R be ? ToString(separator).
    let r = props::to_string(it, separator)?;
    // Step 6. lim = 0: an empty array.
    let out = props::create_array(it, &[])?;
    keep(it, out)?;
    if lim == 0 {
        return Ok(out);
    }
    let mut n = 0u32;
    let mut push = |it: &mut Interp<'_, '_>, piece: &[u16]| -> Result<bool, Thrown> {
        let v = it.make_string(piece)?;
        props::create_data_property_or_throw(it, out, PropKey::Index(n), v)?;
        n += 1;
        Ok(n == lim)
    };
    // Step 7. Separator undefined: one element, S.
    if separator.is_undefined() {
        push(it, &s)?;
        return Ok(out);
    }
    // Step 8-9. An empty S: [S] unless R is empty too.
    if s.is_empty() {
        if !r.is_empty() {
            push(it, &s)?;
        }
        return Ok(out);
    }
    // Step 10. An empty R: one element per code unit.
    if r.is_empty() {
        for i in 0..s.len() {
            if push(it, &s[i..i + 1])? {
                break;
            }
        }
        return Ok(out);
    }
    // Steps 11-14. The pieces between occurrences of R.
    let mut p = 0;
    let mut q = index_of(&s, &r, 0);
    while let Some(i) = q {
        if push(it, &s[p..i])? {
            return Ok(out);
        }
        p = i + r.len();
        q = index_of(&s, &r, p);
    }
    push(it, &s[p..])?;
    Ok(out)
}

/// RequireObjectCoercible(this value), then ? ToString of it.
fn this_string(it: &mut Interp<'_, '_>, this: Value) -> Result<Vec<u16>, Thrown> {
    if this.is_undefined() || this.is_null() {
        return Err(it.error(ferrojs_bytecode::ErrorKind::NullishBase));
    }
    props::to_string(it, this)
}

fn string(it: &mut Interp<'_, '_>, units: Vec<u16>) -> Completion {
    if units.len() > MAX_STRING_UNITS {
        return Err(it.throw_error(ErrorType::Range, "invalid string length"));
    }
    it.make_string(&units)
}

/// A relative index (negative from the end) clamped to `0..=len`.
fn relative(rel: f64, len: f64) -> f64 {
    if rel < 0.0 {
        (len + rel).max(0.0)
    } else {
        rel.min(len)
    }
}

/// ToLength (§7.1.20).
fn to_length(it: &mut Interp<'_, '_>, v: Value) -> Result<f64, Thrown> {
    let len = to_integer_or_infinity(it, v)?;
    Ok(len.clamp(0.0, 9007199254740991.0))
}

/// StringIndexOf (§6.1.4.1): the first index `>= from` where `search`
/// occurs in `s`. Linear in both lengths (Knuth-Morris-Pratt for
/// needles past a few units).
fn index_of(s: &[u16], search: &[u16], from: usize) -> Option<usize> {
    if search.is_empty() {
        return (from <= s.len()).then_some(from);
    }
    if search.len() > s.len() || from > s.len() - search.len() {
        return None;
    }
    if search.len() <= 4 {
        return (from..=s.len() - search.len()).find(|&i| s[i..i + search.len()] == search[..]);
    }
    let fail = failure(search);
    let mut q = 0;
    for (i, &c) in s.iter().enumerate().skip(from) {
        while q > 0 && search[q] != c {
            q = fail[q - 1];
        }
        if search[q] == c {
            q += 1;
        }
        if q == search.len() {
            return Some(i + 1 - q);
        }
    }
    None
}

/// The last index `<= last` where `search` occurs in `s` (`search` not
/// empty, `last + search.len() <= s.len()`). Scans `s` backwards in place
/// and stops at the first match from the end, so the cost is the distance
/// searched, not the length of `s` (Knuth-Morris-Pratt on the reversed
/// needle for needles past a few units).
fn last_index_of(s: &[u16], search: &[u16], last: usize) -> Option<usize> {
    let n = search.len();
    if n <= 4 {
        return (0..=last).rev().find(|&i| s[i..i + n] == search[..]);
    }
    let rn: Vec<u16> = search.iter().rev().copied().collect();
    let fail = failure(&rn);
    let mut q = 0;
    for i in (0..last + n).rev() {
        let c = s[i];
        while q > 0 && rn[q] != c {
            q = fail[q - 1];
        }
        if rn[q] == c {
            q += 1;
        }
        if q == n {
            // The reversed match ends at `i`: the match is `i..i + n`.
            return Some(i);
        }
    }
    None
}

/// The KMP failure function of `p`.
fn failure(p: &[u16]) -> Vec<usize> {
    let mut f = vec![0; p.len()];
    let mut k = 0;
    for i in 1..p.len() {
        while k > 0 && p[k] != p[i] {
            k = f[k - 1];
        }
        if p[k] == p[i] {
            k += 1;
        }
        f[i] = k;
    }
    f
}

/// CodePointAt (§11.1.4): the code point at `i` and its length in code
/// units (a lone surrogate is itself).
fn code_point_at(s: &[u16], i: usize) -> (u32, usize) {
    let first = u32::from(s[i]);
    if (0xD800..0xDC00).contains(&first) {
        if let Some(&second) = s.get(i + 1) {
            let second = u32::from(second);
            if (0xDC00..0xE000).contains(&second) {
                return (0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00), 2);
            }
        }
    }
    (first, 1)
}

fn push_code_point(units: &mut Vec<u16>, cp: u32) {
    if cp < 0x10000 {
        units.push(cp as u16);
    } else {
        let c = cp - 0x10000;
        units.push(0xD800 + (c >> 10) as u16);
        units.push(0xDC00 + (c & 0x3FF) as u16);
    }
}

/// The full Unicode case mapping of `s` (lower or upper), code point by
/// code point, lone surrogates kept (§22.1.3.28, §22.1.3.30). A final
/// sigma lowers to ς as Unicode's SpecialCasing says.
fn map_case(s: &[u16], upper: bool) -> Vec<u16> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let (cp, n) = code_point_at(s, i);
        match char::from_u32(cp) {
            Some('Σ') if !upper && final_sigma(s, i) => out.push(0x03C2),
            Some(c) => {
                let mut buf = [0u16; 2];
                if upper {
                    for m in c.to_uppercase() {
                        out.extend_from_slice(m.encode_utf16(&mut buf));
                    }
                } else {
                    for m in c.to_lowercase() {
                        out.extend_from_slice(m.encode_utf16(&mut buf));
                    }
                }
            }
            None => out.push(cp as u16),
        }
        i += n;
    }
    out
}

/// Unicode's Final_Sigma condition for the Σ at `i` (SpecialCasing):
/// before it, skipping Case_Ignorable code points, a Cased one; after
/// it, skipping them likewise, none. Scans only as far as it must.
fn final_sigma(s: &[u16], i: usize) -> bool {
    use super::unicode_case::{contains, CASE_IGNORABLE};
    let ignorable = |c: u32| contains(&CASE_IGNORABLE, c);
    // Cased = Lowercase ∪ Uppercase ∪ Lt; a titlecase letter is the one
    // that changes under both mappings without being either.
    let cased = |c: u32| {
        char::from_u32(c).is_some_and(|ch| {
            ch.is_lowercase()
                || ch.is_uppercase()
                || (ch.to_lowercase().ne(std::iter::once(ch))
                    && ch.to_uppercase().ne(std::iter::once(ch)))
        })
    };
    // Backward: the code point ending at `j`.
    let mut j = i;
    let before = loop {
        if j == 0 {
            break false;
        }
        let mut c = u32::from(s[j - 1]);
        let mut n = 1;
        if (0xDC00..0xE000).contains(&c) && j >= 2 {
            let hi = u32::from(s[j - 2]);
            if (0xD800..0xDC00).contains(&hi) {
                c = 0x10000 + ((hi - 0xD800) << 10) + (c - 0xDC00);
                n = 2;
            }
        }
        j -= n;
        if !ignorable(c) {
            break cased(c);
        }
    };
    if !before {
        return false;
    }
    let mut k = i + 1;
    while k < s.len() {
        let (c, n) = code_point_at(s, k);
        k += n;
        if !ignorable(c) {
            return !cased(c);
        }
    }
    true
}

/// TrimString (§22.1.3.32.1): WhiteSpace and LineTerminators off the
/// start and/or end.
fn trim(s: &[u16], start: bool, end: bool) -> Vec<u16> {
    let space = |u: &u16| char::from_u32(u32::from(*u)).is_some_and(number::is_js_whitespace);
    let mut a = 0;
    let mut b = s.len();
    if start {
        while a < b && space(&s[a]) {
            a += 1;
        }
    }
    if end {
        while b > a && space(&s[b - 1]) {
            b -= 1;
        }
    }
    s[a..b].to_vec()
}

/// GetMethod(`v`, well-known symbol `w`) (§7.3.11) for an object `v`:
/// `None` for a primitive (the callers only look on objects, as the
/// current draft says) or an undefined or null method, a TypeError if
/// not callable.
fn get_method(it: &mut Interp<'_, '_>, v: Value, w: WellKnown) -> Result<Option<Value>, Thrown> {
    if props::object_of(it, v).is_none() {
        return Ok(None);
    }
    let sym = super::symbol::well_known(it, w);
    let key = PropKey::Symbol(
        crate::symbol::of_value(it.s.nogc(), sym)
            .expect("a symbol")
            .offset(),
    );
    let f = props::get(it, v, key, v)?;
    if f.is_undefined() || f.is_null() {
        return Ok(None);
    }
    if !props::is_callable(it, f) {
        return type_error(it, "the method is not a function");
    }
    Ok(Some(f))
}

/// IsRegExp (§7.2.6): an object whose `@@match` is truthy (no RegExp
/// objects exist yet, so `[[RegExpMatcher]]` never decides).
fn is_regexp(it: &mut Interp<'_, '_>, v: Value) -> Result<bool, Thrown> {
    if props::object_of(it, v).is_none() {
        return Ok(false);
    }
    let sym = super::symbol::well_known(it, WellKnown::Match);
    let key = PropKey::Symbol(
        crate::symbol::of_value(it.s.nogc(), sym)
            .expect("a symbol")
            .offset(),
    );
    let m = props::get(it, v, key, v)?;
    Ok(!m.is_undefined() && props::to_boolean(it, m))
}

/// `String.prototype`'s methods of this module, with names and lengths.
const METHODS: [(Builtin, &str, u32); 26] = [
    (Builtin::StringAt, "at", 1),
    (Builtin::StringCharAt, "charAt", 1),
    (Builtin::StringCharCodeAt, "charCodeAt", 1),
    (Builtin::StringCodePointAt, "codePointAt", 1),
    (Builtin::StringConcat, "concat", 1),
    (Builtin::StringEndsWith, "endsWith", 1),
    (Builtin::StringIncludes, "includes", 1),
    (Builtin::StringIndexOf, "indexOf", 1),
    (Builtin::StringIsWellFormed, "isWellFormed", 0),
    (Builtin::StringLastIndexOf, "lastIndexOf", 1),
    (Builtin::StringPadEnd, "padEnd", 1),
    (Builtin::StringPadStart, "padStart", 1),
    (Builtin::StringRepeat, "repeat", 1),
    (Builtin::StringSlice, "slice", 2),
    (Builtin::StringSplit, "split", 2),
    (Builtin::StringStartsWith, "startsWith", 1),
    (Builtin::StringSubstr, "substr", 2),
    (Builtin::StringSubstring, "substring", 2),
    (Builtin::StringToLocaleLowerCase, "toLocaleLowerCase", 0),
    (Builtin::StringToLocaleUpperCase, "toLocaleUpperCase", 0),
    (Builtin::StringToLowerCase, "toLowerCase", 0),
    (Builtin::StringToUpperCase, "toUpperCase", 0),
    (Builtin::StringToWellFormed, "toWellFormed", 0),
    (Builtin::StringTrim, "trim", 0),
    (Builtin::StringTrimEnd, "trimEnd", 0),
    (Builtin::StringTrimStart, "trimStart", 0),
];

/// Installs `fromCharCode`, `fromCodePoint` and the methods on
/// `String` and `String.prototype`; `trimLeft` and `trimRight` are the
/// same functions as `trimStart` and `trimEnd` (Annex B §B.2.2.15-16).
pub(super) fn install(
    s: &mut ferrojs_core::gc::Scope<'_>,
    tables: &mut crate::Tables,
    intr: &crate::interp::Intrinsics,
    string: &ferrojs_core::gc::Global<crate::Object>,
    proto: &ferrojs_core::gc::Global<crate::Object>,
) -> Result<(), ()> {
    use super::{define_value, new_builtin, value_of, METHOD};
    for (b, name) in [
        (Builtin::StringFromCharCode, "fromCharCode"),
        (Builtin::StringFromCodePoint, "fromCodePoint"),
    ] {
        let f = new_builtin(s, tables, intr, b, name, 1, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, string, name, fv, METHOD)?;
    }
    for (b, name, length) in METHODS {
        let f = new_builtin(s, tables, intr, b, name, length, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, proto, name, fv, METHOD)?;
        let alias = match b {
            Builtin::StringTrimStart => "trimLeft",
            Builtin::StringTrimEnd => "trimRight",
            _ => continue,
        };
        define_value(s, tables, proto, alias, fv, METHOD)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{index_of, last_index_of};

    /// The last start `<= last` of `search` in `s`, by brute force.
    fn naive_last(s: &[u16], search: &[u16], last: usize) -> Option<usize> {
        (0..=last)
            .rev()
            .find(|&i| s[i..i + search.len()] == search[..])
    }

    fn units(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn last_index_of_matches_brute_force() {
        let hay = units("abaabaabaababaabaabaaabaabaababaabaaba-xyzxyzzxyzxyzxyz");
        let needles = [
            "a",
            "ab",
            "aba",
            "abaa",
            "abaab",
            "baaba",
            "abaabaab",
            "aabaababa",
            "xyzxyz",
            "zxyzx",
            "xyzxyzxyz",
            "q",
            "qqqqqq",
            "-xyzx",
        ];
        for needle in needles {
            let n = units(needle);
            for last in 0..=hay.len() - n.len() {
                assert_eq!(
                    last_index_of(&hay, &n, last),
                    naive_last(&hay, &n, last),
                    "{needle:?} at or before {last}"
                );
            }
        }
    }

    #[test]
    fn last_index_of_agrees_with_index_of_on_one_match() {
        let mut hay = vec![u16::from(b'x'); 500];
        let needle = units("needle");
        hay.splice(123..123, needle.iter().copied());
        let last = hay.len() - needle.len();
        assert_eq!(last_index_of(&hay, &needle, last), Some(123));
        assert_eq!(index_of(&hay, &needle, 0), Some(123));
        assert_eq!(last_index_of(&hay, &needle, 122), None);
        assert_eq!(last_index_of(&hay, &needle, 123), Some(123));
    }
}
