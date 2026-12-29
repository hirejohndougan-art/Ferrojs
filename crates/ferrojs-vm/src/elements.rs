//! Indexed properties and arrays (ARCHITECTURE.md §7.1, D-040).
//!
//! An object's integer-indexed properties live in its elements store,
//! apart from its named properties: keys `0 ..= 2^32 - 2` (array
//! indices). The interpreter and built-ins route such keys here; named
//! keys never hold array indices. Elements are data properties; in a
//! dense store every element is plain (writable, enumerable,
//! configurable). An element with other attributes (task 1.13a, D-071:
//! `Object.defineProperty`, `freeze`, `seal`) turns the store sparse,
//! where each entry keeps its own attributes. Accessor elements don't
//! exist yet.
//!
//! The store is an `Elements` cell (kind 6):
//!
//! ```text
//!  0  header   kind | flags << 8 | capacity << 32
//!  8  length   the array length (arrays only)
//! 12  count    sparse: entries in use
//! 16  data     dense: `capacity` values, holes hold the internal
//!              uninitialized marker; sparse: 16-byte entries of index
//!              (u32), attributes (u32, below) and value, in no order
//! ```
//!
//! A sparse entry's attribute word holds the attributes it lacks
//! (`NOT_WRITABLE`, `NOT_ENUMERABLE`, `NOT_CONFIGURABLE`), so 0 is a plain
//! element. Header flag [`LENGTH_READONLY`] marks an array whose `length`
//! is not writable (a frozen array).
//!
//! Dense stores grow by doubling. Writing at an index of twice the
//! capacity plus 8 or more (or of 2^20 or more) turns the store sparse for
//! good; sparse lookup is linear in Phase 1. An array is an ordinary
//! object with the `ARRAY` flag in its header; its `length` lives in the
//! elements header (callers expose it as the `length` property).

use ferrojs_core::gc::{Root, Scope};
use ferrojs_core::{AllocError, Gc, NoGc, Unbound};
use ferrojs_value::Value;

use crate::object::{self, Descriptor, Object};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::shape::{self, Attrs};
use crate::{CellKind, RootedValue, Tables};

/// Type marker for elements cells.
pub struct Elements;

/// The largest array index.
pub const MAX_INDEX: u32 = u32::MAX - 1;
/// Dense stores never grow past this many slots.
pub(crate) const DENSE_LIMIT: u32 = 1 << 20;

pub(crate) const SPARSE: u64 = 1 << 8;
/// Header flag: the array's `length` is not writable.
pub(crate) const LENGTH_READONLY: u64 = 1 << 9;
/// Header flag of a dense store: every element is enumerable and
/// neither writable nor configurable (a String object's indices, task
/// 1.13d, D-074). A different element turns the store sparse first.
pub(crate) const DENSE_FROZEN: u64 = 1 << 10;
/// Header flags a new store keeps from the one it replaces.
const KEPT_FLAGS: u64 = LENGTH_READONLY;
const NOT_WRITABLE: u32 = 1;
const NOT_ENUMERABLE: u32 = 2;
const NOT_CONFIGURABLE: u32 = 4;
pub(crate) const LENGTH: u32 = 8;
pub(crate) const COUNT: u32 = 12;
pub(crate) const DATA: u32 = 16;
const ENTRY: u32 = 16;

/// Object header flag: the object is an Array exotic object.
pub(crate) const ARRAY: u64 = 1 << 8;

fn hole() -> u64 {
    Value::UNINITIALIZED.to_bits()
}

fn store<'a>(nogc: NoGc<'a>, o: Gc<'_, Object>) -> Option<Gc<'a, Elements>> {
    nogc.read_ref(o, object::ELEMENTS)
}

fn cap_of(nogc: NoGc<'_>, e: Gc<'_, Elements>) -> u32 {
    (nogc.read_u64(e, 0) >> 32) as u32
}

fn is_sparse(nogc: NoGc<'_>, e: Gc<'_, Elements>) -> bool {
    nogc.read_u64(e, 0) & SPARSE != 0
}

/// Whether `o` is an array.
pub fn is_array(nogc: NoGc<'_>, o: Gc<'_, Object>) -> bool {
    nogc.read_u64(o, 0) & ARRAY != 0
}

/// A new empty array with prototype `proto`.
pub fn new_array(
    s: &mut Scope<'_>,
    t: &mut Tables,
    proto: Option<Root<'_, Object>>,
) -> Result<Unbound<Object>, AllocError> {
    new_array_with(s, t, proto, 0)
}

/// A new empty array with room for `cap` elements (at most the dense
/// limit).
pub fn new_array_with(
    s: &mut Scope<'_>,
    t: &mut Tables,
    proto: Option<Root<'_, Object>>,
    cap: u32,
) -> Result<Unbound<Object>, AllocError> {
    let o = object::new_object(s, t, proto, 0)?.bind(s.nogc());
    let o = s.root(o);
    let e = alloc_dense(s, cap.min(DENSE_LIMIT))?;
    let nogc = s.nogc();
    let obj = o.get(nogc);
    let h = nogc.read_u64(obj, 0);
    nogc.write_u32(obj, 0, (h | ARRAY) as u32);
    nogc.write_ref(obj, object::ELEMENTS, Some(e.bind(nogc)));
    Ok(obj.unbind())
}

/// An array's length (0 for other objects).
pub fn length(nogc: NoGc<'_>, o: Gc<'_, Object>) -> u32 {
    match store(nogc, o) {
        Some(e) if is_array(nogc, o) => nogc.read_u32(e, LENGTH),
        _ => 0,
    }
}

fn alloc_dense(s: &mut Scope<'_>, cap: u32) -> Result<Unbound<Elements>, AllocError> {
    let size = DATA
        .checked_add(cap.checked_mul(8).ok_or(AllocError::BadSize(u64::MAX))?)
        .ok_or(AllocError::BadSize(u64::MAX))?;
    let cell = s.alloc::<Elements>(size)?;
    let nogc = s.nogc();
    let e = cell.bind(nogc);
    for i in 0..cap {
        nogc.write_u64(e, DATA + 8 * i, hole());
    }
    nogc.write_u64(e, 0, CellKind::Elements as u64 | (cap as u64) << 32);
    Ok(e.unbind())
}

/// A dense store of `cap` holes (a mapped arguments object's parameter
/// map, task 1.12d).
pub(crate) fn new_holes(s: &mut Scope<'_>, cap: u32) -> Result<Unbound<Elements>, AllocError> {
    alloc_dense(s, cap)
}

/// Slot `i` of dense store `e`, as raw bits (a hole is the uninitialized
/// marker); `None` past its capacity or for a sparse store.
pub(crate) fn dense_bits(nogc: NoGc<'_>, e: Gc<'_, Elements>, i: u32) -> Option<u64> {
    (!is_sparse(nogc, e) && i < cap_of(nogc, e)).then(|| nogc.read_u64(e, DATA + 8 * i))
}

/// Writes `v` into slot `i` of dense store `e` (which must have it).
pub(crate) fn write_dense(nogc: NoGc<'_>, e: Gc<'_, Elements>, i: u32, v: Value) {
    debug_assert!(dense_bits(nogc, e, i).is_some(), "slot out of range");
    let bits = v.to_bits();
    let referent = crate::value_ref(bits).and_then(|r| nogc.handle::<()>(r));
    nogc.write_value_bits(e, DATA + 8 * i, bits, referent);
}

/// [`write_dense`] for bits from a rooted value.
pub(crate) fn write_dense_bits(
    nogc: NoGc<'_>,
    e: Gc<'_, Elements>,
    i: u32,
    bits: u64,
    referent: Option<Gc<'_, ()>>,
) {
    debug_assert!(dense_bits(nogc, e, i).is_some(), "slot out of range");
    nogc.write_value_bits(e, DATA + 8 * i, bits, referent);
}

/// Overwrites the own element at `index` of `o` in place if it exists:
/// no allocation. Returns whether it did.
pub(crate) fn overwrite_own(nogc: NoGc<'_>, o: Gc<'_, Object>, index: u32, v: Value) -> bool {
    let Some(e) = store(nogc, o) else {
        return false;
    };
    let bits = v.to_bits();
    let referent = crate::value_ref(bits).and_then(|r| nogc.handle::<()>(r));
    let at = if is_sparse(nogc, e) {
        match sparse_find(nogc, e, index) {
            Some(i) => DATA + ENTRY * i + 8,
            None => return false,
        }
    } else {
        if index >= cap_of(nogc, e) || nogc.read_u64(e, DATA + 8 * index) == hole() {
            return false;
        }
        DATA + 8 * index
    };
    nogc.write_value_bits(e, at, bits, referent);
    true
}

/// The own element at `index`, if present.
pub fn get_own(nogc: NoGc<'_>, o: Gc<'_, Object>, index: u32) -> Option<Value> {
    let e = store(nogc, o)?;
    let bits = if is_sparse(nogc, e) {
        let i = sparse_find(nogc, e, index)?;
        nogc.read_u64(e, DATA + ENTRY * i + 8)
    } else {
        if index >= cap_of(nogc, e) {
            return None;
        }
        nogc.read_u64(e, DATA + 8 * index)
    };
    if bits == hole() {
        return None;
    }
    Some(Value::from_bits_checked(bits).expect("elements hold valid values"))
}

/// The attributes of sparse entry `i` (a dense element is plain).
fn entry_attrs(nogc: NoGc<'_>, e: Gc<'_, Elements>, i: u32) -> Attrs {
    let not = nogc.read_u32(e, DATA + ENTRY * i + 4);
    let mut a = Attrs(0);
    for (bit, attr) in [
        (NOT_WRITABLE, Attrs::WRITABLE),
        (NOT_ENUMERABLE, Attrs::ENUMERABLE),
        (NOT_CONFIGURABLE, Attrs::CONFIGURABLE),
    ] {
        if not & bit == 0 {
            a = a.with(attr);
        }
    }
    a
}

/// Whether a non-writable element has ever been made, in any engine of
/// this process: until then no prototype can hold one, and [`set`] skips
/// looking (a hint that only ever turns on, D-071).
static NON_WRITABLE_MADE: AtomicBool = AtomicBool::new(false);

/// Whether a non-writable element may exist anywhere ([`NON_WRITABLE_MADE`]):
/// until one does, no prototype can refuse a new element.
pub(crate) fn non_writable_made() -> bool {
    NON_WRITABLE_MADE.load(Ordering::Relaxed)
}

/// The attribute word for `attrs` (a data property's).
fn attr_word(attrs: Attrs) -> u32 {
    if !attrs.contains(Attrs::WRITABLE) {
        NON_WRITABLE_MADE.store(true, Ordering::Relaxed);
    }
    let mut not = 0;
    for (bit, attr) in [
        (NOT_WRITABLE, Attrs::WRITABLE),
        (NOT_ENUMERABLE, Attrs::ENUMERABLE),
        (NOT_CONFIGURABLE, Attrs::CONFIGURABLE),
    ] {
        if !attrs.contains(attr) {
            not |= bit;
        }
    }
    not
}

/// The own element at `index` and its attributes, if present.
pub fn get_own_property(nogc: NoGc<'_>, o: Gc<'_, Object>, index: u32) -> Option<(Value, Attrs)> {
    let v = get_own(nogc, o, index)?;
    let e = store(nogc, o).expect("an element has a store");
    if !is_sparse(nogc, e) {
        return Some((v, dense_attrs(nogc, e)));
    }
    let i = sparse_find(nogc, e, index).expect("an element of a sparse store");
    Some((v, entry_attrs(nogc, e, i)))
}

/// The attributes of every element of dense store `e`.
fn dense_attrs(nogc: NoGc<'_>, e: Gc<'_, Elements>) -> Attrs {
    if nogc.read_u64(e, 0) & DENSE_FROZEN != 0 {
        Attrs::ENUMERABLE
    } else {
        Attrs::DEFAULT
    }
}

/// Whether `e` is a dense store with [`DENSE_FROZEN`].
fn dense_frozen(nogc: NoGc<'_>, e: Gc<'_, Elements>) -> bool {
    nogc.read_u64(e, 0) & (DENSE_FROZEN | SPARSE) == DENSE_FROZEN
}

/// Every own element with its value and attributes, ascending by
/// index (one pass over the store, for callers that visit them all).
pub fn entries(nogc: NoGc<'_>, o: Gc<'_, Object>) -> Vec<(u32, Value, Attrs)> {
    let Some(e) = store(nogc, o) else {
        return Vec::new();
    };
    let value = |bits| Value::from_bits_checked(bits).expect("elements hold valid values");
    if is_sparse(nogc, e) {
        let mut v: Vec<(u32, Value, Attrs)> = (0..nogc.read_u32(e, COUNT))
            .map(|i| {
                let at = DATA + ENTRY * i;
                (
                    nogc.read_u32(e, at),
                    value(nogc.read_u64(e, at + 8)),
                    entry_attrs(nogc, e, i),
                )
            })
            .collect();
        v.sort_unstable_by_key(|x| x.0);
        v
    } else {
        let attrs = dense_attrs(nogc, e);
        (0..cap_of(nogc, e))
            .filter_map(|i| {
                let bits = nogc.read_u64(e, DATA + 8 * i);
                (bits != hole()).then(|| (i, value(bits), attrs))
            })
            .collect()
    }
}

/// Whether array `o`'s `length` is writable (always for non-arrays'
/// stores).
pub fn length_writable(nogc: NoGc<'_>, o: Gc<'_, Object>) -> bool {
    !matches!(store(nogc, o), Some(e) if nogc.read_u64(e, 0) & LENGTH_READONLY != 0)
}

/// Makes array `o`'s `length` non-writable.
pub fn set_length_readonly(nogc: NoGc<'_>, o: Gc<'_, Object>) {
    if let Some(e) = store(nogc, o) {
        let h = nogc.read_u64(e, 0);
        nogc.write_u32(e, 0, (h | LENGTH_READONLY) as u32);
    }
}

/// \[\[Get\]\] for an index: own, then up the prototype chain.
pub fn get(nogc: NoGc<'_>, o: Gc<'_, Object>, index: u32) -> Value {
    let mut cur = Some(o.cast::<Object>());
    while let Some(obj) = cur {
        if let Some(v) = get_own(nogc, obj, index) {
            return v;
        }
        cur = object::prototype(nogc, obj);
    }
    Value::UNDEFINED
}

/// The smallest own index in `from..to`, if any (task 1.13g): a dense
/// store looks at no slot past `to` or its capacity, a sparse one at
/// each entry once.
pub fn next_index(nogc: NoGc<'_>, o: Gc<'_, Object>, from: u32, to: u32) -> Option<u32> {
    let e = store(nogc, o)?;
    if is_sparse(nogc, e) {
        (0..nogc.read_u32(e, COUNT))
            .filter(|&i| nogc.read_u64(e, DATA + ENTRY * i + 8) != hole())
            .map(|i| nogc.read_u32(e, DATA + ENTRY * i))
            .filter(|&k| k >= from && k < to)
            .min()
    } else {
        (from..to.min(cap_of(nogc, e))).find(|&i| nogc.read_u64(e, DATA + 8 * i) != hole())
    }
}

/// The largest own index in `from..=upto`, if any (task 1.13g; the
/// mirror of [`next_index`]).
pub fn prev_index(nogc: NoGc<'_>, o: Gc<'_, Object>, from: u32, upto: u32) -> Option<u32> {
    let e = store(nogc, o)?;
    if is_sparse(nogc, e) {
        (0..nogc.read_u32(e, COUNT))
            .filter(|&i| nogc.read_u64(e, DATA + ENTRY * i + 8) != hole())
            .map(|i| nogc.read_u32(e, DATA + ENTRY * i))
            .filter(|&k| k >= from && k <= upto)
            .max()
    } else {
        let cap = cap_of(nogc, e);
        if cap == 0 || from >= cap {
            return None;
        }
        (from..=upto.min(cap - 1))
            .rev()
            .find(|&i| nogc.read_u64(e, DATA + 8 * i) != hole())
    }
}

fn sparse_find(nogc: NoGc<'_>, e: Gc<'_, Elements>, index: u32) -> Option<u32> {
    let count = nogc.read_u32(e, COUNT);
    (0..count).find(|&i| nogc.read_u32(e, DATA + ENTRY * i) == index)
}

/// The own element indices, ascending.
pub fn keys(nogc: NoGc<'_>, o: Gc<'_, Object>) -> Vec<u32> {
    let Some(e) = store(nogc, o) else {
        return Vec::new();
    };
    if is_sparse(nogc, e) {
        let count = nogc.read_u32(e, COUNT);
        let mut v: Vec<u32> = (0..count)
            .map(|i| nogc.read_u32(e, DATA + ENTRY * i))
            .collect();
        v.sort_unstable();
        v
    } else {
        (0..cap_of(nogc, e))
            .filter(|&i| nogc.read_u64(e, DATA + 8 * i) != hole())
            .collect()
    }
}

/// \[\[Set\]\] for an index with the object as receiver (OrdinarySet,
/// all elements being data properties): updates an own writable element
/// or adds one; adding needs an extensible object (and, past an array's
/// end, a writable `length`). An inherited non-writable element refuses.
/// Arrays grow their length past the index. Returns whether it
/// succeeded.
pub fn set(
    s: &mut Scope<'_>,
    o: Root<'_, Object>,
    index: u32,
    value: RootedValue<'_>,
) -> Result<bool, AllocError> {
    if index > MAX_INDEX {
        return Ok(false);
    }
    let nogc = s.nogc();
    let obj = o.get(nogc);
    // Fast path: an existing element of a dense store (always plain).
    let mut frozen = false;
    // Whether the fast path has already seen that `index` is not an own
    // element (a hole or past the end of a plain dense store), so the
    // lookup below would find nothing.
    let mut absent = false;
    if let Some(e) = store(nogc, obj) {
        let h = nogc.read_u64(e, 0);
        frozen = h & (SPARSE | DENSE_FROZEN) == DENSE_FROZEN;
        if h & (SPARSE | DENSE_FROZEN) == 0 {
            absent = true;
            let cap = (h >> 32) as u32;
            if index < cap {
                let at = DATA + 8 * index;
                if nogc.read_u64(e, at) != hole() {
                    let (bits, referent) = value.resolve(nogc);
                    nogc.write_value_bits(e, at, bits, referent);
                    return Ok(true);
                }
                // A new element with room in the store (D-139): nothing on
                // the chain can refuse it before a non-writable element
                // exists, so only the object's own checks apply (those of
                // the slow path below, in their cheapest form): it is
                // extensible and, at or past an array's end, the length
                // is writable.
                if !NON_WRITABLE_MADE.load(Ordering::Relaxed) && object::is_extensible(nogc, obj) {
                    let grows = is_array(nogc, obj) && index >= nogc.read_u32(e, LENGTH);
                    if !grows || h & LENGTH_READONLY == 0 {
                        let (bits, referent) = value.resolve(nogc);
                        nogc.write_value_bits(e, at, bits, referent);
                        if grows {
                            nogc.write_u32(e, LENGTH, index + 1);
                        }
                        return Ok(true);
                    }
                }
            }
        }
    }
    let own = if absent {
        None
    } else {
        get_own_property(nogc, obj, index)
    };
    match own {
        Some((_, attrs)) if !attrs.contains(Attrs::WRITABLE) => return Ok(false),
        Some(_) => {}
        None => {
            let sh = object::shape(nogc, obj);
            if !shape::is_extensible(nogc, sh) {
                return Ok(false);
            }
            // OrdinarySetWithOwnDescriptor step 2: an inherited
            // non-writable element decides. Only a sparse or frozen dense
            // store can hold one, so plain stores are passed over, and none
            // can exist before the first non-writable element is made.
            let mut proto = if NON_WRITABLE_MADE.load(Ordering::Relaxed) {
                shape::prototype(nogc, sh)
            } else {
                None
            };
            while let Some(p) = proto {
                if store(nogc, p).is_some_and(|e| is_sparse(nogc, e) || dense_frozen(nogc, e)) {
                    if let Some((_, attrs)) = get_own_property(nogc, p, index) {
                        if !attrs.contains(Attrs::WRITABLE) {
                            return Ok(false);
                        }
                        break;
                    }
                } else if get_own(nogc, p, index).is_some() {
                    break;
                }
                proto = object::prototype(nogc, p);
            }
            if is_array(nogc, obj) && index >= length(nogc, obj) && !length_writable(nogc, obj) {
                return Ok(false);
            }
        }
    }
    put(s, o, index, value, None, frozen)
}

/// Stores `value` at `index` (making room), with `attrs` if given (a
/// sparse store's entry; `None` keeps an existing entry's attributes and
/// makes a new one plain). Arrays grow their length past the index.
/// `frozen`: the store is a [`DENSE_FROZEN`] one (the caller has read
/// it).
fn put(
    s: &mut Scope<'_>,
    o: Root<'_, Object>,
    index: u32,
    value: RootedValue<'_>,
    attrs: Option<Attrs>,
    frozen: bool,
) -> Result<bool, AllocError> {
    if frozen || attrs.is_some_and(|a| a != Attrs::DEFAULT) {
        to_sparse(s, o)?;
    }
    make_room(s, o, index)?;
    let nogc = s.nogc();
    let obj = o.get(nogc);
    let e = store(nogc, obj).expect("make_room made a store");
    let (bits, referent) = value.resolve(nogc);
    if is_sparse(nogc, e) {
        let i = match sparse_find(nogc, e, index) {
            Some(i) => i,
            None => {
                let count = nogc.read_u32(e, COUNT);
                nogc.write_u32(e, DATA + ENTRY * count, index);
                nogc.write_u32(e, DATA + ENTRY * count + 4, 0);
                nogc.write_u32(e, COUNT, count + 1);
                count
            }
        };
        if let Some(a) = attrs {
            nogc.write_u32(e, DATA + ENTRY * i + 4, attr_word(a));
        }
        nogc.write_value_bits(e, DATA + ENTRY * i + 8, bits, referent);
    } else {
        nogc.write_value_bits(e, DATA + 8 * index, bits, referent);
    }
    if is_array(nogc, obj) && index >= nogc.read_u32(e, LENGTH) {
        nogc.write_u32(e, LENGTH, index + 1);
    }
    Ok(true)
}

/// Turns the store sparse if it isn't (keeping every element, plain).
fn to_sparse(s: &mut Scope<'_>, o: Root<'_, Object>) -> Result<(), AllocError> {
    let nogc = s.nogc();
    let obj = o.get(nogc);
    match store(nogc, obj) {
        Some(e) if is_sparse(nogc, e) => Ok(()),
        _ => {
            let live = keys(nogc, obj).len() as u32;
            regrow(s, o, true, (live + 1).saturating_mul(2).max(8))
        }
    }
}

/// \[\[DefineOwnProperty\]\] for an index with a data descriptor
/// (ValidateAndApplyPropertyDescriptor, ECMA-262 §10.1.6.3, steps for
/// data properties): `value` and the attributes present replace the
/// current ones; a new element needs an extensible object (and past an
/// array's end, a writable `length`) and defaults absent fields to
/// `undefined` / `false`. On a non-configurable element the descriptor
/// can't make it configurable or change its enumerability, and on a
/// non-writable one it can't make it writable or change the value
/// (SameValue). Returns whether it succeeded. `desc` must not be an
/// accessor descriptor (the caller turns those away).
pub fn define_property(
    s: &mut Scope<'_>,
    o: Root<'_, Object>,
    index: u32,
    desc: Descriptor<'_>,
) -> Result<bool, AllocError> {
    assert!(!desc.is_accessor(), "elements are data properties");
    if index > MAX_INDEX {
        return Ok(false);
    }
    let nogc = s.nogc();
    let obj = o.get(nogc);
    let flag = |b: Option<bool>, a: Attrs| if b == Some(true) { a } else { Attrs(0) };
    let Some((old, cur)) = get_own_property(nogc, obj, index) else {
        // Step 2 (ValidateAndApply step 2): a new property.
        if !object::is_extensible(nogc, obj) {
            return Ok(false);
        }
        if is_array(nogc, obj) && index >= length(nogc, obj) && !length_writable(nogc, obj) {
            return Ok(false);
        }
        let attrs = flag(desc.writable, Attrs::WRITABLE)
            .with(flag(desc.enumerable, Attrs::ENUMERABLE))
            .with(flag(desc.configurable, Attrs::CONFIGURABLE));
        let value = desc
            .value
            .unwrap_or(RootedValue::Primitive(Value::UNDEFINED));
        let frozen = store(nogc, obj).is_some_and(|e| dense_frozen(nogc, e));
        return put(s, o, index, value, Some(attrs), frozen);
    };
    // Step 5: a non-configurable element.
    if !cur.contains(Attrs::CONFIGURABLE) {
        if desc.configurable == Some(true)
            || desc
                .enumerable
                .is_some_and(|e| e != cur.contains(Attrs::ENUMERABLE))
        {
            return Ok(false);
        }
        if !cur.contains(Attrs::WRITABLE) {
            let differs = desc.value.is_some_and(|v| {
                let v = Value::from_bits_checked(v.resolve(nogc).0).expect("valid value");
                !object::same_value(nogc, v, old)
            });
            if desc.writable == Some(true) || differs {
                return Ok(false);
            }
        }
    }
    // Step 6: replace the fields present.
    let kept = |b: Option<bool>, a: Attrs| match b {
        Some(b) => flag(Some(b), a),
        None => Attrs(cur.0 & a.0),
    };
    let attrs = kept(desc.writable, Attrs::WRITABLE)
        .with(kept(desc.enumerable, Attrs::ENUMERABLE))
        .with(kept(desc.configurable, Attrs::CONFIGURABLE));
    let nogc = s.nogc();
    let same_value = desc.value.map_or(true, |v| {
        let v = Value::from_bits_checked(v.resolve(nogc).0).expect("valid value");
        object::same_value(nogc, v, old)
    });
    let done = match desc.value {
        // Nothing changes: no store rewrite (a String object's frozen
        // dense store stays dense).
        _ if attrs == cur && same_value => true,
        Some(v) => {
            let frozen = store(nogc, o.get(nogc)).is_some_and(|e| dense_frozen(nogc, e));
            put(s, o, index, v, Some(attrs), frozen)?
        }
        None => put_attrs(s, o, index, attrs)?,
    };
    if done && desc.writable == Some(false) {
        // A mapped arguments object (§10.4.4.2 step 7.b): the parameter
        // takes the new value, then goes its own way.
        let nogc = s.nogc();
        crate::arguments::unmap(nogc, o.get(nogc), index);
    }
    Ok(done)
}

/// Changes an existing element's attributes, keeping its value.
fn put_attrs(
    s: &mut Scope<'_>,
    o: Root<'_, Object>,
    index: u32,
    attrs: Attrs,
) -> Result<bool, AllocError> {
    to_sparse(s, o)?;
    let nogc = s.nogc();
    let e = store(nogc, o.get(nogc)).expect("a sparse store");
    let i = sparse_find(nogc, e, index).expect("an existing element");
    nogc.write_u32(e, DATA + ENTRY * i + 4, attr_word(attrs));
    Ok(true)
}

/// Gives new object `o` (no elements yet) the index properties of a
/// String object for `units` (StringCreate, §10.4.3.4): one-unit
/// strings, enumerable, neither writable nor configurable, in a sparse
/// store made at once.
pub fn init_string_elements(
    s: &mut Scope<'_>,
    t: &mut Tables,
    o: Root<'_, Object>,
    units: &[u16],
) -> Result<(), AllocError> {
    if units.is_empty() {
        return Ok(());
    }
    let n = u32::try_from(units.len()).map_err(|_| AllocError::BadSize(u64::MAX))?;
    // A dense store with every element frozen: O(1) reads. It never
    // grows (a new element turns it sparse), so DENSE_LIMIT doesn't
    // apply.
    let e = alloc_dense(s, n)?.bind(s.nogc());
    let nogc = s.nogc();
    let h = nogc.read_u64(e, 0);
    nogc.write_u32(e, 0, (h | DENSE_FROZEN) as u32);
    nogc.write_ref(o.get(nogc), object::ELEMENTS, Some(e));
    NON_WRITABLE_MADE.store(true, Ordering::Relaxed);
    for (i, &u) in units.iter().enumerate() {
        // One-unit Latin-1 strings are shared atoms; others are new.
        let c = if u < 256 {
            crate::string::atom_units(s, t, &[u])?.bind(s.nogc())
        } else {
            crate::string::alloc_units(s, &[u])?.bind(s.nogc())
        };
        let nogc = s.nogc();
        let e = store(nogc, o.get(nogc)).expect("made above");
        let v = Value::string(ferrojs_value::HeapRef(c.offset()));
        nogc.write_value_bits(e, DATA + 8 * i as u32, v.to_bits(), Some(c.cast::<()>()));
    }
    Ok(())
}

/// Makes every element non-configurable, and non-writable too if
/// `freeze` (SetIntegrityLevel's steps for elements). The store turns
/// sparse if it has any element.
pub fn set_integrity(
    s: &mut Scope<'_>,
    o: Root<'_, Object>,
    freeze: bool,
) -> Result<(), AllocError> {
    let nogc = s.nogc();
    if keys(nogc, o.get(nogc)).is_empty() {
        return Ok(());
    }
    // A frozen dense store is already as sealed and frozen as it gets.
    if store(nogc, o.get(nogc)).is_some_and(|e| dense_frozen(nogc, e)) {
        return Ok(());
    }
    to_sparse(s, o)?;
    let nogc = s.nogc();
    let e = store(nogc, o.get(nogc)).expect("a sparse store");
    let extra = if freeze {
        NON_WRITABLE_MADE.store(true, Ordering::Relaxed);
        NOT_WRITABLE | NOT_CONFIGURABLE
    } else {
        NOT_CONFIGURABLE
    };
    for i in 0..nogc.read_u32(e, COUNT) {
        let at = DATA + ENTRY * i + 4;
        nogc.write_u32(e, at, nogc.read_u32(e, at) | extra);
        if freeze {
            // A mapped arguments object: as for `writable: false` in
            // `define_property`.
            let index = nogc.read_u32(e, DATA + ENTRY * i);
            let bits = nogc.read_u64(e, DATA + ENTRY * i + 8);
            let v = Value::from_bits_checked(bits).expect("elements hold valid values");
            crate::arguments::unmap_with(nogc, o.get(nogc), index, v);
        }
    }
    Ok(())
}

/// Makes sure the store can take `index` (growing it, or turning it
/// sparse with room for one more entry).
fn make_room(s: &mut Scope<'_>, o: Root<'_, Object>, index: u32) -> Result<(), AllocError> {
    let nogc = s.nogc();
    let obj = o.get(nogc);
    let old = store(nogc, obj);
    let (cap, sparse) = old.map_or((0, false), |e| (cap_of(nogc, e), is_sparse(nogc, e)));
    if sparse {
        let e = old.expect("sparse store");
        let count = nogc.read_u32(e, COUNT);
        if count < cap || sparse_find(nogc, e, index).is_some() {
            return Ok(());
        }
        return regrow(s, o, true, cap.saturating_mul(2).max(8));
    }
    if index < cap {
        return Ok(());
    }
    let near = u64::from(index) < 2 * u64::from(cap) + 8;
    if near && index < DENSE_LIMIT {
        let new_cap = (index + 1).max(cap.saturating_mul(2)).clamp(8, DENSE_LIMIT);
        regrow(s, o, false, new_cap)
    } else {
        let live = keys(nogc, obj).len() as u32;
        regrow(s, o, true, (live + 1).saturating_mul(2).max(8))
    }
}

/// Replaces the store with a new one of `new_cap` (dense or sparse),
/// copying every element and the array length.
fn regrow(
    s: &mut Scope<'_>,
    o: Root<'_, Object>,
    sparse: bool,
    new_cap: u32,
) -> Result<(), AllocError> {
    let fresh = if sparse {
        let size = DATA
            .checked_add(
                new_cap
                    .checked_mul(ENTRY)
                    .ok_or(AllocError::BadSize(u64::MAX))?,
            )
            .ok_or(AllocError::BadSize(u64::MAX))?;
        let cell = s.alloc::<Elements>(size)?;
        let nogc = s.nogc();
        let e = cell.bind(nogc);
        nogc.write_u64(
            e,
            0,
            CellKind::Elements as u64 | SPARSE | (new_cap as u64) << 32,
        );
        for i in 0..new_cap {
            nogc.write_u64(e, DATA + ENTRY * i, 0);
            nogc.write_u64(e, DATA + ENTRY * i + 8, Value::UNDEFINED.to_bits());
        }
        e.unbind()
    } else {
        alloc_dense(s, new_cap)?
    };
    let nogc = s.nogc();
    let fresh = fresh.bind(nogc);
    let obj = o.get(nogc);
    if let Some(old) = store(nogc, obj) {
        // Raw copies of the old entries: index, bits, attribute word.
        let entries: Vec<(u32, u64, u32)> = if is_sparse(nogc, old) {
            (0..nogc.read_u32(old, COUNT))
                .map(|i| {
                    let at = DATA + ENTRY * i;
                    (
                        nogc.read_u32(old, at),
                        nogc.read_u64(old, at + 8),
                        nogc.read_u32(old, at + 4),
                    )
                })
                .collect()
        } else {
            let not = attr_word(dense_attrs(nogc, old));
            (0..cap_of(nogc, old))
                .filter_map(|i| {
                    let bits = nogc.read_u64(old, DATA + 8 * i);
                    (bits != hole()).then_some((i, bits, not))
                })
                .collect()
        };
        debug_assert!(
            sparse || entries.iter().all(|e| e.2 == 0),
            "only plain elements go dense"
        );
        // Initializing stores into a cell allocated just now need no
        // barrier referent (see `object::ensure_slot`).
        for (n, &(index, bits, not)) in entries.iter().enumerate() {
            if sparse {
                let at = DATA + ENTRY * n as u32;
                nogc.write_u32(fresh, at, index);
                nogc.write_u32(fresh, at + 4, not);
                nogc.write_value_bits(fresh, at + 8, bits, None::<Gc<'_, ()>>);
            } else {
                nogc.write_value_bits(fresh, DATA + 8 * index, bits, None::<Gc<'_, ()>>);
            }
        }
        if sparse {
            nogc.write_u32(fresh, COUNT, entries.len() as u32);
        }
        nogc.write_u32(fresh, LENGTH, nogc.read_u32(old, LENGTH));
        let kept = nogc.read_u64(old, 0) & KEPT_FLAGS;
        let h = nogc.read_u64(fresh, 0);
        nogc.write_u32(fresh, 0, (h | kept) as u32);
    }
    nogc.write_ref(obj, object::ELEMENTS, Some(fresh));
    Ok(())
}

/// \[\[Delete\]\] for an index: removes the element unless it is
/// non-configurable. Doesn't change an array's length. Returns whether
/// the element is gone.
pub fn delete(nogc: NoGc<'_>, o: Gc<'_, Object>, index: u32) -> bool {
    if nogc.read_u64(o, 0) & object::ARGS_MAP != 0 {
        // A mapped arguments object stops aliasing the parameter, unless
        // the element stays (§10.4.4.5 step 4; task 1.12d, D-095).
        if get_own_property(nogc, o, index).is_some_and(|(_, a)| !a.contains(Attrs::CONFIGURABLE)) {
            return false;
        }
        crate::arguments::unmap(nogc, o, index);
    }
    let Some(e) = store(nogc, o) else {
        return true;
    };
    if is_sparse(nogc, e) {
        if let Some(i) = sparse_find(nogc, e, index) {
            if !entry_attrs(nogc, e, i).contains(Attrs::CONFIGURABLE) {
                return false;
            }
            // Move the last entry into the gap.
            let count = nogc.read_u32(e, COUNT);
            let last = count - 1;
            let idx = nogc.read_u32(e, DATA + ENTRY * last);
            let not = nogc.read_u32(e, DATA + ENTRY * last + 4);
            let bits = nogc.read_u64(e, DATA + ENTRY * last + 8);
            nogc.write_u32(e, DATA + ENTRY * i, idx);
            nogc.write_u32(e, DATA + ENTRY * i + 4, not);
            nogc.write_value_bits(e, DATA + ENTRY * i + 8, bits, None::<Gc<'_, ()>>);
            nogc.write_u64(e, DATA + ENTRY * last + 8, Value::UNDEFINED.to_bits());
            nogc.write_u32(e, COUNT, last);
        }
    } else if index < cap_of(nogc, e) {
        if dense_frozen(nogc, e) && nogc.read_u64(e, DATA + 8 * index) != hole() {
            return false;
        }
        nogc.write_u64(e, DATA + 8 * index, hole());
    }
    true
}

/// Appends `v` to array `o` if that needs no allocation: a dense store
/// with room at its length. `false` leaves the array as it was (the
/// caller takes the general path, [`set`]).
#[inline]
pub(crate) fn append_in_place(nogc: NoGc<'_>, o: Gc<'_, Object>, v: Value) -> bool {
    let Some(e) = store(nogc, o) else {
        return false;
    };
    let len = nogc.read_u32(e, LENGTH);
    if !is_array(nogc, o)
        || is_sparse(nogc, e)
        || nogc.read_u64(e, 0) & LENGTH_READONLY != 0
        || len >= cap_of(nogc, e)
        || v.is_uninitialized()
        || !object::is_extensible(nogc, o)
    {
        return false;
    }
    let bits = v.to_bits();
    let referent = match crate::value_ref(bits) {
        Some(r) => match nogc.handle::<()>(r) {
            Some(c) => Some(c),
            None => return false,
        },
        None => None,
    };
    nogc.write_value_bits(e, DATA + 8 * len, bits, referent);
    nogc.write_u32(e, LENGTH, len + 1);
    true
}

/// The capacity of `o`'s store if it is dense (`None` for a sparse or
/// missing store): a cheap upper bound on its element count.
pub(crate) fn dense_capacity(nogc: NoGc<'_>, o: Gc<'_, Object>) -> Option<u32> {
    let e = store(nogc, o)?;
    (!is_sparse(nogc, e)).then(|| cap_of(nogc, e))
}

/// Moves the slots `lo..hi` of array `o`'s dense store by `by` in place
/// (holes included, so a hole deletes its target), in the order that
/// reads each slot before it is overwritten: the element-moving loop of
/// `shift`, `unshift` and `splice` when nothing can observe it. Refused
/// (`false`, nothing changed) unless `o` is an extensible array with a
/// writable length and a dense store holding every source and target
/// below its length and capacity (a dense store's elements are all
/// plain). The caller makes sure no prototype has an element.
pub(crate) fn move_dense(nogc: NoGc<'_>, o: Gc<'_, Object>, lo: u32, hi: u32, by: i64) -> bool {
    let Some(e) = store(nogc, o) else {
        return false;
    };
    let len = i64::from(nogc.read_u32(e, LENGTH));
    let (first, last) = (i64::from(lo) + by, i64::from(hi) - 1 + by);
    if lo >= hi {
        return true;
    }
    if !is_array(nogc, o)
        || is_sparse(nogc, e)
        || nogc.read_u64(e, 0) & LENGTH_READONLY != 0
        || !object::is_extensible(nogc, o)
        || first < 0
        || last >= len
        || i64::from(hi) > i64::from(cap_of(nogc, e))
        || last >= i64::from(cap_of(nogc, e))
    {
        return false;
    }
    let mut copy = |i: u32| {
        let bits = nogc.read_u64(e, DATA + 8 * i);
        let referent = crate::value_ref(bits).and_then(|r| nogc.handle::<()>(r));
        let to = (i64::from(i) + by) as u32;
        nogc.write_value_bits(e, DATA + 8 * to, bits, referent);
    };
    if by < 0 {
        (lo..hi).for_each(&mut copy);
    } else {
        (lo..hi).rev().for_each(&mut copy);
    }
    true
}

/// Adds `count` holes at the end of array `o`; `false` for a non-array,
/// one whose `length` isn't writable, or past the largest array length.
pub fn grow_length(nogc: NoGc<'_>, o: Gc<'_, Object>, count: u32) -> bool {
    let Some(e) = store(nogc, o).filter(|_| is_array(nogc, o) && length_writable(nogc, o)) else {
        return false;
    };
    match nogc.read_u32(e, LENGTH).checked_add(count) {
        Some(len) => {
            nogc.write_u32(e, LENGTH, len);
            true
        }
        None => false,
    }
}

/// ArraySetLength for a plain new length (ECMA-262 §10.4.2.4 steps
/// 12-19 without the descriptor): refused if `length` isn't writable
/// and would change; shrinking deletes the elements at and past it from
/// the last down, stopping above a non-configurable one (the length
/// then ends just past it, and the result is `false`). Returns `false`
/// for a non-array.
pub fn set_length(s: &mut Scope<'_>, o: Root<'_, Object>, len: u32) -> Result<bool, AllocError> {
    let nogc = s.nogc();
    let obj = o.get(nogc);
    if !is_array(nogc, obj) {
        return Ok(false);
    }
    let old = length(nogc, obj);
    if len == old {
        return Ok(true);
    }
    if !length_writable(nogc, obj) {
        return Ok(false);
    }
    // Step 17: delete from the end down, stopping above the highest
    // non-configurable element at or past the new length. Found first,
    // then everything above it goes in one pass.
    // A dense store's elements are all configurable: nothing stops it.
    let e = store(nogc, obj).expect("arrays have a store");
    let stop = if is_sparse(nogc, e) {
        entries(nogc, obj)
            .iter()
            .rev()
            .take_while(|x| x.0 >= len)
            .find(|x| !x.2.contains(Attrs::CONFIGURABLE))
            .map(|x| x.0)
    } else {
        None
    };
    let new_len = stop.map_or(len, |i| i + 1);
    if is_sparse(nogc, e) {
        // Keep the entries below the new length, compacted in place.
        let count = nogc.read_u32(e, COUNT);
        let mut kept = 0;
        for i in 0..count {
            let at = DATA + ENTRY * i;
            if nogc.read_u32(e, at) < new_len {
                if kept != i {
                    let to = DATA + ENTRY * kept;
                    nogc.write_u32(e, to, nogc.read_u32(e, at));
                    nogc.write_u32(e, to + 4, nogc.read_u32(e, at + 4));
                    let bits = nogc.read_u64(e, at + 8);
                    nogc.write_value_bits(e, to + 8, bits, None::<Gc<'_, ()>>);
                }
                kept += 1;
            }
        }
        for i in kept..count {
            nogc.write_u64(e, DATA + ENTRY * i + 8, Value::UNDEFINED.to_bits());
        }
        nogc.write_u32(e, COUNT, kept);
    } else {
        // Slots at and past the old length are holes already.
        for i in new_len..cap_of(nogc, e).min(old) {
            nogc.write_u64(e, DATA + 8 * i, hole());
        }
    }
    nogc.write_u32(e, LENGTH, new_len);
    Ok(stop.is_none())
}
