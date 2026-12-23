//! Names of built-in properties that don't exist yet (task 1.13a): a
//! lookup that would find one of them once its task lands must fail
//! cleanly now instead of answering `undefined`, `false` or what
//! `Object.prototype` has under that name.

use ferrojs_core::{Gc, NoGc};
use ferrojs_value::{HeapRef, Value};

use super::Builtin;
use crate::interp::{builtin_of, cell_of, function_word, Intrinsics};
use crate::{object, CellKind, Object};

/// `Function.prototype`'s properties (1.13b).
const FUNCTION_PROTOTYPE_NAMES: [&str; 7] = [
    "apply",
    "arguments",
    "bind",
    "call",
    "caller",
    "constructor",
    "toString",
];

/// `Array.prototype`'s properties (1.13f, 1.13g).
const ARRAY_PROTOTYPE_NAMES: [&str; 39] = [
    "at",
    "concat",
    "constructor",
    "copyWithin",
    "entries",
    "every",
    "fill",
    "filter",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "flat",
    "flatMap",
    "forEach",
    "includes",
    "indexOf",
    "join",
    "keys",
    "lastIndexOf",
    "map",
    "pop",
    "push",
    "reduce",
    "reduceRight",
    "reverse",
    "shift",
    "slice",
    "some",
    "sort",
    "splice",
    "toLocaleString",
    "toReversed",
    "toSorted",
    "toSpliced",
    "toString",
    "unshift",
    "values",
    "with",
];

/// The `String` constructor's own properties (1.13e).
const STRING_CONSTRUCTOR_NAMES: [&str; 4] = ["fromCharCode", "fromCodePoint", "prototype", "raw"];

/// `Object.prototype`'s Annex B properties.
const OBJECT_PROTOTYPE_ANNEX_B: [&str; 5] = [
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
];

fn listed(names: &[&str], units: &[u16]) -> bool {
    names
        .iter()
        .any(|n| n.encode_utf16().eq(units.iter().copied()))
}

/// Whether `proto` lacks own property `units` (a missing atom means it
/// has none).
fn lacks(nogc: NoGc<'_>, atoms: &crate::Tables, proto: Gc<'_, Object>, units: &[u16]) -> bool {
    match atoms.atoms.get(units) {
        Some(k) => object::get_own(nogc, proto, k.get(nogc)).is_none(),
        None => true,
    }
}

/// Whether looking up named property `units` on object `base` would
/// find, once the built-ins are complete, a property that doesn't exist
/// yet. Called when the lookup found nothing or reached
/// `Object.prototype`, which those properties would shadow.
pub(crate) fn unfinished_name(
    nogc: NoGc<'_>,
    tables: &crate::Tables,
    intr: &Intrinsics,
    base: Value,
    units: &[u16],
) -> bool {
    if listed(&OBJECT_PROTOTYPE_ANNEX_B, units) {
        return true;
    }
    if builtin_of(nogc, base) == Some(Builtin::String) && listed(&STRING_CONSTRUCTOR_NAMES, units) {
        return true;
    }
    let fp = intr.function_prototype.get(nogc);
    if function_word(nogc, base).is_some()
        && listed(&FUNCTION_PROTOTYPE_NAMES, units)
        && lacks(nogc, tables, fp, units)
    {
        return true;
    }
    if !listed(&ARRAY_PROTOTYPE_NAMES, units) {
        return false;
    }
    let ap = intr.array_prototype.get(nogc);
    if !lacks(nogc, tables, ap, units) {
        return false;
    }
    let ap = Value::object(HeapRef(ap.offset()));
    let mut cur = cell_of::<Object>(nogc, base, CellKind::Object);
    while let Some(o) = cur {
        if Value::object(HeapRef(o.offset())) == ap {
            return true;
        }
        cur = object::prototype(nogc, o);
    }
    false
}
