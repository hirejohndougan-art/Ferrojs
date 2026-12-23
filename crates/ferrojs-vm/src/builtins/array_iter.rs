//! `Array.prototype`'s callback methods (ECMA-262 §23.1.3): `every`,
//! `filter`, `find`, `findIndex`, `findLast`, `findLastIndex`,
//! `forEach`, `map`, `reduce`, `reduceRight` and `some`; task 1.13g
//! (D-081). `sort` is in [`super::array_sort`].
//!
//! The methods are generic, like 1.13f's (D-125). A callback is called
//! through [`Interp::call_value`], so `Function.prototype.call`, `apply`
//! and bound functions work as callbacks (D-090).
//!
//! **Holes.** The methods that test HasProperty (all but the `find`
//! family) would take a step for every index below `length`, up to
//! 2^53 − 1 of them. HasProperty runs no script code (every object is
//! ordinary; there are no proxies yet), so before each step
//! [`next_present`] jumps straight to the next index some object on the
//! prototype chain has now, which is what stepping one index at a time
//! would find (D-081). It is recomputed after every Get and callback,
//! so getters and callbacks that add or delete elements are seen. The `find` family calls the predicate for every
//! index, holes included, as the spec says.
//!
//! **Roots.** Values the loop needs after a call (the accumulator, the
//! array being built, a value `filter` keeps) are kept in temporaries;
//! a step's temporaries are dropped when the step ends
//! (`Interp::pop_temps`), so a long loop doesn't fill the frame stack.

use ferrojs_bytecode::{Completion, Thrown};
use ferrojs_value::{HeapRef, Value};

use super::array::{create_index, get_index, length_of, poll, species_create, NAME_KEYS_FROM};
use super::props::{self, keep, to_object, type_error, PropKey};
use super::Builtin;
use crate::interp::{cell_of, Interp};
use crate::{elements, CellKind, Object};

/// Runs one of this module's methods.
pub(super) fn call(it: &mut Interp<'_, '_>, b: Builtin, this: Value, args: &[Value]) -> Completion {
    let arg = |i: usize| args.get(i).copied().unwrap_or(Value::UNDEFINED);
    match b {
        Builtin::ArrayProtoEvery => test(it, this, arg(0), arg(1), Test::Every),
        Builtin::ArrayProtoSome => test(it, this, arg(0), arg(1), Test::Some),
        Builtin::ArrayProtoForEach => test(it, this, arg(0), arg(1), Test::ForEach),
        Builtin::ArrayProtoFilter => filter(it, this, arg(0), arg(1)),
        Builtin::ArrayProtoMap => map(it, this, arg(0), arg(1)),
        Builtin::ArrayProtoFind => find(it, this, arg(0), arg(1), false, false),
        Builtin::ArrayProtoFindIndex => find(it, this, arg(0), arg(1), false, true),
        Builtin::ArrayProtoFindLast => find(it, this, arg(0), arg(1), true, false),
        Builtin::ArrayProtoFindLastIndex => find(it, this, arg(0), arg(1), true, true),
        Builtin::ArrayProtoReduce => reduce(it, this, args, false),
        Builtin::ArrayProtoReduceRight => reduce(it, this, args, true),
        _ => unreachable!("not an Array callback method"),
    }
}

// ---------------------------------------------------------------------
// Skipping absent indices.

/// The smallest index in `k..len` that HasProperty(`o`, index) finds
/// now, or `len` if there is none: the next step of a loop that tests
/// HasProperty and runs no script code for an absent index. `k` and
/// `len` are integers, `len` at most 2^53 − 1.
pub(super) fn next_present(it: &mut Interp<'_, '_>, o: Value, k: f64, len: f64) -> f64 {
    let mut best = len;
    // Element keys: indices below 2^32 − 1.
    if k < NAME_KEYS_FROM {
        let nogc = it.s.nogc();
        let mut cur = cell_of::<Object>(nogc, o, CellKind::Object);
        while let Some(obj) = cur {
            if k >= best {
                break;
            }
            // `best` is at most 2^32 − 1 here once an element is found;
            // until then the store's own capacity bounds the scan.
            let to = best.min(NAME_KEYS_FROM) as u32;
            if let Some(i) = elements::next_index(nogc, obj, k as u32, to) {
                best = f64::from(i);
            }
            cur = crate::object::prototype(nogc, obj);
        }
    }
    // Larger indices are named keys (array-likes only): the canonical
    // numeric names on the chain.
    if best > NAME_KEYS_FROM {
        let from = k.max(NAME_KEYS_FROM);
        if let Some(i) = named_indices(it, o)
            .into_iter()
            .filter(|&i| i >= from && i < best)
            .reduce(f64::min)
        {
            best = i;
        }
    }
    best
}

/// The largest index at most `k` that HasProperty(`o`, index) finds now
/// (the mirror of [`next_present`]); `k` is an integer below 2^53 − 1.
pub(super) fn prev_present(it: &mut Interp<'_, '_>, o: Value, k: f64) -> Option<f64> {
    if k >= NAME_KEYS_FROM {
        let found = named_indices(it, o)
            .into_iter()
            .filter(|&i| i <= k)
            .reduce(f64::max);
        if found.is_some() {
            return found;
        }
    }
    let upto = k.min(f64::from(elements::MAX_INDEX)) as u32;
    let nogc = it.s.nogc();
    let mut best: Option<u32> = None;
    let mut cur = cell_of::<Object>(nogc, o, CellKind::Object);
    while let Some(obj) = cur {
        // Nothing below what an earlier object has can matter.
        let from = best.map_or(0, |b| b + 1);
        if from <= upto {
            if let Some(i) = elements::prev_index(nogc, obj, from, upto) {
                best = Some(i);
            }
        }
        cur = crate::object::prototype(nogc, obj);
    }
    best.map(f64::from)
}

/// The integer indices of 2^32 − 1 and up that are named own properties
/// of objects on `o`'s prototype chain (canonical numeric strings).
fn named_indices(it: &mut Interp<'_, '_>, o: Value) -> Vec<f64> {
    let mut out = Vec::new();
    let mut cur = o;
    while props::object_of(it, cur).is_some() {
        for k in props::own_property_keys(it, cur) {
            let PropKey::Name(a) = k else { continue };
            if let Some(units) = it.text(Value::string(HeapRef(a))) {
                if let Some(i) = canonical_index(&units) {
                    out.push(i);
                }
            }
        }
        cur = props::prototype_value(it, cur);
    }
    out
}

/// The integer `units` spells if it is the canonical string of an
/// integer from 2^32 − 1 to 2^53 − 1 (ToString(ToNumber(s)) is s).
pub(super) fn canonical_index(units: &[u16]) -> Option<f64> {
    if units.is_empty() || units.len() > 16 || units[0] == u16::from(b'0') {
        return None;
    }
    let mut n: u64 = 0;
    for &u in units {
        let d = u.checked_sub(u16::from(b'0')).filter(|&d| d < 10)?;
        n = n * 10 + u64::from(d);
    }
    let f = n as f64;
    // 2^53 − 1 and below are exact, so the digits are canonical.
    (NAME_KEYS_FROM..=9_007_199_254_740_991.0)
        .contains(&f)
        .then_some(f)
}

// ---------------------------------------------------------------------
// The methods.

/// The start of every callback method (steps 1-3): O, len and a
/// callable callback, or a `TypeError`.
fn begin(it: &mut Interp<'_, '_>, this: Value, callback: Value) -> Result<(Value, f64), Thrown> {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    keep(it, o)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Step 3. If IsCallable(callbackfn) is false, throw a TypeError.
    if !props::is_callable(it, callback) {
        return type_error(it, "the callback is not a function");
    }
    Ok((o, len))
}

/// Which of the three HasProperty loops that only test the result.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Test {
    Every,
    Some,
    ForEach,
}

/// `every` (§23.1.3.6), `some` (§23.1.3.29) and `forEach`
/// (§23.1.3.15): the same loop, different results.
fn test(
    it: &mut Interp<'_, '_>,
    this: Value,
    callback: Value,
    this_arg: Value,
    which: Test,
) -> Completion {
    // Steps 1-3.
    let (o, len) = begin(it, this, callback)?;
    // Step 4. Let k be 0.
    let mut k = 0.0;
    let mut step = 0;
    // Step 5. Repeat, while k < len.
    loop {
        poll(it, &mut step)?;
        // Steps 5a-b: Pk and kPresent; absent indices are skipped.
        k = next_present(it, o, k, len);
        if k >= len {
            break;
        }
        let mark = it.temps_mark();
        // Step 5c.i. Let kValue be ? Get(O, Pk).
        let v = get_index(it, o, k)?;
        keep(it, v)?;
        // Step 5c.ii. Call(callbackfn, thisArg, « kValue, 𝔽(k), O »).
        let r = it.call_value(callback, this_arg, &[v, Value::number(k), o])?;
        it.pop_temps(mark);
        // Step 5c.iii (every, some): the result decides.
        match which {
            Test::Every if !props::to_boolean(it, r) => return Ok(Value::FALSE),
            Test::Some if props::to_boolean(it, r) => return Ok(Value::TRUE),
            _ => {}
        }
        // Step 5d. Set k to k + 1.
        k += 1.0;
    }
    // Step 6.
    Ok(match which {
        Test::Every => Value::TRUE,
        Test::Some => Value::FALSE,
        Test::ForEach => Value::UNDEFINED,
    })
}

/// `Array.prototype.map(callbackfn [, thisArg])` (§23.1.3.21).
fn map(it: &mut Interp<'_, '_>, this: Value, callback: Value, this_arg: Value) -> Completion {
    // Steps 1-3.
    let (o, len) = begin(it, this, callback)?;
    // Step 4. Let A be ? ArraySpeciesCreate(O, len).
    // Room for what O's own dense store can hold, not for `len` holes.
    let dense = props::object_of(it, o)
        .and_then(|obj| elements::dense_capacity(it.s.nogc(), obj))
        .unwrap_or(0);
    let cap = len.min(f64::from(dense)) as u32;
    let (a, _) = species_create(it, o, len, cap)?;
    keep(it, a)?;
    // Step 5. Let k be 0.
    let mut k = 0.0;
    let mut step = 0;
    // Step 6. Repeat, while k < len.
    loop {
        poll(it, &mut step)?;
        k = next_present(it, o, k, len);
        if k >= len {
            break;
        }
        let mark = it.temps_mark();
        // Step 6c.i. Let kValue be ? Get(O, Pk).
        let v = get_index(it, o, k)?;
        keep(it, v)?;
        // Step 6c.ii. Let mappedValue be ? Call(callbackfn, thisArg,
        // « kValue, 𝔽(k), O »).
        let mapped = it.call_value(callback, this_arg, &[v, Value::number(k), o])?;
        keep(it, mapped)?;
        // Step 6c.iii. Perform ? CreateDataPropertyOrThrow(A, Pk,
        // mappedValue).
        create_index(it, a, k, mapped)?;
        it.pop_temps(mark);
        // Step 6d.
        k += 1.0;
    }
    // Step 7. Return A.
    Ok(a)
}

/// `Array.prototype.filter(callbackfn [, thisArg])` (§23.1.3.8).
fn filter(it: &mut Interp<'_, '_>, this: Value, callback: Value, this_arg: Value) -> Completion {
    // Steps 1-3.
    let (o, len) = begin(it, this, callback)?;
    // Step 4. Let A be ? ArraySpeciesCreate(O, 0).
    let (a, _) = species_create(it, o, 0.0, 0)?;
    keep(it, a)?;
    // Steps 5-6. Let k be 0 and to be 0.
    let mut k = 0.0;
    let mut to = 0.0;
    let mut step = 0;
    // Step 7. Repeat, while k < len.
    loop {
        poll(it, &mut step)?;
        k = next_present(it, o, k, len);
        if k >= len {
            break;
        }
        let mark = it.temps_mark();
        // Step 7c.i. Let kValue be ? Get(O, Pk).
        let v = get_index(it, o, k)?;
        keep(it, v)?;
        // Step 7c.ii. Let selected be ToBoolean(? Call(callbackfn,
        // thisArg, « kValue, 𝔽(k), O »)).
        let r = it.call_value(callback, this_arg, &[v, Value::number(k), o])?;
        // Step 7c.iii. If selected is true, CreateDataPropertyOrThrow(A,
        // ! ToString(𝔽(to)), kValue) and set to to to + 1.
        if props::to_boolean(it, r) {
            create_index(it, a, to, v)?;
            to += 1.0;
        }
        it.pop_temps(mark);
        // Step 7d.
        k += 1.0;
    }
    // Step 8. Return A.
    Ok(a)
}

/// `find` (§23.1.3.9), `findIndex` (§23.1.3.10), `findLast`
/// (§23.1.3.11) and `findLastIndex` (§23.1.3.12): FindViaPredicate
/// (§23.1.3.12.1) with `last` for descending, then its value or index.
fn find(
    it: &mut Interp<'_, '_>,
    this: Value,
    predicate: Value,
    this_arg: Value,
    last: bool,
    want_index: bool,
) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    keep(it, o)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // FindViaPredicate step 1. If IsCallable(predicate) is false, throw
    // a TypeError.
    if !props::is_callable(it, predicate) {
        return type_error(it, "the predicate is not a function");
    }
    // Steps 2-3. The indices, ascending or descending.
    let mut step = 0;
    let mut i = 0.0;
    // Step 4. For each integer k of indices.
    while i < len {
        poll(it, &mut step)?;
        let k = if last { len - 1.0 - i } else { i };
        let mark = it.temps_mark();
        // Step 4b. Let kValue be ? Get(O, Pk) (a hole reads undefined).
        let v = get_index(it, o, k)?;
        keep(it, v)?;
        // Step 4c. Let testResult be ? Call(predicate, thisArg,
        // « kValue, 𝔽(k), O »).
        let r = it.call_value(predicate, this_arg, &[v, Value::number(k), o])?;
        it.pop_temps(mark);
        // Step 4d. If ToBoolean(testResult) is true, return the record.
        if props::to_boolean(it, r) {
            return Ok(if want_index { Value::number(k) } else { v });
        }
        i += 1.0;
    }
    // Step 5. Return the record { [[Index]]: -1𝔽, [[Value]]: undefined }.
    Ok(if want_index {
        Value::from_i32(-1)
    } else {
        Value::UNDEFINED
    })
}

/// `reduce` (§23.1.3.24) and `reduceRight` (§23.1.3.25, `right`).
fn reduce(it: &mut Interp<'_, '_>, this: Value, args: &[Value], right: bool) -> Completion {
    let callback = args.first().copied().unwrap_or(Value::UNDEFINED);
    // Steps 1-3.
    let (o, len) = begin(it, this, callback)?;
    // Step 4. If len = 0 and initialValue is not present, throw a
    // TypeError.
    if len == 0.0 && args.len() < 2 {
        return type_error(it, "reduce of an empty array with no initial value");
    }
    // The next present index, in the loop's direction (`None` when the
    // loop is over).
    let next = |it: &mut Interp<'_, '_>, k: f64| -> Option<f64> {
        if right {
            if k < 0.0 {
                None
            } else {
                prev_present(it, o, k)
            }
        } else {
            let n = next_present(it, o, k, len);
            (n < len).then_some(n)
        }
    };
    let advance = |k: f64| if right { k - 1.0 } else { k + 1.0 };
    // Step 5. Let k be 0 (reduceRight: len - 1).
    let mut k = if right { len - 1.0 } else { 0.0 };
    // Step 6. Let accumulator be undefined. Step 7. If initialValue is
    // present, set accumulator to it.
    let acc = if let Some(&init) = args.get(1) {
        init
    } else {
        // Step 8. Else: the first present index's value, or a
        // TypeError if there is none.
        match next(it, k) {
            Some(i) => {
                k = advance(i);
                get_index(it, o, i)?
            }
            None => return type_error(it, "reduce of an empty array with no initial value"),
        }
    };
    let mut acc = acc;
    let mark = it.temps_mark();
    keep(it, acc)?;
    let mut step = 0;
    // Step 9. Repeat, while k < len (reduceRight: k >= 0).
    while let Some(i) = next(it, k) {
        poll(it, &mut step)?;
        // Step 9c.i. Let kValue be ? Get(O, Pk).
        let v = get_index(it, o, i)?;
        keep(it, v)?;
        // Step 9c.ii. Set accumulator to ? Call(callbackfn, undefined,
        // « accumulator, kValue, 𝔽(k), O »).
        acc = it.call_value(callback, Value::UNDEFINED, &[acc, v, Value::number(i), o])?;
        it.pop_temps(mark);
        keep(it, acc)?;
        // Step 9d.
        k = advance(i);
    }
    // Step 10. Return accumulator.
    Ok(acc)
}
