//! Names of built-in properties that don't exist yet (task 1.13a): a
//! lookup that would find one of them once its task lands must fail
//! cleanly now instead of answering `undefined`, `false` or what
//! `Object.prototype` has under that name, and reflection on the
//! objects that will hold them must too.

use ferrojs_core::{Gc, NoGc};
use ferrojs_value::{HeapRef, Value};

use super::Builtin;
use crate::interp::{builtin_of, cell_of, Intrinsics};
use crate::{object, CellKind, Object, Tables};

/// `Array.prototype`'s properties (1.13f, 1.13g).
const ARRAY: u8 = 1;
/// `Function.prototype`'s (1.13b).
const FUNCTION: u8 = 2;
/// The `String` constructor's own (1.13e).
const STRING: u8 = 4;
/// The `Object` constructor's that need iterators.
const OBJECT: u8 = 8;
/// `Object.prototype`'s Annex B members.
const ANNEX_B: u8 = 16;
/// The global object's standard properties (built-ins to come).
const GLOBAL: u8 = 32;
/// `String.prototype`'s methods (1.13e).
const STRING_PROTO: u8 = 64;

/// Which unfinished lists name `units` (a bit per list; 0 for most keys,
/// decided without allocating).
fn class(units: &[u16]) -> u8 {
    let mut buf = [0u8; 24];
    if units.len() > buf.len() {
        return 0;
    }
    for (b, &u) in buf.iter_mut().zip(units) {
        match u8::try_from(u) {
            Ok(c) if c.is_ascii() => *b = c,
            _ => return 0,
        }
    }
    let Ok(name) = std::str::from_utf8(&buf[..units.len()]) else {
        return 0;
    };
    match name {
        "__defineGetter__" => ANNEX_B,
        "__defineSetter__" => ANNEX_B,
        "__lookupGetter__" => ANNEX_B,
        "__lookupSetter__" => ANNEX_B,
        "__proto__" => ANNEX_B,
        "apply" => FUNCTION,
        "arguments" => FUNCTION,
        "at" => ARRAY | STRING_PROTO,
        "bind" => FUNCTION,
        "call" => FUNCTION,
        "caller" => FUNCTION,
        "concat" => ARRAY | STRING_PROTO,
        "constructor" => ARRAY | FUNCTION,
        "copyWithin" => ARRAY,
        "entries" => ARRAY,
        "every" => ARRAY,
        "fill" => ARRAY,
        "filter" => ARRAY,
        "find" => ARRAY,
        "findIndex" => ARRAY,
        "findLast" => ARRAY,
        "findLastIndex" => ARRAY,
        "flat" => ARRAY,
        "flatMap" => ARRAY,
        "forEach" => ARRAY,
        "fromCharCode" => STRING,
        "fromCodePoint" => STRING,
        "fromEntries" => OBJECT,
        "groupBy" => OBJECT,
        "includes" => ARRAY | STRING_PROTO,
        "indexOf" => ARRAY | STRING_PROTO,
        "join" => ARRAY,
        "keys" => ARRAY,
        "lastIndexOf" => ARRAY | STRING_PROTO,
        "map" => ARRAY,
        "pop" => ARRAY,
        "prototype" => STRING,
        "push" => ARRAY,
        "raw" => STRING,
        "reduce" => ARRAY,
        "reduceRight" => ARRAY,
        "reverse" => ARRAY,
        "shift" => ARRAY,
        "slice" => ARRAY | STRING_PROTO,
        "some" => ARRAY,
        "sort" => ARRAY,
        "splice" => ARRAY,
        "toLocaleString" => ARRAY,
        "toReversed" => ARRAY,
        "toSorted" => ARRAY,
        "toSpliced" => ARRAY,
        "toString" => ARRAY | FUNCTION,
        "unshift" => ARRAY,
        "values" => ARRAY,
        "with" => ARRAY,
        "AggregateError" => GLOBAL,
        "Array" => GLOBAL,
        "ArrayBuffer" => GLOBAL,
        "AsyncDisposableStack" => GLOBAL,
        "Atomics" => GLOBAL,
        "BigInt" => GLOBAL,
        "BigInt64Array" => GLOBAL,
        "BigUint64Array" => GLOBAL,
        "Boolean" => GLOBAL,
        "DataView" => GLOBAL,
        "Date" => GLOBAL,
        "DisposableStack" => GLOBAL,
        "FinalizationRegistry" => GLOBAL,
        "Float16Array" => GLOBAL,
        "Float32Array" => GLOBAL,
        "Float64Array" => GLOBAL,
        "Function" => GLOBAL,
        "Infinity" => GLOBAL,
        "Int16Array" => GLOBAL,
        "Int32Array" => GLOBAL,
        "Int8Array" => GLOBAL,
        "Iterator" => GLOBAL,
        "JSON" => GLOBAL,
        "Map" => GLOBAL,
        "Math" => GLOBAL,
        "NaN" => GLOBAL,
        "Number" => GLOBAL,
        "Promise" => GLOBAL,
        "Proxy" => GLOBAL,
        "Reflect" => GLOBAL,
        "RegExp" => GLOBAL,
        "Set" => GLOBAL,
        "SharedArrayBuffer" => GLOBAL,
        "SuppressedError" => GLOBAL,
        "Symbol" => GLOBAL,
        "Uint16Array" => GLOBAL,
        "Uint32Array" => GLOBAL,
        "Uint8Array" => GLOBAL,
        "Uint8ClampedArray" => GLOBAL,
        "WeakMap" => GLOBAL,
        "WeakRef" => GLOBAL,
        "WeakSet" => GLOBAL,
        "decodeURI" => GLOBAL,
        "decodeURIComponent" => GLOBAL,
        "encodeURI" => GLOBAL,
        "encodeURIComponent" => GLOBAL,
        "escape" => GLOBAL,
        "eval" => GLOBAL,
        "globalThis" => GLOBAL,
        "isFinite" => GLOBAL,
        "isNaN" => GLOBAL,
        "parseFloat" => GLOBAL,
        "parseInt" => GLOBAL,
        "undefined" => GLOBAL,
        "unescape" => GLOBAL,
        "anchor" => STRING_PROTO,
        "big" => STRING_PROTO,
        "blink" => STRING_PROTO,
        "bold" => STRING_PROTO,
        "charAt" => STRING_PROTO,
        "charCodeAt" => STRING_PROTO,
        "codePointAt" => STRING_PROTO,
        "endsWith" => STRING_PROTO,
        "fixed" => STRING_PROTO,
        "fontcolor" => STRING_PROTO,
        "fontsize" => STRING_PROTO,
        "isWellFormed" => STRING_PROTO,
        "italics" => STRING_PROTO,
        "link" => STRING_PROTO,
        "localeCompare" => STRING_PROTO,
        "match" => STRING_PROTO,
        "matchAll" => STRING_PROTO,
        "normalize" => STRING_PROTO,
        "padEnd" => STRING_PROTO,
        "padStart" => STRING_PROTO,
        "repeat" => STRING_PROTO,
        "replace" => STRING_PROTO,
        "replaceAll" => STRING_PROTO,
        "search" => STRING_PROTO,
        "small" => STRING_PROTO,
        "split" => STRING_PROTO,
        "startsWith" => STRING_PROTO,
        "strike" => STRING_PROTO,
        "sub" => STRING_PROTO,
        "substr" => STRING_PROTO,
        "substring" => STRING_PROTO,
        "sup" => STRING_PROTO,
        "toLocaleLowerCase" => STRING_PROTO,
        "toLocaleUpperCase" => STRING_PROTO,
        "toLowerCase" => STRING_PROTO,
        "toUpperCase" => STRING_PROTO,
        "toWellFormed" => STRING_PROTO,
        "trim" => STRING_PROTO,
        "trimEnd" => STRING_PROTO,
        "trimLeft" => STRING_PROTO,
        "trimRight" => STRING_PROTO,
        "trimStart" => STRING_PROTO,
        _ => 0,
    }
}

/// Every name of the lists in `bits`.
const ALL: &[(&str, u8)] = &[
    ("__defineGetter__", ANNEX_B),
    ("__defineSetter__", ANNEX_B),
    ("__lookupGetter__", ANNEX_B),
    ("__lookupSetter__", ANNEX_B),
    ("__proto__", ANNEX_B),
    ("apply", FUNCTION),
    ("arguments", FUNCTION),
    ("at", ARRAY | STRING_PROTO),
    ("bind", FUNCTION),
    ("call", FUNCTION),
    ("caller", FUNCTION),
    ("concat", ARRAY | STRING_PROTO),
    ("constructor", ARRAY | FUNCTION),
    ("copyWithin", ARRAY),
    ("entries", ARRAY),
    ("every", ARRAY),
    ("fill", ARRAY),
    ("filter", ARRAY),
    ("find", ARRAY),
    ("findIndex", ARRAY),
    ("findLast", ARRAY),
    ("findLastIndex", ARRAY),
    ("flat", ARRAY),
    ("flatMap", ARRAY),
    ("forEach", ARRAY),
    ("fromCharCode", STRING),
    ("fromCodePoint", STRING),
    ("fromEntries", OBJECT),
    ("groupBy", OBJECT),
    ("includes", ARRAY | STRING_PROTO),
    ("indexOf", ARRAY | STRING_PROTO),
    ("join", ARRAY),
    ("keys", ARRAY),
    ("lastIndexOf", ARRAY | STRING_PROTO),
    ("map", ARRAY),
    ("pop", ARRAY),
    ("prototype", STRING),
    ("push", ARRAY),
    ("raw", STRING),
    ("reduce", ARRAY),
    ("reduceRight", ARRAY),
    ("reverse", ARRAY),
    ("shift", ARRAY),
    ("slice", ARRAY | STRING_PROTO),
    ("some", ARRAY),
    ("sort", ARRAY),
    ("splice", ARRAY),
    ("toLocaleString", ARRAY),
    ("toReversed", ARRAY),
    ("toSorted", ARRAY),
    ("toSpliced", ARRAY),
    ("toString", ARRAY | FUNCTION),
    ("unshift", ARRAY),
    ("values", ARRAY),
    ("with", ARRAY),
    ("AggregateError", GLOBAL),
    ("Array", GLOBAL),
    ("ArrayBuffer", GLOBAL),
    ("AsyncDisposableStack", GLOBAL),
    ("Atomics", GLOBAL),
    ("BigInt", GLOBAL),
    ("BigInt64Array", GLOBAL),
    ("BigUint64Array", GLOBAL),
    ("Boolean", GLOBAL),
    ("DataView", GLOBAL),
    ("Date", GLOBAL),
    ("DisposableStack", GLOBAL),
    ("FinalizationRegistry", GLOBAL),
    ("Float16Array", GLOBAL),
    ("Float32Array", GLOBAL),
    ("Float64Array", GLOBAL),
    ("Function", GLOBAL),
    ("Infinity", GLOBAL),
    ("Int16Array", GLOBAL),
    ("Int32Array", GLOBAL),
    ("Int8Array", GLOBAL),
    ("Iterator", GLOBAL),
    ("JSON", GLOBAL),
    ("Map", GLOBAL),
    ("Math", GLOBAL),
    ("NaN", GLOBAL),
    ("Number", GLOBAL),
    ("Promise", GLOBAL),
    ("Proxy", GLOBAL),
    ("Reflect", GLOBAL),
    ("RegExp", GLOBAL),
    ("Set", GLOBAL),
    ("SharedArrayBuffer", GLOBAL),
    ("SuppressedError", GLOBAL),
    ("Symbol", GLOBAL),
    ("Uint16Array", GLOBAL),
    ("Uint32Array", GLOBAL),
    ("Uint8Array", GLOBAL),
    ("Uint8ClampedArray", GLOBAL),
    ("WeakMap", GLOBAL),
    ("WeakRef", GLOBAL),
    ("WeakSet", GLOBAL),
    ("decodeURI", GLOBAL),
    ("decodeURIComponent", GLOBAL),
    ("encodeURI", GLOBAL),
    ("encodeURIComponent", GLOBAL),
    ("escape", GLOBAL),
    ("eval", GLOBAL),
    ("globalThis", GLOBAL),
    ("isFinite", GLOBAL),
    ("isNaN", GLOBAL),
    ("parseFloat", GLOBAL),
    ("parseInt", GLOBAL),
    ("undefined", GLOBAL),
    ("unescape", GLOBAL),
    ("anchor", STRING_PROTO),
    ("big", STRING_PROTO),
    ("blink", STRING_PROTO),
    ("bold", STRING_PROTO),
    ("charAt", STRING_PROTO),
    ("charCodeAt", STRING_PROTO),
    ("codePointAt", STRING_PROTO),
    ("endsWith", STRING_PROTO),
    ("fixed", STRING_PROTO),
    ("fontcolor", STRING_PROTO),
    ("fontsize", STRING_PROTO),
    ("isWellFormed", STRING_PROTO),
    ("italics", STRING_PROTO),
    ("link", STRING_PROTO),
    ("localeCompare", STRING_PROTO),
    ("match", STRING_PROTO),
    ("matchAll", STRING_PROTO),
    ("normalize", STRING_PROTO),
    ("padEnd", STRING_PROTO),
    ("padStart", STRING_PROTO),
    ("repeat", STRING_PROTO),
    ("replace", STRING_PROTO),
    ("replaceAll", STRING_PROTO),
    ("search", STRING_PROTO),
    ("small", STRING_PROTO),
    ("split", STRING_PROTO),
    ("startsWith", STRING_PROTO),
    ("strike", STRING_PROTO),
    ("sub", STRING_PROTO),
    ("substr", STRING_PROTO),
    ("substring", STRING_PROTO),
    ("sup", STRING_PROTO),
    ("toLocaleLowerCase", STRING_PROTO),
    ("toLocaleUpperCase", STRING_PROTO),
    ("toLowerCase", STRING_PROTO),
    ("toUpperCase", STRING_PROTO),
    ("toWellFormed", STRING_PROTO),
    ("trim", STRING_PROTO),
    ("trimEnd", STRING_PROTO),
    ("trimLeft", STRING_PROTO),
    ("trimRight", STRING_PROTO),
    ("trimStart", STRING_PROTO),
];

/// Whether `holder` lacks own property `units` (no atom means none).
fn lacks(nogc: NoGc<'_>, tables: &Tables, holder: Gc<'_, Object>, units: &[u16]) -> bool {
    match tables.atoms.get(units) {
        Some(k) => object::get_own(nogc, holder, k.get(nogc)).is_none(),
        None => true,
    }
}

/// The list whose properties object `o` will hold, if it is one of the
/// unfinished built-in objects (`global` is the global object).
fn holder_list(nogc: NoGc<'_>, intr: &Intrinsics, global: Value, o: Value) -> u8 {
    let is =
        |g: &ferrojs_core::gc::Global<Object>| o == Value::object(HeapRef(g.get(nogc).offset()));
    if is(&intr.array_prototype) {
        ARRAY
    } else if is(&intr.function_prototype) {
        FUNCTION
    } else if is(&intr.object_prototype) {
        ANNEX_B
    } else if o == global {
        GLOBAL
    } else if intr
        .primitives
        .as_ref()
        .is_some_and(|p| is(&p.string_prototype))
    {
        STRING_PROTO
    } else {
        match builtin_of(nogc, o) {
            Some(Builtin::String) => STRING,
            Some(Builtin::Object) => OBJECT,
            _ => 0,
        }
    }
}

/// Whether reflecting on object `o`'s own property `units` (or, for
/// `None`, on all its own keys) would see a built-in property that
/// doesn't exist yet.
pub(crate) fn unfinished_own(
    nogc: NoGc<'_>,
    tables: &Tables,
    intr: &Intrinsics,
    global: Value,
    o: Value,
    units: Option<&[u16]>,
) -> bool {
    let list = holder_list(nogc, intr, global, o);
    if list == 0 {
        return false;
    }
    let Some(obj) = cell_of::<Object>(nogc, o, CellKind::Object) else {
        return false;
    };
    match units {
        Some(u) => class(u) & list != 0 && lacks(nogc, tables, obj, u),
        None => {
            ALL.iter().any(|&(n, bits)| {
                let u: Vec<u16> = n.encode_utf16().collect();
                bits & list != 0 && lacks(nogc, tables, obj, &u)
            }) || unfinished_symbols(nogc, intr)
                .any(|(sym, bits)| bits & list != 0 && lacks_symbol(nogc, obj, sym))
        }
    }
}

/// The well-known-symbol keys built-ins will have, with their lists:
/// `Function.prototype[@@hasInstance]` (1.13b),
/// `Array.prototype[@@iterator]` and `[@@unscopables]` (1.13f).
fn unfinished_symbols<'a>(
    nogc: NoGc<'a>,
    intr: &'a Intrinsics,
) -> impl Iterator<Item = (u32, u8)> + 'a {
    use super::WellKnown;
    let table = [
        (WellKnown::HasInstance, FUNCTION),
        (WellKnown::Iterator, ARRAY),
        (WellKnown::Unscopables, ARRAY),
        (WellKnown::Iterator, STRING_PROTO),
    ];
    table.into_iter().filter_map(move |(w, bits)| {
        let sym = intr.symbols.as_ref()?;
        Some((sym.well_known[w as usize].get(nogc).offset(), bits))
    })
}

/// Whether `holder` lacks own property symbol `sym` (a cell offset).
fn lacks_symbol(nogc: NoGc<'_>, holder: Gc<'_, Object>, sym: u32) -> bool {
    match nogc.handle::<crate::JsString>(sym) {
        Some(k) => object::get_own(nogc, holder, k).is_none(),
        None => true,
    }
}

/// The lists that name symbol `sym` (a cell offset).
fn symbol_class(nogc: NoGc<'_>, intr: &Intrinsics, sym: u32) -> u8 {
    unfinished_symbols(nogc, intr)
        .filter(|&(s, _)| s == sym)
        .fold(0, |acc, (_, bits)| acc | bits)
}

/// [`unfinished_own`] for symbol key `sym` (a cell offset).
pub(crate) fn unfinished_own_symbol(
    nogc: NoGc<'_>,
    intr: &Intrinsics,
    global: Value,
    o: Value,
    sym: u32,
) -> bool {
    let list = holder_list(nogc, intr, global, o);
    if list == 0 || symbol_class(nogc, intr, sym) & list == 0 {
        return false;
    }
    cell_of::<Object>(nogc, o, CellKind::Object).is_some_and(|obj| lacks_symbol(nogc, obj, sym))
}

/// [`unfinished_name`] for symbol key `sym` (a cell offset).
pub(crate) fn unfinished_symbol(
    nogc: NoGc<'_>,
    intr: &Intrinsics,
    global: Value,
    base: Value,
    sym: u32,
) -> bool {
    let bits = symbol_class(nogc, intr, sym);
    if bits == 0 {
        return false;
    }
    let mut cur = cell_of::<Object>(nogc, base, CellKind::Object);
    while let Some(o) = cur {
        let list = holder_list(nogc, intr, global, Value::object(HeapRef(o.offset())));
        if list & bits != 0 && lacks_symbol(nogc, o, sym) {
            return true;
        }
        cur = object::prototype(nogc, o);
    }
    false
}

/// Whether looking up named property `units` on object `base` would
/// find, once the built-ins are complete, a property that doesn't exist
/// yet: one of the unfinished built-in objects on `base`'s prototype
/// chain (itself included) lacks it. Called when the lookup found
/// nothing or reached `Object.prototype`, which those properties would
/// shadow. `global` is the global object.
pub(crate) fn unfinished_name(
    nogc: NoGc<'_>,
    tables: &Tables,
    intr: &Intrinsics,
    global: Value,
    base: Value,
    units: &[u16],
) -> bool {
    let bits = class(units);
    if bits == 0 {
        return false;
    }
    if bits & ANNEX_B != 0 {
        return true;
    }
    let mut cur = cell_of::<Object>(nogc, base, CellKind::Object);
    while let Some(o) = cur {
        let list = holder_list(nogc, intr, global, Value::object(HeapRef(o.offset())));
        if list & bits != 0 && lacks(nogc, tables, o, units) {
            return true;
        }
        cur = object::prototype(nogc, o);
    }
    false
}
