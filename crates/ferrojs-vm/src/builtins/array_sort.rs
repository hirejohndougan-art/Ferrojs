//! `Array.prototype.sort(comparefn)` (ECMA-262 §23.1.3.30), task 1.13g
//! (D-082).
//!
//! SortIndexedProperties (§23.1.3.30.1) collects the present values,
//! sorts them with a stable merge sort (insertion sort for short runs,
//! then bottom-up merging; O(n log n) comparisons, each SortCompare
//! call fallible) and writes them back. The values being sorted live in
//! a Rust vector while comparisons run script code, so a private array
//! no script can reach holds them all and keeps them alive.
//!
//! Without a comparator the order is by ToString code units. When every
//! value is a primitive, ToString has no side effects, so each value's
//! string is computed once instead of once per comparison.

use std::cmp::Ordering;

use ferrojs_bytecode::{Completion, Thrown};
use ferrojs_value::{Kind, Value};

use super::array::{
    delete_index, get_index, length_of, poll, set_index, to_number, NAME_KEYS_FROM,
};
use super::array_iter::next_present;
use super::props::{self, keep, to_object, type_error, PropKey};
use crate::interp::{cell_of, Interp};
use crate::{elements, CellKind, Object};

/// Runs shorter than this are sorted by insertion before merging.
const RUN: usize = 8;

/// `Array.prototype.sort(comparefn)`.
pub(super) fn sort(it: &mut Interp<'_, '_>, this: Value, comparefn: Value) -> Completion {
    // Step 1. If comparefn is not undefined and IsCallable(comparefn) is
    // false, throw a TypeError.
    if !comparefn.is_undefined() && !props::is_callable(it, comparefn) {
        return type_error(it, "the comparator is not a function");
    }
    // Step 2. Let obj be ? ToObject(this value).
    let obj = to_object(it, this)?;
    keep(it, obj)?;
    // Step 3. Let len be ? LengthOfArrayLike(obj).
    let len = length_of(it, obj)?;
    // Steps 4-5. SortIndexedProperties(obj, len, SortCompare, skip-holes).
    let sorted = sort_indexed_properties(it, obj, len, comparefn)?;
    // Step 6. Let itemCount be the number of elements in sortedList.
    let count = sorted.len() as f64;
    // Steps 7-8. Set(obj, ! ToString(𝔽(j)), sortedList[j], true) for
    // each j below itemCount. The holder array keeps the values alive.
    let mut step = 0;
    for (j, &v) in sorted.iter().enumerate() {
        poll(it, &mut step)?;
        set_index(it, obj, j as f64, v)?;
    }
    // Steps 9-10. DeletePropertyOrThrow(obj, ! ToString(𝔽(j))) for each
    // j from itemCount below len. Deleting an absent own property does
    // nothing, and nothing in between runs script code, so only the own
    // indices present now are visited.
    for j in own_indices(it, obj, count, len) {
        poll(it, &mut step)?;
        delete_index(it, obj, j)?;
    }
    // Step 11. Return obj.
    Ok(obj)
}

/// The own integer-indexed properties of `o` in `lo..hi`, ascending.
fn own_indices(it: &mut Interp<'_, '_>, o: Value, lo: f64, hi: f64) -> Vec<f64> {
    if hi <= lo {
        return Vec::new();
    }
    let mut out: Vec<f64> = Vec::new();
    let nogc = it.s.nogc();
    if let Some(obj) = cell_of::<Object>(nogc, o, CellKind::Object) {
        out.extend(
            elements::keys(nogc, obj)
                .into_iter()
                .map(f64::from)
                .filter(|&k| k >= lo && k < hi),
        );
    }
    if hi > NAME_KEYS_FROM {
        for k in props::own_property_keys(it, o) {
            let PropKey::Name(a) = k else { continue };
            let Some(units) = it.text(Value::string(ferrojs_value::HeapRef(a))) else {
                continue;
            };
            if let Some(i) = super::array_iter::canonical_index(&units) {
                if i >= lo && i < hi {
                    out.push(i);
                }
            }
        }
        out.sort_unstable_by(f64::total_cmp);
    }
    out
}

/// SortIndexedProperties(`obj`, `len`, SortCompare, skip-holes)
/// (§23.1.3.30.1): the present values, sorted. They stay reachable
/// through a private array kept as a temporary.
fn sort_indexed_properties(
    it: &mut Interp<'_, '_>,
    obj: Value,
    len: f64,
    comparefn: Value,
) -> Result<Vec<Value>, Thrown> {
    let holder = props::create_array(it, &[])?;
    keep(it, holder)?;
    // Step 1. Let items be a new empty List.
    let mut count: u32 = 0;
    // Steps 2-3. For each k below len with HasProperty(obj, Pk) (absent
    // indices skipped, see array_iter), append ? Get(obj, Pk).
    let mut k = 0.0;
    let mut step = 0;
    loop {
        poll(it, &mut step)?;
        k = next_present(it, obj, k, len);
        if k >= len {
            break;
        }
        let v = get_index(it, obj, k)?;
        if count >= elements::MAX_INDEX {
            return it.fail();
        }
        props::create_data_property_or_throw(it, holder, PropKey::Index(count), v)?;
        count += 1;
        k += 1.0;
    }
    let mut items: Vec<Value> = {
        let nogc = it.s.nogc();
        let h = cell_of::<Object>(nogc, holder, CellKind::Object).expect("an array");
        (0..count).map(|i| elements::get(nogc, h, i)).collect()
    };
    // Step 4. Sort items using an implementation-defined sequence of
    // calls to SortCompare; an abrupt completion stops the sort.
    if comparefn.is_undefined() && items.iter().all(|&v| !matches!(v.kind(), Kind::Object(_))) {
        // ToString of a primitive runs no script code: once per value.
        let mut keyed: Vec<(Option<Vec<u16>>, Value)> = Vec::with_capacity(items.len());
        for &v in &items {
            let key = if v.is_undefined() {
                None
            } else {
                Some(props::to_string(it, v)?)
            };
            keyed.push((key, v));
        }
        merge_sort(it, &mut keyed, &mut |_, a, b| {
            Ok(match (&a.0, &b.0) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(x), Some(y)) => x.cmp(y),
            })
        })?;
        items = keyed.into_iter().map(|(_, v)| v).collect();
    } else {
        merge_sort(it, &mut items, &mut |it, &a, &b| {
            sort_compare(it, a, b, comparefn)
        })?;
    }
    // Step 5. Return items.
    Ok(items)
}

/// SortCompare(`x`, `y`) (§23.1.3.30.2).
fn sort_compare(
    it: &mut Interp<'_, '_>,
    x: Value,
    y: Value,
    comparefn: Value,
) -> Result<Ordering, Thrown> {
    // Steps 1-3: undefined sorts last.
    match (x.is_undefined(), y.is_undefined()) {
        (true, true) => return Ok(Ordering::Equal),
        (true, false) => return Ok(Ordering::Greater),
        (false, true) => return Ok(Ordering::Less),
        (false, false) => {}
    }
    // Step 4. If comparefn is not undefined: v = ? ToNumber(? Call(
    // comparefn, undefined, « x, y »)); NaN is +0.
    if !comparefn.is_undefined() {
        let r = it.call_value(comparefn, Value::UNDEFINED, &[x, y])?;
        let v = to_number(it, r)?;
        return Ok(if v < 0.0 {
            Ordering::Less
        } else if v > 0.0 {
            Ordering::Greater
        } else {
            Ordering::Equal
        });
    }
    // Steps 5-6. Let xString be ? ToString(x), yString ? ToString(y).
    let xs = props::to_string(it, x)?;
    let ys = props::to_string(it, y)?;
    // Steps 7-10: code unit order.
    Ok(xs.cmp(&ys))
}

/// A stable merge sort of `v` by `cmp`, which may fail: then the sort
/// stops and `v` is left part-sorted, possibly missing values (callers
/// drop it).
fn merge_sort<T: Clone>(
    it: &mut Interp<'_, '_>,
    v: &mut Vec<T>,
    cmp: &mut dyn FnMut(&mut Interp<'_, '_>, &T, &T) -> Result<Ordering, Thrown>,
) -> Result<(), Thrown> {
    let n = v.len();
    let mut step = 0;
    // Insertion sort of each run.
    let mut start = 0;
    while start < n {
        let end = (start + RUN).min(n);
        for i in start + 1..end {
            let mut j = i;
            while j > start {
                poll(it, &mut step)?;
                if cmp(it, &v[j - 1], &v[j])? == Ordering::Greater {
                    v.swap(j - 1, j);
                    j -= 1;
                } else {
                    break;
                }
            }
        }
        start = end;
    }
    // Bottom-up merging of runs of doubling width.
    let mut width = RUN;
    let mut buf: Vec<T> = Vec::with_capacity(n);
    while width < n {
        buf.clear();
        let mut lo = 0;
        while lo < n {
            let mid = (lo + width).min(n);
            let hi = (lo + 2 * width).min(n);
            let (mut i, mut j) = (lo, mid);
            // An already ordered pair of runs needs no merging.
            if mid < hi && cmp(it, &v[mid - 1], &v[mid])? != Ordering::Greater {
                buf.extend_from_slice(&v[lo..hi]);
                lo = hi;
                continue;
            }
            while i < mid && j < hi {
                poll(it, &mut step)?;
                // Ties take the left run's value: stable.
                if cmp(it, &v[i], &v[j])? == Ordering::Greater {
                    buf.push(v[j].clone());
                    j += 1;
                } else {
                    buf.push(v[i].clone());
                    i += 1;
                }
            }
            buf.extend_from_slice(&v[i..mid]);
            buf.extend_from_slice(&v[j..hi]);
            lo = hi;
        }
        std::mem::swap(v, &mut buf);
        width *= 2;
    }
    Ok(())
}
