//! The `Array` constructor, `Array.isArray`, `Array.of` (ECMA-262
//! §23.1.1–§23.1.2) and `Array.prototype`'s non-callback methods
//! (§23.1.3), task 1.13f (D-125).
//!
//! The methods are generic: they work on any object through \[\[Get\]\],
//! \[\[Set\]\], HasProperty and \[\[Delete\]\], so `Array.prototype.push.call`
//! on an array-like object behaves as the spec says.
//!
//! **Sparse arrays.** The spec walks every index below `length`, which
//! is up to 2^32 − 1 steps for an array with a few elements. Elements
//! are always data properties (accessor elements don't exist yet,
//! D-071) and every object is ordinary, so a step that touches only
//! indices no object on the chain has does nothing observable. Where a
//! loop runs no script code (every index it touches is an element key,
//! at most 2^32 − 2, and it writes only to `O` or a fresh array), it
//! visits only the steps that touch an index present on `O`'s chain
//! when it starts ([`Present`]); otherwise it takes every step.
//!
//! **Species.** There are no symbols yet (1.13c), so no script can read
//! or replace `@@species`: `Get(C, @@species)` is `C` when `%Array%` is
//! on `C`'s prototype chain (its `@@species` getter returns `this`) and
//! `undefined` otherwise ([`species_create`]).

use ferrojs_bytecode::number;
use ferrojs_bytecode::{Completion, Flow, OpCtx, Thrown};
use ferrojs_core::AllocError;
use ferrojs_value::{HeapRef, Kind, Value};

use super::error::prototype_from_constructor;
use super::props::{
    self, get, has_property, keep, object_of, to_object, type_error, Hint, PropKey,
};
use super::{Builtin, ErrorType};
use crate::interp::{builtin_of, cell_of, Interp, MAX_STRING_UNITS};
use crate::{elements, object, CellKind, JsString, Object};

/// 2^53 − 1, the largest length (§7.1.20 ToLength).
const MAX_LENGTH: f64 = 9_007_199_254_740_991.0;
/// One past the largest element key: indices from here on are
/// ordinary string keys.
pub(super) const NAME_KEYS_FROM: f64 = elements::MAX_INDEX as f64 + 1.0;
/// Steps of a long loop between interrupt checks (D-007).
const INTERRUPT_EVERY: u64 = 1024;

/// Runs `Array` or one of the functions of this module.
pub(super) fn call(
    it: &mut Interp<'_, '_>,
    b: Builtin,
    callee: Value,
    this: Value,
    args: &[Value],
    new_target: Value,
) -> Completion {
    let arg = |i: usize| args.get(i).copied().unwrap_or(Value::UNDEFINED);
    match b {
        Builtin::Array => construct(it, callee, args, new_target),
        Builtin::ArrayIsArray => Ok(Value::from_bool(is_array(it, arg(0)))),
        Builtin::ArrayOf => of(it, this, args),
        Builtin::ArrayProtoAt => at(it, this, arg(0)),
        Builtin::ArrayProtoConcat => concat(it, this, args),
        Builtin::ArrayProtoFill => fill(it, this, arg(0), arg(1), arg(2)),
        Builtin::ArrayProtoIncludes => includes(it, this, arg(0), arg(1)),
        Builtin::ArrayProtoIndexOf => index_of(it, this, arg(0), arg(1)),
        Builtin::ArrayProtoJoin => join(it, this, arg(0)),
        Builtin::ArrayProtoLastIndexOf => last_index_of(it, this, arg(0), args.get(1).copied()),
        Builtin::ArrayProtoPop => pop(it, this),
        Builtin::ArrayProtoPush => push(it, this, args),
        Builtin::ArrayProtoReverse => reverse(it, this),
        Builtin::ArrayProtoShift => shift(it, this),
        Builtin::ArrayProtoSlice => slice(it, this, arg(0), arg(1)),
        Builtin::ArrayProtoSplice => splice(it, this, args),
        Builtin::ArrayProtoToString => to_string(it, this),
        Builtin::ArrayProtoUnshift => unshift(it, this, args),
        Builtin::ArrayProtoSort => super::array_sort::sort(it, this, arg(0)),
        _ => super::array_iter::call(it, b, this, args),
    }
}

// ---------------------------------------------------------------------
// Abstract operations.

/// IsArray(`v`) (§7.2.2): an Array exotic object (there are no proxies).
fn is_array(it: &Interp<'_, '_>, v: Value) -> bool {
    object_of(it, v).is_some_and(|o| elements::is_array(it.s.nogc(), o))
}

/// ToNumber(`v`) (§7.1.4) without symbols (1.13c).
pub(super) fn to_number(it: &mut Interp<'_, '_>, v: Value) -> Result<f64, Thrown> {
    // Step 8 first: an object goes through ToPrimitive(number).
    let v = props::to_primitive(it, v, Hint::Number)?;
    match v.kind() {
        Kind::Undefined => Ok(f64::NAN),
        Kind::Null => Ok(0.0),
        Kind::Bool(b) => Ok(if b { 1.0 } else { 0.0 }),
        Kind::Int32(i) => Ok(f64::from(i)),
        Kind::Double(d) => Ok(d),
        // StringToNumber; a lone surrogate becomes U+FFFD, which is just
        // as invalid in a StringNumericLiteral.
        Kind::String(_) => match it.text(v) {
            Some(u) => Ok(number::string_to_number(&String::from_utf16_lossy(&u))),
            None => it.fail(),
        },
        Kind::Object(_) | Kind::Other(..) | Kind::Uninitialized => it.fail(),
    }
}

/// ToIntegerOrInfinity(`v`) (§7.1.5).
fn to_integer_or_infinity(it: &mut Interp<'_, '_>, v: Value) -> Result<f64, Thrown> {
    if let Some(i) = v.as_int32() {
        return Ok(f64::from(i));
    }
    // Step 1. Let number be ? ToNumber(argument).
    let n = to_number(it, v)?;
    // Step 2. NaN, +0 and -0 give 0. Steps 3-5: infinities stay, the
    // rest truncate (to +0, never -0).
    if n.is_nan() || n == 0.0 {
        return Ok(0.0);
    }
    Ok(n.trunc() + 0.0)
}

/// ToLength(`v`) (§7.1.20).
fn to_length(it: &mut Interp<'_, '_>, v: Value) -> Result<f64, Thrown> {
    // Step 1. Let len be ? ToIntegerOrInfinity(argument).
    let len = to_integer_or_infinity(it, v)?;
    // Steps 2-3.
    Ok(len.clamp(0.0, MAX_LENGTH))
}

/// LengthOfArrayLike(`o`) (§7.3.19): ToLength(? Get(obj, "length")).
pub(super) fn length_of(it: &mut Interp<'_, '_>, o: Value) -> Result<f64, Thrown> {
    if let Some(obj) = object_of(it, o) {
        let nogc = it.s.nogc();
        if elements::is_array(nogc, obj) {
            return Ok(f64::from(elements::length(nogc, obj)));
        }
    }
    let k = PropKey::Name(it.intrinsics.length.get(it.s.nogc()).offset());
    let v = get(it, o, k, o)?;
    to_length(it, v)
}

/// A relative index argument resolved against `len` (the start and end
/// arguments of `slice`, `splice` and `fill`): negative counts from the
/// end, the result is clamped to `0..=len`. `undefined` is `default`.
fn relative(it: &mut Interp<'_, '_>, v: Value, len: f64, default: f64) -> Result<f64, Thrown> {
    if v.is_undefined() {
        return Ok(default);
    }
    let r = to_integer_or_infinity(it, v)?;
    Ok(if r < 0.0 {
        (len + r).max(0.0)
    } else {
        r.min(len)
    })
}

/// The key for index `k` (an integer below 2^53) that only looks a
/// property up: `None` if no atom exists for its digits, so no object
/// has it.
pub(super) fn lookup_key(it: &Interp<'_, '_>, k: f64) -> Option<PropKey> {
    if k < NAME_KEYS_FROM {
        return Some(PropKey::Index(k as u32));
    }
    let units: Vec<u16> = number::to_js_string(k).encode_utf16().collect();
    it.find_atom(&units).map(|a| PropKey::Name(a.offset()))
}

/// The key for index `k`, interned if needed (to create a property).
fn make_key(it: &mut Interp<'_, '_>, k: f64) -> Result<PropKey, Thrown> {
    if k < NAME_KEYS_FROM {
        return Ok(PropKey::Index(k as u32));
    }
    let units: Vec<u16> = number::to_js_string(k).encode_utf16().collect();
    props::key_of_units(it, &units)
}

/// HasProperty(`o`, ! ToString(`k`)).
fn has_index(it: &Interp<'_, '_>, o: Value, k: f64) -> bool {
    lookup_key(it, k).is_some_and(|key| has_property(it, o, key))
}

/// Get(`o`, ! ToString(`k`)).
pub(super) fn get_index(it: &mut Interp<'_, '_>, o: Value, k: f64) -> Completion {
    match lookup_key(it, k) {
        Some(key) => get(it, o, key, o),
        None => Ok(Value::UNDEFINED),
    }
}

/// Set(`o`, ! ToString(`k`), `v`, true).
pub(super) fn set_index(it: &mut Interp<'_, '_>, o: Value, k: f64, v: Value) -> Result<(), Thrown> {
    let key = make_key(it, k)?;
    props::set_or_throw(it, o, key, v)
}

/// CreateDataPropertyOrThrow(`o`, ! ToString(`k`), `v`).
pub(super) fn create_index(
    it: &mut Interp<'_, '_>,
    o: Value,
    k: f64,
    v: Value,
) -> Result<(), Thrown> {
    let key = make_key(it, k)?;
    props::create_data_property_or_throw(it, o, key, v)
}

/// Set(`o`, "length", `len`, true).
fn set_length(it: &mut Interp<'_, '_>, o: Value, len: f64) -> Result<(), Thrown> {
    let k = PropKey::Name(it.intrinsics.length.get(it.s.nogc()).offset());
    props::set_or_throw(it, o, k, Value::number(len))
}

/// DeletePropertyOrThrow(`o`, ! ToString(`k`)) (§7.3.10).
pub(super) fn delete_index(it: &mut Interp<'_, '_>, o: Value, k: f64) -> Result<(), Thrown> {
    let Some(key) = lookup_key(it, k) else {
        // No atom: no property, nothing to delete.
        return Ok(());
    };
    let nogc = it.s.nogc();
    let Some(obj) = cell_of::<Object>(nogc, o, CellKind::Object) else {
        return it.fail();
    };
    let gone = match key {
        PropKey::Index(i) => elements::delete(nogc, obj, i),
        PropKey::Name(a) => {
            let done = it.s.scope(|n| -> Result<bool, AllocError> {
                let nogc = n.nogc();
                let obj = n.root(cell_of::<Object>(nogc, o, CellKind::Object).expect("checked"));
                let k = n.root(nogc.handle::<JsString>(a).expect("a live atom"));
                object::delete(n, obj, k)
            });
            done.map_err(|_| it.out_of_memory())?
        }
    };
    if gone {
        Ok(())
    } else {
        type_error(it, "the property can't be deleted")
    }
}

/// IsStrictlyEqual (§7.2.15).
fn strictly_equal(it: &Interp<'_, '_>, a: Value, b: Value) -> bool {
    match (a.as_number(), b.as_number()) {
        (Some(x), Some(y)) => x == y,
        _ => props::same_value(it, a, b),
    }
}

/// SameValueZero (§7.2.11).
fn same_value_zero(it: &Interp<'_, '_>, a: Value, b: Value) -> bool {
    match (a.as_number(), b.as_number()) {
        (Some(x), Some(y)) => x == y || (x.is_nan() && y.is_nan()),
        _ => props::same_value(it, a, b),
    }
}

/// The interrupt check, every [`INTERRUPT_EVERY`] steps of a loop.
pub(super) fn poll(it: &mut Interp<'_, '_>, step: &mut u64) -> Result<(), Thrown> {
    *step += 1;
    if *step % INTERRUPT_EVERY == 0 {
        if let Flow::Throw = it.check_interrupt() {
            return Err(Thrown);
        }
    }
    Ok(())
}

/// ArrayCreate(`len`, `proto`) (§10.4.2.2), `proto` an object offset or
/// `%Array.prototype%`; room for `cap` elements.
fn array_create(it: &mut Interp<'_, '_>, len: f64, proto: Option<u32>, cap: u32) -> Completion {
    // Step 1. If length > 2^32 - 1, throw a RangeError.
    if len > f64::from(u32::MAX) {
        return Err(it.throw_error(ErrorType::Range, "invalid array length"));
    }
    let tables = &mut *it.tables;
    let intr = it.intrinsics;
    let made = it.s.scope(|n| -> Result<u32, AllocError> {
        let nogc = n.nogc();
        let p = match proto.and_then(|p| nogc.handle::<Object>(p)) {
            Some(p) => p,
            None => intr.array_prototype.get(nogc),
        };
        let p = n.root(p);
        let a = elements::new_array_with(n, tables, Some(p), cap)?.bind(n.nogc());
        let a = n.root(a);
        // Steps 2-5: a new array whose length is `len` (all holes).
        elements::set_length(n, a, len as u32)?;
        Ok(a.get(n.nogc()).offset())
    });
    match made {
        Ok(a) => Ok(Value::object(HeapRef(a))),
        Err(_) => Err(it.out_of_memory()),
    }
}

/// Whether `%Array%` is `c` or on its prototype chain: then
/// `Get(c, @@species)` finds `%Array%`'s getter, which returns `c`.
fn inherits_array_species(it: &Interp<'_, '_>, c: Value) -> bool {
    let nogc = it.s.nogc();
    let mut cur = c;
    while !cur.is_null() {
        if builtin_of(nogc, cur) == Some(Builtin::Array) {
            return true;
        }
        cur = props::prototype_value(it, cur);
    }
    false
}

/// ArraySpeciesCreate(`original`, `len`) (§10.4.2.3): the new array and
/// whether it is a fresh `%Array%` array no script has seen.
pub(super) fn species_create(
    it: &mut Interp<'_, '_>,
    original: Value,
    len: f64,
    cap: u32,
) -> Result<(Value, bool), Thrown> {
    // Step 1. Let isArray be ? IsArray(originalArray). Step 2. If false,
    // return ? ArrayCreate(length).
    if !is_array(it, original) {
        return Ok((array_create(it, len, None, cap)?, true));
    }
    // Step 3. Let C be ? Get(originalArray, "constructor").
    let k = PropKey::Name(it.intrinsics.constructor.get(it.s.nogc()).offset());
    let mut c = get(it, original, k, original)?;
    // Step 4 (one realm). Step 5. If C is an Object, set C to
    // ? Get(C, @@species) (a null result would become undefined).
    if object_of(it, c).is_some() {
        c = if inherits_array_species(it, c) {
            c
        } else {
            Value::UNDEFINED
        };
    }
    // Step 6. If C is undefined, return ? ArrayCreate(length).
    if c.is_undefined() || builtin_of(it.s.nogc(), c) == Some(Builtin::Array) {
        // Construct(%Array%, « length ») is ArrayCreate(length).
        return Ok((array_create(it, len, None, cap)?, true));
    }
    // Step 7. If IsConstructor(C) is false, throw a TypeError.
    if !it.is_constructor(c) {
        return type_error(it, "the array's species is not a constructor");
    }
    // Step 8. Return ? Construct(C, « 𝔽(length) »).
    keep(it, c)?;
    let a = it.construct_value(c, &[Value::number(len)])?;
    Ok((a, false))
}

/// The indices present (as own or inherited elements) on `o`'s
/// prototype chain when it is made, for loops that run no script code:
/// only indices below 2^32 − 1 (element keys).
struct Present(Vec<u32>);

impl Present {
    /// The present indices in `lo..hi` (`hi` at most 2^32 − 1).
    fn new(it: &Interp<'_, '_>, o: Value, lo: f64, hi: f64) -> Present {
        let nogc = it.s.nogc();
        let mut keys = Vec::new();
        let mut cur = o;
        while let Some(obj) = cell_of::<Object>(nogc, cur, CellKind::Object) {
            keys.extend(
                elements::keys(nogc, obj)
                    .into_iter()
                    .filter(|&k| f64::from(k) >= lo && f64::from(k) < hi),
            );
            cur = props::prototype_value(it, cur);
        }
        keys.sort_unstable();
        keys.dedup();
        Present(keys)
    }

    /// The first present index after `k`.
    fn next_after(&self, k: f64) -> Option<f64> {
        let i = self.0.partition_point(|&x| f64::from(x) <= k);
        self.0.get(i).map(|&x| f64::from(x))
    }

    /// The steps `k` in `lo..hi` that touch a present index: step `k`
    /// touches `k + d` for each `d` in `offsets`. Ascending.
    fn steps(&self, offsets: &[f64], lo: f64, hi: f64) -> Vec<f64> {
        let mut v: Vec<f64> = self
            .0
            .iter()
            .flat_map(|&s| offsets.iter().map(move |&d| f64::from(s) - d))
            .filter(|&k| k >= lo && k < hi)
            .collect();
        v.sort_unstable_by(f64::total_cmp);
        v.dedup();
        v
    }
}

/// The steps of a loop over `lo..hi` whose step `k` touches indices
/// `k + d` (`d` in `offsets`) of `o` and nothing else: all of them, or
/// when no step can run script code, only those that touch an index
/// present now ([`Present`]). Ascending.
fn loop_steps(it: &Interp<'_, '_>, o: Value, offsets: &[f64], lo: f64, hi: f64) -> Steps {
    if hi <= lo {
        return Steps::Few(Vec::new());
    }
    let (min_d, max_d) = offsets
        .iter()
        .fold((0.0f64, 0.0f64), |(a, b), &d| (a.min(d), b.max(d)));
    // Every touched index must be an element key.
    if lo + min_d < 0.0 || hi - 1.0 + max_d >= NAME_KEYS_FROM {
        return Steps::All(lo, hi);
    }
    if mostly_dense(it, o, hi - lo) {
        return Steps::All(lo, hi);
    }
    let p = Present::new(it, o, lo + min_d, hi + max_d);
    // Not worth it for a dense range.
    if (p.0.len() as f64) * (offsets.len() as f64) >= hi - lo {
        return Steps::All(lo, hi);
    }
    Steps::Few(p.steps(offsets, lo, hi))
}

/// Whether `o`'s own store is dense with room for at least half of a
/// loop of `steps` steps: then skipping can't pay for finding the
/// present indices, and every step is taken.
fn mostly_dense(it: &Interp<'_, '_>, o: Value, steps: f64) -> bool {
    let nogc = it.s.nogc();
    object_of(it, o)
        .and_then(|obj| elements::dense_capacity(nogc, obj))
        .is_some_and(|cap| 2.0 * f64::from(cap) >= steps)
}

/// The steps of a loop ([`loop_steps`]).
enum Steps {
    /// Every step in the range.
    All(f64, f64),
    /// Only these.
    Few(Vec<f64>),
}

impl Steps {
    /// The steps as a list, ascending or descending.
    fn iter(self, descending: bool) -> Box<dyn Iterator<Item = f64>> {
        match (self, descending) {
            (Steps::All(lo, hi), false) => {
                Box::new((0..(hi - lo) as u64).map(move |i| lo + i as f64))
            }
            (Steps::All(lo, hi), true) => {
                Box::new((0..(hi - lo) as u64).map(move |i| hi - 1.0 - i as f64))
            }
            (Steps::Few(v), false) => Box::new(v.into_iter()),
            (Steps::Few(v), true) => Box::new(v.into_iter().rev()),
        }
    }
}

// ---------------------------------------------------------------------
// The constructor and its functions.

/// `Array(...values)` (§23.1.1.1).
fn construct(
    it: &mut Interp<'_, '_>,
    callee: Value,
    values: &[Value],
    new_target: Value,
) -> Completion {
    // Step 1. If NewTarget is undefined, let newTarget be the active
    // function object.
    let nt = if new_target.is_undefined() {
        callee
    } else {
        new_target
    };
    // Step 2. Let proto be ? GetPrototypeFromConstructor(newTarget,
    // "%Array.prototype%").
    let ap = it.intrinsics.array_prototype.get(it.s.nogc()).offset();
    let proto = prototype_from_constructor(it, nt, ap)?;
    keep(it, Value::object(HeapRef(proto)))?;
    // Step 3. Let numberOfArgs be the number of elements in values.
    match values {
        // Step 4. If numberOfArgs = 0, return ! ArrayCreate(0, proto).
        [] => array_create(it, 0.0, Some(proto), 0),
        // Step 5. If numberOfArgs = 1.
        &[len] => {
            // Step 5a. Let array be ! ArrayCreate(0, proto).
            let array = array_create(it, 0.0, Some(proto), 0)?;
            keep(it, array)?;
            let int_len = match len.as_number() {
                // Step 5c. If len is not a Number, CreateDataPropertyOrThrow
                // (array, "0", len) and intLen is 1.
                None => {
                    create_index(it, array, 0.0, len)?;
                    1.0
                }
                // Step 5d. Else, intLen is ToUint32(len); if it differs
                // from len, throw a RangeError.
                Some(n) => {
                    let int_len = f64::from(number::to_uint32(n));
                    if int_len != n {
                        return Err(it.throw_error(ErrorType::Range, "invalid array length"));
                    }
                    int_len
                }
            };
            // Step 5e. Perform ! Set(array, "length", intLen, true).
            set_length(it, array, int_len)?;
            Ok(array)
        }
        // Step 6. Else: an array of the values.
        _ => {
            let n = values.len() as f64;
            let cap = u32::try_from(values.len()).unwrap_or(u32::MAX);
            // Step 6b. Let array be ? ArrayCreate(numberOfArgs, proto).
            let array = array_create(it, n, Some(proto), cap)?;
            keep(it, array)?;
            // Steps 6c-d. CreateDataPropertyOrThrow for each value.
            for (k, &v) in values.iter().enumerate() {
                create_index(it, array, k as f64, v)?;
            }
            // Step 6e. Return array.
            Ok(array)
        }
    }
}

/// `Array.of(...items)` (§23.1.2.3).
fn of(it: &mut Interp<'_, '_>, this: Value, items: &[Value]) -> Completion {
    // Step 1. Let len be the number of elements in items.
    let len = items.len() as f64;
    // Step 2. Let C be the this value.
    // Steps 3-4. A constructor makes A, else ArrayCreate(len).
    let a = if it.is_constructor(this) && builtin_of(it.s.nogc(), this) != Some(Builtin::Array) {
        it.construct_value(this, &[Value::number(len)])?
    } else {
        let cap = u32::try_from(items.len()).unwrap_or(u32::MAX);
        array_create(it, len, None, cap)?
    };
    keep(it, a)?;
    // Steps 5-6. CreateDataPropertyOrThrow(A, Pk, kValue) for each item.
    for (k, &v) in items.iter().enumerate() {
        create_index(it, a, k as f64, v)?;
    }
    // Step 7. Perform ? Set(A, "length", lenNumber, true).
    set_length(it, a, len)?;
    // Step 8. Return A.
    Ok(a)
}

// ---------------------------------------------------------------------
// Array.prototype.

/// `Array.prototype.at(index)` (§23.1.3.1).
fn at(it: &mut Interp<'_, '_>, this: Value, index: Value) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Step 3. Let relativeIndex be ? ToIntegerOrInfinity(index).
    let rel = to_integer_or_infinity(it, index)?;
    // Steps 4-5.
    let k = if rel >= 0.0 { rel } else { len + rel };
    // Step 6. If k < 0 or k >= len, return undefined.
    if k < 0.0 || k >= len {
        return Ok(Value::UNDEFINED);
    }
    // Step 7. Return ? Get(O, ! ToString(𝔽(k))).
    get_index(it, o, k)
}

/// IsConcatSpreadable(`o`) (§23.1.3.2.1) without `@@isConcatSpreadable`
/// (1.13c): IsArray.
fn is_concat_spreadable(it: &Interp<'_, '_>, o: Value) -> bool {
    // Step 1. If O is not an Object, return false. Steps 2-4: no
    // @@isConcatSpreadable yet. Step 5. Return ? IsArray(O).
    is_array(it, o)
}

/// `Array.prototype.concat(...items)` (§23.1.3.2).
fn concat(it: &mut Interp<'_, '_>, this: Value, items: &[Value]) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let A be ? ArraySpeciesCreate(O, 0).
    let (a, fresh) = species_create(it, o, 0.0, 0)?;
    keep(it, a)?;
    // Step 3. Let n be 0.
    let mut n = 0.0;
    let mut step = 0;
    // Step 4. Prepend O to items. Step 5. For each element E of items.
    for e in std::iter::once(o).chain(items.iter().copied()) {
        // Steps 5a-b. If E is concat-spreadable.
        if is_concat_spreadable(it, e) {
            // Step 5b.i. Let len be ? LengthOfArrayLike(E).
            let len = length_of(it, e)?;
            // Step 5b.ii. If n + len > 2^53 - 1, throw a TypeError.
            if n + len > MAX_LENGTH {
                return type_error(it, "the concatenated array is too long");
            }
            // Steps 5b.iii-iv. Copy each present element of E to A at n + k.
            let steps = if fresh && e != a {
                loop_steps(it, e, &[0.0], 0.0, len)
            } else {
                Steps::All(0.0, len)
            };
            for k in steps.iter(false) {
                poll(it, &mut step)?;
                if has_index(it, e, k) {
                    let mark = it.temps_mark();
                    let v = get_index(it, e, k)?;
                    keep(it, v)?;
                    create_index(it, a, n + k, v)?;
                    it.pop_temps(mark);
                }
            }
            n += len;
        } else {
            // Step 5c.i. If n >= 2^53 - 1, throw a TypeError.
            if n >= MAX_LENGTH {
                return type_error(it, "the concatenated array is too long");
            }
            // Step 5c.ii. Perform ? CreateDataPropertyOrThrow(A, n, E).
            create_index(it, a, n, e)?;
            n += 1.0;
        }
    }
    // Step 6. Perform ? Set(A, "length", 𝔽(n), true).
    set_length(it, a, n)?;
    // Step 7. Return A.
    Ok(a)
}

/// `Array.prototype.fill(value, start, end)` (§23.1.3.7).
fn fill(
    it: &mut Interp<'_, '_>,
    this: Value,
    value: Value,
    start: Value,
    end: Value,
) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Steps 3-6. The first index.
    let k = relative(it, start, len, 0.0)?;
    // Steps 7-10. The end.
    let end = relative(it, end, len, len)?;
    // Step 11. Set every index from k to end.
    let mut step = 0;
    let mut i = k;
    while i < end {
        poll(it, &mut step)?;
        set_index(it, o, i, value)?;
        i += 1.0;
    }
    // Step 12. Return O.
    Ok(o)
}

/// The first index of a forward search from `from_index` (§23.1.3.16
/// steps 4-8, §23.1.3.17 steps 4-10): `None` if there is nothing to
/// search.
fn search_start(
    it: &mut Interp<'_, '_>,
    from_index: Value,
    len: f64,
) -> Result<Option<f64>, Thrown> {
    // Let n be ? ToIntegerOrInfinity(fromIndex) (undefined gives 0).
    let n = to_integer_or_infinity(it, from_index)?;
    // If n = +∞, return the not-found result; -∞ is 0.
    if n == f64::INFINITY {
        return Ok(None);
    }
    // n >= 0: k = n; else k = max(len + n, 0).
    let k = if n >= 0.0 { n } else { (len + n).max(0.0) };
    Ok((k < len).then_some(k))
}

/// `Array.prototype.includes(searchElement, fromIndex)` (§23.1.3.16).
fn includes(it: &mut Interp<'_, '_>, this: Value, search: Value, from_index: Value) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Step 3. If len = 0, return false.
    if len == 0.0 {
        return Ok(Value::FALSE);
    }
    // Steps 4-10.
    let Some(start) = search_start(it, from_index, len)? else {
        return Ok(Value::FALSE);
    };
    // Step 11. Each index from start: Get, then SameValueZero. A hole
    // reads undefined.
    let steps = loop_steps(it, o, &[0.0], start, len);
    let searched = match &steps {
        Steps::All(lo, hi) => hi - lo,
        Steps::Few(v) => v.len() as f64,
    };
    if search.is_undefined() && searched < len - start {
        // A skipped index is absent: Get gives undefined. Nothing
        // observable happens in between, so the answer is known.
        return Ok(Value::TRUE);
    }
    let mut step = 0;
    for k in steps.iter(false) {
        poll(it, &mut step)?;
        let v = get_index(it, o, k)?;
        if same_value_zero(it, v, search) {
            return Ok(Value::TRUE);
        }
    }
    // Step 12. Return false.
    Ok(Value::FALSE)
}

/// `Array.prototype.indexOf(searchElement, fromIndex)` (§23.1.3.17).
fn index_of(it: &mut Interp<'_, '_>, this: Value, search: Value, from_index: Value) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Step 3. If len = 0, return -1.
    if len == 0.0 {
        return Ok(Value::from_i32(-1));
    }
    // Steps 4-10.
    let Some(start) = search_start(it, from_index, len)? else {
        return Ok(Value::from_i32(-1));
    };
    // Step 11. Each present index from start: Get, then
    // IsStrictlyEqual.
    let mut step = 0;
    for k in loop_steps(it, o, &[0.0], start, len).iter(false) {
        poll(it, &mut step)?;
        if has_index(it, o, k) {
            let v = get_index(it, o, k)?;
            if strictly_equal(it, v, search) {
                return Ok(Value::number(k));
            }
        }
    }
    // Step 12. Return -1.
    Ok(Value::from_i32(-1))
}

/// `Array.prototype.lastIndexOf(searchElement [, fromIndex])`
/// (§23.1.3.20).
fn last_index_of(
    it: &mut Interp<'_, '_>,
    this: Value,
    search: Value,
    from_index: Option<Value>,
) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Step 3. If len = 0, return -1.
    if len == 0.0 {
        return Ok(Value::from_i32(-1));
    }
    // Steps 4-5. If fromIndex is present, n = ? ToIntegerOrInfinity
    // (fromIndex); else n = len - 1.
    let n = match from_index {
        Some(f) => to_integer_or_infinity(it, f)?,
        None => len - 1.0,
    };
    // Step 6. If n = -∞, return -1.
    if n == f64::NEG_INFINITY {
        return Ok(Value::from_i32(-1));
    }
    // Steps 7-8. k = min(n, len - 1), or len + n for a negative n.
    let k = if n >= 0.0 { n.min(len - 1.0) } else { len + n };
    // Step 9. Each present index from k down to 0.
    let mut step = 0;
    for i in loop_steps(it, o, &[0.0], 0.0, k + 1.0).iter(true) {
        poll(it, &mut step)?;
        if has_index(it, o, i) {
            let v = get_index(it, o, i)?;
            if strictly_equal(it, v, search) {
                return Ok(Value::number(i));
            }
        }
    }
    // Step 10. Return -1.
    Ok(Value::from_i32(-1))
}

/// `Array.prototype.join(separator)` (§23.1.3.18).
fn join(it: &mut Interp<'_, '_>, this: Value, separator: Value) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Steps 3-4. The separator: "," if undefined, else ? ToString.
    let sep: Vec<u16> = if separator.is_undefined() {
        vec![u16::from(b',')]
    } else {
        props::to_string(it, separator)?
    };
    // len - 1 separators that can't fit in a string: fail before any
    // element is read.
    if len > 1.0 && (sep.len() as f64) * (len - 1.0) > MAX_STRING_UNITS as f64 {
        return it.fail();
    }
    // Step 5. Let R be the empty String.
    let mut r: Vec<u16> = Vec::new();
    // Step 6-7. For each k: the separator first (but before index 0),
    // then the element's string (empty for undefined, null or a hole).
    // A run of holes adds only separators; it is skipped in one go when
    // no script code has run since the present indices were found.
    let mut present: Option<Present> = None;
    let mut k = 0.0;
    let mut step = 0;
    while k < len {
        poll(it, &mut step)?;
        if k > 0.0 {
            r.extend_from_slice(&sep);
        }
        let element = get_index(it, o, k)?;
        if element.is_undefined() && k < NAME_KEYS_FROM && !has_index(it, o, k) {
            // A hole: find the next present index (or the end).
            let hi = len.min(NAME_KEYS_FROM);
            let next = match &present {
                Some(p) => p.next_after(k).unwrap_or(hi),
                None => {
                    // Since script code ran: probe a short run of holes
                    // first, and find every present index only for a
                    // long one.
                    let mut i = k + 1.0;
                    while i < hi && i < k + 64.0 && !has_index(it, o, i) {
                        i += 1.0;
                    }
                    if i < hi && i >= k + 64.0 {
                        let p = present.insert(Present::new(it, o, k, hi));
                        p.next_after(k).unwrap_or(hi)
                    } else {
                        i
                    }
                }
            };
            // Indices k+1 .. next are holes: their separators only.
            let skipped = next - k - 1.0;
            if skipped > 0.0 && !sep.is_empty() {
                if r.len() as f64 + skipped * sep.len() as f64 > MAX_STRING_UNITS as f64 {
                    return it.fail();
                }
                for _ in 0..skipped as u64 {
                    r.extend_from_slice(&sep);
                }
            }
            k = next;
            continue;
        }
        if !element.is_nullish() {
            let mark = it.temps_mark();
            if object_of(it, element).is_some() {
                // Its toString or valueOf may change O; it stays
                // reachable while they run.
                present = None;
                keep(it, element)?;
            }
            let s = props::to_string(it, element)?;
            it.pop_temps(mark);
            r.extend_from_slice(&s);
        }
        if r.len() > MAX_STRING_UNITS {
            return it.fail();
        }
        k += 1.0;
    }
    // Step 8. Return R.
    it.make_string(&r)
}

/// `Array.prototype.pop()` (§23.1.3.22).
fn pop(it: &mut Interp<'_, '_>, this: Value) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Step 3. If len = 0: Set(O, "length", +0𝔽, true), return undefined.
    if len == 0.0 {
        set_length(it, o, 0.0)?;
        return Ok(Value::UNDEFINED);
    }
    // Step 4a. Let newLen be len - 1.
    let new_len = len - 1.0;
    // Step 4c. Let element be ? Get(O, index).
    let element = get_index(it, o, new_len)?;
    keep(it, element)?;
    // Step 4d. Perform ? DeletePropertyOrThrow(O, index).
    delete_index(it, o, new_len)?;
    // Step 4e. Perform ? Set(O, "length", 𝔽(newLen), true).
    set_length(it, o, new_len)?;
    // Step 4f. Return element.
    Ok(element)
}

/// `Array.prototype.push(...items)` (§23.1.3.23).
fn push(it: &mut Interp<'_, '_>, this: Value, items: &[Value]) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Fast path: an array with room in its dense store, where nothing
    // can refuse the new elements (with no items, `length` is still set,
    // which a frozen array refuses).
    if let Some(obj) = object_of(it, o).filter(|_| !items.is_empty()) {
        let nogc = it.s.nogc();
        if elements::is_array(nogc, obj) && !elements::non_writable_made() {
            let mut done = 0;
            while done < items.len() && elements::append_in_place(nogc, obj, items[done]) {
                done += 1;
            }
            if done == items.len() {
                return Ok(Value::number(f64::from(elements::length(nogc, obj))));
            }
            // The rest take the general path from the new length.
            return push_from(it, o, &items[done..]);
        }
    }
    push_from(it, o, items)
}

/// Steps 2-7 of `push` on object `o`.
fn push_from(it: &mut Interp<'_, '_>, o: Value, items: &[Value]) -> Completion {
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let mut len = length_of(it, o)?;
    // Step 3-4. If len + argCount > 2^53 - 1, throw a TypeError.
    if len + items.len() as f64 > MAX_LENGTH {
        return type_error(it, "the array would be too long");
    }
    // Step 5. For each element E of items: Set(O, len, E, true), len + 1.
    for &e in items {
        set_index(it, o, len, e)?;
        len += 1.0;
    }
    // Step 6. Perform ? Set(O, "length", 𝔽(len), true).
    set_length(it, o, len)?;
    // Step 7. Return 𝔽(len).
    Ok(Value::number(len))
}

/// `Array.prototype.reverse()` (§23.1.3.26).
fn reverse(it: &mut Interp<'_, '_>, this: Value) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Step 3. Let middle be floor(len / 2).
    let middle = (len / 2.0).floor();
    // Step 4-5. Swap lower and upper = len - lower - 1 while lower ≠
    // middle. Step `lower` touches lower and len - 1 - lower, which is
    // `lower + (len - 1 - 2 * lower)`: found by mirroring instead.
    let steps = mirrored_steps(it, o, len, middle);
    let mut step = 0;
    for lower in steps.iter(false) {
        poll(it, &mut step)?;
        let mark = it.temps_mark();
        // Step 5a. Let upper be len - lower - 1.
        let upper = len - lower - 1.0;
        // Steps 5d-e. lowerExists, then lowerValue.
        let lower_exists = has_index(it, o, lower);
        let lower_value = if lower_exists {
            let v = get_index(it, o, lower)?;
            keep(it, v)?;
            v
        } else {
            Value::UNDEFINED
        };
        // Steps 5f-g. upperExists, then upperValue.
        let upper_exists = has_index(it, o, upper);
        let upper_value = if upper_exists {
            let v = get_index(it, o, upper)?;
            keep(it, v)?;
            v
        } else {
            Value::UNDEFINED
        };
        match (lower_exists, upper_exists) {
            // Step 5h.
            (true, true) => {
                set_index(it, o, lower, upper_value)?;
                set_index(it, o, upper, lower_value)?;
            }
            // Step 5i.
            (false, true) => {
                set_index(it, o, lower, upper_value)?;
                delete_index(it, o, upper)?;
            }
            // Step 5j.
            (true, false) => {
                delete_index(it, o, lower)?;
                set_index(it, o, upper, lower_value)?;
            }
            // Step 5k. Neither: nothing.
            (false, false) => {}
        }
        it.pop_temps(mark);
    }
    // Step 6. Return O.
    Ok(o)
}

/// The steps `lower` in `0..middle` of `reverse` that touch a present
/// index (`lower` or `len - 1 - lower`), or all of them.
fn mirrored_steps(it: &Interp<'_, '_>, o: Value, len: f64, middle: f64) -> Steps {
    if len > NAME_KEYS_FROM {
        return Steps::All(0.0, middle);
    }
    if mostly_dense(it, o, middle) {
        return Steps::All(0.0, middle);
    }
    let p = Present::new(it, o, 0.0, len);
    if p.0.len() as f64 >= middle {
        return Steps::All(0.0, middle);
    }
    let mut v: Vec<f64> =
        p.0.iter()
            .map(|&s| {
                let s = f64::from(s);
                if s < middle {
                    s
                } else {
                    len - 1.0 - s
                }
            })
            .filter(|&k| k >= 0.0 && k < middle)
            .collect();
    v.sort_unstable_by(f64::total_cmp);
    v.dedup();
    Steps::Few(v)
}

/// `Array.prototype.shift()` (§23.1.3.27).
fn shift(it: &mut Interp<'_, '_>, this: Value) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Step 3. If len = 0: Set(O, "length", +0𝔽, true), return undefined.
    if len == 0.0 {
        set_length(it, o, 0.0)?;
        return Ok(Value::UNDEFINED);
    }
    // Step 4. Let first be ? Get(O, "0").
    let first = get_index(it, o, 0.0)?;
    keep(it, first)?;
    // Steps 5-6. Move each index k in 1..len down to k - 1.
    move_elements(it, o, 1.0, len, -1.0, false)?;
    // Step 7. Perform ? DeletePropertyOrThrow(O, ! ToString(𝔽(len - 1))).
    delete_index(it, o, len - 1.0)?;
    // Step 8. Perform ? Set(O, "length", 𝔽(len - 1), true).
    set_length(it, o, len - 1.0)?;
    // Step 9. Return first.
    Ok(first)
}

/// The element-moving loop of `shift`, `unshift` and `splice`: for
/// each `from` in `lo..hi` (ascending, or descending), copy index
/// `from` to `from + by` if present, else delete `from + by`.
fn move_elements(
    it: &mut Interp<'_, '_>,
    o: Value,
    lo: f64,
    hi: f64,
    by: f64,
    descending: bool,
) -> Result<(), Thrown> {
    if hi - lo > 16.0 && move_in_store(it, o, lo, hi, by, descending)? {
        return Ok(());
    }
    let mut step = 0;
    for from in loop_steps(it, o, &[0.0, by], lo, hi).iter(descending) {
        poll(it, &mut step)?;
        let to = from + by;
        // If fromPresent: Set(O, to, ? Get(O, from), true); else
        // DeletePropertyOrThrow(O, to).
        if has_index(it, o, from) {
            let mark = it.temps_mark();
            let v = get_index(it, o, from)?;
            keep(it, v)?;
            set_index(it, o, to, v)?;
            it.pop_temps(mark);
        } else {
            delete_index(it, o, to)?;
        }
    }
    Ok(())
}

/// [`move_elements`] for a dense array whose prototypes have no
/// elements: the moves happen inside its store ([`elements::move_dense`]),
/// which is what the steps would do one by one, since nothing can observe
/// them. A move up first takes its top step the slow way, which grows the
/// store and the length to fit. `false` if it doesn't apply (nothing
/// done).
fn move_in_store(
    it: &mut Interp<'_, '_>,
    o: Value,
    lo: f64,
    hi: f64,
    by: f64,
    descending: bool,
) -> Result<bool, Thrown> {
    if hi > NAME_KEYS_FROM || hi - 1.0 + by >= NAME_KEYS_FROM || lo + by < 0.0 {
        return Ok(false);
    }
    let Some(obj) = object_of(it, o) else {
        return Ok(false);
    };
    let nogc = it.s.nogc();
    if !elements::is_array(nogc, obj) || elements::dense_capacity(nogc, obj).is_none() {
        return Ok(false);
    }
    let mut proto = props::prototype_value(it, o);
    while let Some(p) = object_of(it, proto) {
        if !elements::keys(it.s.nogc(), p).is_empty() {
            return Ok(false);
        }
        proto = props::prototype_value(it, proto);
    }
    let mut hi = hi;
    if descending && by > 0.0 {
        // The top step: Set (or delete) at hi - 1 + by.
        let from = hi - 1.0;
        if has_index(it, o, from) {
            let mark = it.temps_mark();
            let v = get_index(it, o, from)?;
            keep(it, v)?;
            set_index(it, o, from + by, v)?;
            it.pop_temps(mark);
        } else {
            delete_index(it, o, from + by)?;
            // A delete doesn't grow the length: the general path.
            return move_rest_down(it, o, lo, from, by);
        }
        hi = from;
    }
    let obj = object_of(it, o).expect("an object");
    if elements::move_dense(it.s.nogc(), obj, lo as u32, hi as u32, by as i64) {
        return Ok(true);
    }
    if descending && by > 0.0 {
        // Refused after the top step: the rest the slow way.
        return move_rest_down(it, o, lo, hi, by);
    }
    // Refused with nothing done: the caller takes the general path.
    Ok(false)
}

/// The remaining steps `lo..hi` (descending) of a move up the slow way;
/// `true`: the move is done.
fn move_rest_down(
    it: &mut Interp<'_, '_>,
    o: Value,
    lo: f64,
    hi: f64,
    by: f64,
) -> Result<bool, Thrown> {
    let mut step = 0;
    for from in loop_steps(it, o, &[0.0, by], lo, hi).iter(true) {
        poll(it, &mut step)?;
        let to = from + by;
        if has_index(it, o, from) {
            let mark = it.temps_mark();
            let v = get_index(it, o, from)?;
            keep(it, v)?;
            set_index(it, o, to, v)?;
            it.pop_temps(mark);
        } else {
            delete_index(it, o, to)?;
        }
    }
    Ok(true)
}

/// `Array.prototype.slice(start, end)` (§23.1.3.28).
fn slice(it: &mut Interp<'_, '_>, this: Value, start: Value, end: Value) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Steps 3-6. k, the first index.
    let k = relative(it, start, len, 0.0)?;
    // Steps 7-10. final, the end.
    let fin = relative(it, end, len, len)?;
    // Step 11. Let count be max(final - k, 0).
    let count = (fin - k).max(0.0);
    // Step 12. Let A be ? ArraySpeciesCreate(O, count).
    let (a, fresh) = species_create(it, o, count, 0)?;
    keep(it, a)?;
    // Steps 13-15. Copy each present index k to n = k - start.
    copy_range(it, o, a, fresh, k, fin)?;
    // Step 16. Perform ? Set(A, "length", 𝔽(n), true).
    set_length(it, a, count)?;
    // Step 17. Return A.
    Ok(a)
}

/// Copies each index in `lo..hi` of `o` present on its chain to
/// `lo` less in `a` (CreateDataPropertyOrThrow): `slice` steps 13-15 and
/// `splice` step 11. `fresh`: `a` is a new array no script has seen.
fn copy_range(
    it: &mut Interp<'_, '_>,
    o: Value,
    a: Value,
    fresh: bool,
    lo: f64,
    hi: f64,
) -> Result<(), Thrown> {
    let steps = if fresh && a != o {
        loop_steps(it, o, &[0.0], lo, hi)
    } else {
        Steps::All(lo, hi.max(lo))
    };
    let mut step = 0;
    for k in steps.iter(false) {
        poll(it, &mut step)?;
        if has_index(it, o, k) {
            let mark = it.temps_mark();
            let v = get_index(it, o, k)?;
            keep(it, v)?;
            create_index(it, a, k - lo, v)?;
            it.pop_temps(mark);
        }
    }
    Ok(())
}

/// `Array.prototype.splice(start, deleteCount, ...items)` (§23.1.3.31).
fn splice(it: &mut Interp<'_, '_>, this: Value, args: &[Value]) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Steps 3-6. actualStart.
    let start = args.first().copied().unwrap_or(Value::UNDEFINED);
    let actual_start = relative(it, start, len, 0.0)?;
    // Step 7. Let itemCount be the number of elements in items.
    let items = args.get(2..).unwrap_or(&[]);
    let item_count = items.len() as f64;
    // Steps 8-10. actualDeleteCount.
    let actual_delete_count = match args.len() {
        // Step 8. start not present: 0.
        0 => 0.0,
        // Step 9. deleteCount not present: len - actualStart.
        1 => len - actual_start,
        // Step 10. Clamp ? ToIntegerOrInfinity(deleteCount) to
        // 0..=len - actualStart.
        _ => {
            let dc = to_integer_or_infinity(it, args[1])?;
            dc.clamp(0.0, len - actual_start)
        }
    };
    // Step 11. If len + itemCount - actualDeleteCount > 2^53 - 1, throw
    // a TypeError.
    if len + item_count - actual_delete_count > MAX_LENGTH {
        return type_error(it, "the array would be too long");
    }
    // Step 12. Let A be ? ArraySpeciesCreate(O, actualDeleteCount).
    let (a, fresh) = species_create(it, o, actual_delete_count, 0)?;
    keep(it, a)?;
    // Steps 13-14. Copy the deleted elements to A.
    copy_range(
        it,
        o,
        a,
        fresh,
        actual_start,
        actual_start + actual_delete_count,
    )?;
    // Step 15. Perform ? Set(A, "length", 𝔽(actualDeleteCount), true).
    set_length(it, a, actual_delete_count)?;
    // Step 16-17 (items is a list). Step 18.
    if item_count < actual_delete_count {
        // Step 18a-b. Move from k + actualDeleteCount to k + itemCount
        // for k in actualStart..len - actualDeleteCount, ascending.
        let by = item_count - actual_delete_count;
        move_elements(it, o, actual_start + actual_delete_count, len, by, false)?;
        // Step 18c-d. Delete from len - 1 down to len - actualDeleteCount
        // + itemCount.
        let new_len = len - actual_delete_count + item_count;
        delete_down(it, o, new_len, len)?;
    } else if item_count > actual_delete_count {
        // Step 19. Move from k + actualDeleteCount - 1 to k + itemCount - 1
        // for k from len - actualDeleteCount down to actualStart + 1.
        let by = item_count - actual_delete_count;
        move_elements(it, o, actual_start + actual_delete_count, len, by, true)?;
    }
    // Steps 20-21. Set the items from actualStart.
    for (i, &e) in items.iter().enumerate() {
        set_index(it, o, actual_start + i as f64, e)?;
    }
    // Step 22. Perform ? Set(O, "length", 𝔽(len - actualDeleteCount +
    // itemCount), true).
    set_length(it, o, len - actual_delete_count + item_count)?;
    // Step 23. Return A.
    Ok(a)
}

/// DeletePropertyOrThrow for each index from `hi - 1` down to `lo`
/// (only those present on `o` itself matter).
fn delete_down(it: &mut Interp<'_, '_>, o: Value, lo: f64, hi: f64) -> Result<(), Thrown> {
    let mut step = 0;
    for k in loop_steps(it, o, &[0.0], lo, hi).iter(true) {
        poll(it, &mut step)?;
        delete_index(it, o, k)?;
    }
    Ok(())
}

/// `Array.prototype.toString()` (§23.1.3.36).
fn to_string(it: &mut Interp<'_, '_>, this: Value) -> Completion {
    // Step 1. Let array be ? ToObject(this value).
    let array = to_object(it, this)?;
    // Step 2. Let func be ? Get(array, "join").
    let k = props::atom(it, "join")?;
    let func = get(it, array, PropKey::Name(k), array)?;
    // Step 3. If IsCallable(func) is false, set func to the intrinsic
    // %Object.prototype.toString%.
    if !props::is_callable(it, func) {
        return super::call(
            it,
            Builtin::ObjectProtoToString,
            Value::UNDEFINED,
            array,
            &[],
            Value::UNDEFINED,
        );
    }
    // Step 4. Return ? Call(func, array).
    keep(it, func)?;
    it.call_value(func, array, &[])
}

/// `Array.prototype.unshift(...items)` (§23.1.3.37).
fn unshift(it: &mut Interp<'_, '_>, this: Value, items: &[Value]) -> Completion {
    // Step 1. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 2. Let len be ? LengthOfArrayLike(O).
    let len = length_of(it, o)?;
    // Step 3. Let argCount be the number of elements in items.
    let arg_count = items.len() as f64;
    // Step 4. If argCount > 0.
    if arg_count > 0.0 {
        // Step 4a. If len + argCount > 2^53 - 1, throw a TypeError.
        if len + arg_count > MAX_LENGTH {
            return type_error(it, "the array would be too long");
        }
        // Steps 4b-c. Move each index from len - 1 down to 0 up by
        // argCount.
        move_elements(it, o, 0.0, len, arg_count, true)?;
        // Steps 4d-f. Set the items from index 0.
        for (j, &e) in items.iter().enumerate() {
            set_index(it, o, j as f64, e)?;
        }
    }
    // Step 5. Perform ? Set(O, "length", 𝔽(len + argCount), true).
    set_length(it, o, len + arg_count)?;
    // Step 6. Return 𝔽(len + argCount).
    Ok(Value::number(len + arg_count))
}
