//! Abstract operations on objects and property keys for the built-ins
//! (ECMA-262 §7.1–§7.3, §10.1), task 1.13a (D-070, D-071).
//!
//! Every object here is an ordinary object (no proxies or exotic objects
//! other than arrays, whose `length` lives in the elements header).
//! Property keys are [`PropKey`]s: array indices go to the elements
//! store, other strings are atoms (which live as long as the engine).
//!
//! Getters, setters and `toString` / `valueOf` methods run through
//! [`Interp::call_value`], which can allocate and collect. A value a
//! built-in still needs after such a call or any allocation must be
//! reachable: in the caller's registers (a built-in's `this` and
//! arguments are), in an object that is, or in a temporary
//! ([`keep`]). Each built-in's temporaries are dropped when it returns
//! ([`super::call`]).

use ferrojs_bytecode::number;
use ferrojs_bytecode::{Completion, Thrown};
use ferrojs_core::Gc;
use ferrojs_value::{HeapRef, Kind, Value};

use super::{primitives, ErrorType};
use crate::interp::{cell_of, function_word, rooted, Interp};
use crate::object::Descriptor;
use crate::shape::Attrs;
use crate::{elements, object, CellKind, JsString, Object, PropertyValue, RootedValue};

/// A property key: an array index, another string (an atom's offset)
/// or a symbol (its cell's offset, task 1.13c).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PropKey {
    Index(u32),
    Name(u32),
    Symbol(u32),
}

impl PropKey {
    /// Whether the key is a String (an index or a name), not a Symbol.
    pub(crate) fn is_string(self) -> bool {
        !matches!(self, PropKey::Symbol(_))
    }
}

/// A property descriptor whose fields may be absent (ECMA-262 §6.2.6).
/// Its values must be kept reachable by whoever holds it.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct PropDesc {
    pub(crate) value: Option<Value>,
    pub(crate) writable: Option<bool>,
    pub(crate) get: Option<Value>,
    pub(crate) set: Option<Value>,
    pub(crate) enumerable: Option<bool>,
    pub(crate) configurable: Option<bool>,
}

impl PropDesc {
    pub(crate) fn is_accessor(&self) -> bool {
        self.get.is_some() || self.set.is_some()
    }

    pub(crate) fn is_data(&self) -> bool {
        self.value.is_some() || self.writable.is_some()
    }
}

/// The preferred type of ToPrimitive.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Hint {
    String,
    Number,
    /// No preference (`+`, `==`): OrdinaryToPrimitive treats it as
    /// number.
    Default,
}

/// Makes the symbol keys among `keys` reachable until the running
/// built-in returns (a key list held across script calls: a symbol
/// deleted from a dictionary-mode object is referenced only here).
pub(crate) fn keep_keys(it: &mut Interp<'_, '_>, keys: &[PropKey]) -> Result<(), Thrown> {
    for &k in keys {
        if let PropKey::Symbol(_) = k {
            let v = key_value(it, k)?;
            keep(it, v)?;
        }
    }
    Ok(())
}

/// Makes `v` reachable until the running built-in returns.
pub(crate) fn keep(it: &mut Interp<'_, '_>, v: Value) -> Result<(), Thrown> {
    if crate::value_ref(v.to_bits()).is_some() {
        it.push_temp(v)?;
    }
    Ok(())
}

/// The object cell of `v`, if it is an object.
pub(crate) fn object_of<'a>(it: &'a Interp<'_, '_>, v: Value) -> Option<Gc<'a, Object>> {
    cell_of::<Object>(it.s.nogc(), v, CellKind::Object)
}

/// IsCallable(`v`) (§7.2.3).
pub(crate) fn is_callable(it: &Interp<'_, '_>, v: Value) -> bool {
    function_word(it.s.nogc(), v).is_some()
}

/// A `TypeError` with `message`.
pub(crate) fn type_error<T>(it: &mut Interp<'_, '_>, message: &str) -> Result<T, Thrown> {
    Err(it.throw_error(ErrorType::Type, message))
}

/// The atom for `text`, interned now if needed.
pub(crate) fn atom(it: &mut Interp<'_, '_>, text: &str) -> Result<u32, Thrown> {
    let units: Vec<u16> = text.encode_utf16().collect();
    atom_units(it, &units)
}

fn atom_units(it: &mut Interp<'_, '_>, units: &[u16]) -> Result<u32, Thrown> {
    if let Some(a) = it.find_atom(units) {
        return Ok(a.offset());
    }
    let tables = &mut *it.tables;
    match crate::string::atom_units(it.s, tables, units) {
        Ok(a) => Ok(a.bind(it.s.nogc()).offset()),
        Err(_) => Err(it.out_of_memory()),
    }
}

/// The key for string `units`: an array index or an atom.
pub(crate) fn key_of_units(it: &mut Interp<'_, '_>, units: &[u16]) -> Result<PropKey, Thrown> {
    match number::array_index_of_units(units) {
        Some(i) => Ok(PropKey::Index(i)),
        None => atom_units(it, units).map(PropKey::Name),
    }
}

/// Whether `k` is `"length"`.
fn is_length(it: &Interp<'_, '_>, k: PropKey) -> bool {
    k == PropKey::Name(it.intrinsics.length.get(it.s.nogc()).offset())
}

/// The key as a JavaScript string value (an index's decimal digits).
pub(crate) fn key_value(it: &mut Interp<'_, '_>, k: PropKey) -> Completion {
    match k {
        PropKey::Name(a) => Ok(Value::string(HeapRef(a))),
        PropKey::Symbol(s) => Ok(Value::other(ferrojs_value::OtherKind::Symbol, HeapRef(s))),
        PropKey::Index(i) => {
            let units: Vec<u16> = i.to_string().encode_utf16().collect();
            it.make_string(&units)
        }
    }
}

/// ToPropertyKey(`v`) (§7.1.19).
pub(crate) fn to_property_key(it: &mut Interp<'_, '_>, v: Value) -> Result<PropKey, Thrown> {
    if let Some(i) = v.as_int32() {
        if let Ok(i) = u32::try_from(i) {
            return Ok(PropKey::Index(i));
        }
    }
    // Step 1. Let key be ? ToPrimitive(argument, string).
    let key = to_primitive(it, v, Hint::String)?;
    // Step 2. If key is a Symbol, return key.
    if let Some(sym) = crate::symbol::of_value(it.s.nogc(), key) {
        return Ok(PropKey::Symbol(sym.offset()));
    }
    // Step 3. Return ! ToString(key).
    let units = to_string(it, key)?;
    key_of_units(it, &units)
}

/// ToPropertyKey(`v`) for a key that is only looked up: `None` if it is
/// a string no atom exists for, which no object has as a property (so
/// lookups don't intern every key they see).
pub(crate) fn to_lookup_key(it: &mut Interp<'_, '_>, v: Value) -> Result<LookupKey, Thrown> {
    if let Some(i) = v.as_int32() {
        if let Ok(i) = u32::try_from(i) {
            return Ok(LookupKey {
                key: Some(PropKey::Index(i)),
                name: None,
            });
        }
    }
    let key = to_primitive(it, v, Hint::String)?;
    if let Some(sym) = crate::symbol::of_value(it.s.nogc(), key) {
        return Ok(LookupKey {
            key: Some(PropKey::Symbol(sym.offset())),
            name: None,
        });
    }
    let units = to_string(it, key)?;
    Ok(match number::array_index_of_units(&units) {
        Some(i) => LookupKey {
            key: Some(PropKey::Index(i)),
            name: None,
        },
        None => LookupKey {
            key: it.find_atom(&units).map(|a| PropKey::Name(a.offset())),
            name: Some(units),
        },
    })
}

/// A key from [`to_lookup_key`]: the property key if any object can
/// have it, and the name's text (not for indices).
pub(crate) struct LookupKey {
    pub(crate) key: Option<PropKey>,
    pub(crate) name: Option<Vec<u16>>,
}

/// Fails cleanly if reflecting on `o`'s own property `k` (all its own
/// keys for `None`) would see a built-in property that doesn't exist
/// yet ([`super::unfinished_own`]).
pub(crate) fn check_reflection(
    it: &mut Interp<'_, '_>,
    o: Value,
    k: Option<&LookupKey>,
) -> Result<(), Thrown> {
    let global = it.global_value();
    if let Some(LookupKey {
        key: Some(PropKey::Symbol(sym)),
        ..
    }) = k
    {
        let nogc = it.s.nogc();
        if super::unfinished_own_symbol(nogc, it.intrinsics, global, o, *sym) {
            return it.fail();
        }
        return Ok(());
    }
    let units = match k {
        Some(LookupKey { name: None, .. }) => return Ok(()),
        Some(LookupKey { name: Some(u), .. }) => Some(u.as_slice()),
        None => None,
    };
    if super::unfinished_own(it.s.nogc(), it.tables, it.intrinsics, global, o, units) {
        return it.fail();
    }
    Ok(())
}

/// ToPrimitive(`v`, `hint`) (§7.1.1).
pub(crate) fn to_primitive(it: &mut Interp<'_, '_>, v: Value, hint: Hint) -> Completion {
    if object_of(it, v).is_none() {
        // Step 2. Return input.
        return Ok(v);
    }
    // Step 1a. Let exoticToPrim be ? GetMethod(input, @@toPrimitive).
    let w = super::symbol::well_known(it, super::WellKnown::ToPrimitive);
    let sym = crate::symbol::of_value(it.s.nogc(), w)
        .expect("a symbol")
        .offset();
    let exotic = get(it, v, PropKey::Symbol(sym), v)?;
    // Step 1b. If exoticToPrim is not undefined.
    if !exotic.is_undefined() && !exotic.is_null() {
        // GetMethod step 3: not callable is a TypeError.
        if !is_callable(it, exotic) {
            return type_error(it, "Symbol.toPrimitive is not a function");
        }
        keep(it, exotic)?;
        // Step 1b.i-iii. The hint as a string.
        let text = match hint {
            Hint::String => "string",
            Hint::Number => "number",
            Hint::Default => "default",
        };
        let units: Vec<u16> = text.encode_utf16().collect();
        let h = it.make_string(&units)?;
        keep(it, h)?;
        // Step 1b.iv. Let result be ? Call(exoticToPrim, input, « hint »).
        let result = it.call_value(exotic, v, &[h])?;
        // Step 1b.v-vi. Not an object: return it; else a TypeError.
        if object_of(it, result).is_none() {
            return Ok(result);
        }
        return type_error(it, "Symbol.toPrimitive returned an object");
    }
    // Step 1d. Return ? OrdinaryToPrimitive(input, preferredType).
    ordinary_to_primitive(it, v, hint)
}

/// OrdinaryToPrimitive(`o`, `hint`) (§7.1.1.1).
fn ordinary_to_primitive(it: &mut Interp<'_, '_>, o: Value, hint: Hint) -> Completion {
    // Steps 1-2. "toString" then "valueOf" for string, the reverse for
    // number.
    let to_string = it.intrinsics.to_string.get(it.s.nogc()).offset();
    let value_of = atom(it, "valueOf")?;
    let names = match hint {
        Hint::String => [to_string, value_of],
        Hint::Number | Hint::Default => [value_of, to_string],
    };
    // Step 3. For each name.
    for name in names {
        // Step 3a. Let method be ? Get(O, name).
        let method = get(it, o, PropKey::Name(name), o)?;
        // Step 3b. If IsCallable(method), let result be ? Call(method,
        // O); if it is not an Object, return it.
        if is_callable(it, method) {
            keep(it, method)?;
            let result = it.call_value(method, o, &[])?;
            if object_of(it, result).is_none() {
                return Ok(result);
            }
        }
    }
    // Step 4. Throw a TypeError.
    type_error(it, "cannot convert an object to a primitive value")
}

/// ToString(`v`) (§7.1.17) as code units.
pub(crate) fn to_string(it: &mut Interp<'_, '_>, v: Value) -> Result<Vec<u16>, Thrown> {
    // Step 9-10 (objects): ? ToPrimitive(argument, string), then
    // ToString of that.
    let v = to_primitive(it, v, Hint::String)?;
    // Step 2. If argument is a Symbol, throw a TypeError.
    if crate::symbol::of_value(it.s.nogc(), v).is_some() {
        return type_error(it, "cannot convert a symbol to a string");
    }
    // Steps 1, 3-8.
    match it.text(v) {
        Some(units) => Ok(units),
        None => it.fail(),
    }
}

/// \[\[GetOwnProperty\]\] (§10.1.5.1) of object `o`: an element, an
/// array's `length`, or a named property.
pub(crate) fn get_own_property(
    it: &Interp<'_, '_>,
    o: Value,
    k: PropKey,
) -> Option<(PropertyValue, Attrs)> {
    let nogc = it.s.nogc();
    let obj = cell_of::<Object>(nogc, o, CellKind::Object)?;
    match k {
        PropKey::Index(i) => {
            elements::get_own_property(nogc, obj, i).map(|(v, a)| (PropertyValue::Data(v), a))
        }
        PropKey::Name(a) => {
            if is_length(it, k) && elements::is_array(nogc, obj) {
                let len = Value::number(f64::from(elements::length(nogc, obj)));
                let attrs = if elements::length_writable(nogc, obj) {
                    Attrs::WRITABLE
                } else {
                    Attrs(0)
                };
                return Some((PropertyValue::Data(len), attrs));
            }
            let key = nogc.handle::<JsString>(a)?;
            object::get_own(nogc, obj, key)
        }
        PropKey::Symbol(s) => object::get_own(nogc, obj, nogc.handle::<JsString>(s)?),
    }
}

/// The prototype of object `o`, as a value (`null` if none).
pub(crate) fn prototype_value(it: &Interp<'_, '_>, o: Value) -> Value {
    let nogc = it.s.nogc();
    cell_of::<Object>(nogc, o, CellKind::Object)
        .and_then(|obj| object::prototype(nogc, obj))
        .map_or(Value::NULL, |p| Value::object(HeapRef(p.offset())))
}

/// \[\[Get\]\] (OrdinaryGet, §10.1.8.1) of object `o` with `receiver`
/// as `this` for a getter.
pub(crate) fn get(it: &mut Interp<'_, '_>, o: Value, k: PropKey, receiver: Value) -> Completion {
    let op = Value::object(HeapRef(
        it.intrinsics.object_prototype.get(it.s.nogc()).offset(),
    ));
    let mut cur = o;
    loop {
        // A property the built-ins will have (1.13) is missing, or
        // Object.prototype's would be found instead: fail cleanly.
        if cur == op && unfinished(it, o, k) {
            return it.fail();
        }
        // Step 1. Let desc be ? O.[[GetOwnProperty]](P).
        match get_own_property(it, cur, k) {
            // Step 2. If desc is undefined, the parent's [[Get]], or
            // undefined at the end of the chain.
            None => {
                cur = prototype_value(it, cur);
                if cur.is_null() {
                    if unfinished(it, o, k) {
                        return it.fail();
                    }
                    return Ok(Value::UNDEFINED);
                }
            }
            // Step 3. A data descriptor: its value.
            Some((PropertyValue::Data(v), _)) => return Ok(v),
            // Steps 4-7. An accessor: undefined without a getter, else
            // ? Call(getter, Receiver).
            Some((PropertyValue::Accessor { get, .. }, _)) => {
                if get.is_undefined() {
                    return Ok(Value::UNDEFINED);
                }
                return it.call_value(get, receiver, &[]);
            }
        }
    }
}

/// Whether named key `k` on `base` is a built-in property that doesn't
/// exist yet ([`super::unfinished_name`]).
pub(crate) fn unfinished(it: &Interp<'_, '_>, base: Value, k: PropKey) -> bool {
    let a = match k {
        PropKey::Name(a) => a,
        PropKey::Symbol(sym) => {
            let g = it.global_value();
            return super::unfinished_symbol(it.s.nogc(), it.intrinsics, g, base, sym);
        }
        PropKey::Index(_) => return false,
    };
    let nogc = it.s.nogc();
    let Some(key) = nogc.handle::<JsString>(a) else {
        return false;
    };
    let units = crate::string::units(nogc, key);
    super::unfinished_name(
        nogc,
        it.tables,
        it.intrinsics,
        it.global_value(),
        base,
        &units,
    )
}

/// HasProperty (OrdinaryHasProperty, §10.1.7.1).
pub(crate) fn has_property(it: &Interp<'_, '_>, o: Value, k: PropKey) -> bool {
    let mut cur = o;
    while !cur.is_null() {
        if get_own_property(it, cur, k).is_some() {
            return true;
        }
        cur = prototype_value(it, cur);
    }
    false
}

/// \[\[Set\]\] (OrdinarySet, §10.1.9.1) of object `o` with `o` itself as
/// the receiver: whether it succeeded (a setter's call always does).
pub(crate) fn set(it: &mut Interp<'_, '_>, o: Value, k: PropKey, v: Value) -> Result<bool, Thrown> {
    // OrdinarySetWithOwnDescriptor: the own or inherited property that
    // decides.
    let mut cur = o;
    let found = loop {
        match get_own_property(it, cur, k) {
            Some(p) => break Some((cur, p)),
            None => {
                cur = prototype_value(it, cur);
                if cur.is_null() {
                    // An accessor or method the built-ins will have
                    // (`Object.prototype.__proto__`, ...) would decide.
                    if unfinished(it, o, k) {
                        return it.fail();
                    }
                    break None;
                }
            }
        }
    };
    match found {
        Some((_, (PropertyValue::Accessor { set, .. }, _))) => {
            // Steps 4-7: call the setter, or refuse without one.
            if set.is_undefined() {
                return Ok(false);
            }
            it.call_value(set, o, &[v])?;
            Ok(true)
        }
        Some((_, (PropertyValue::Data(_), attrs))) if !attrs.contains(Attrs::WRITABLE) => Ok(false),
        Some((owner, (PropertyValue::Data(_), _))) if owner == o => {
            // Step 2d: update the receiver's own data property.
            define_own_property(
                it,
                o,
                k,
                &PropDesc {
                    value: Some(v),
                    ..PropDesc::default()
                },
            )
        }
        // Step 2c-e: CreateDataProperty on the receiver.
        _ => create_data_property(it, o, k, v),
    }
}

/// Set(`o`, `k`, `v`, true): a `TypeError` if refused.
pub(crate) fn set_or_throw(
    it: &mut Interp<'_, '_>,
    o: Value,
    k: PropKey,
    v: Value,
) -> Result<(), Thrown> {
    if set(it, o, k, v)? {
        Ok(())
    } else {
        type_error(it, "the property can't be assigned")
    }
}

/// CreateDataProperty (§7.3.5): defines a writable, enumerable,
/// configurable data property.
pub(crate) fn create_data_property(
    it: &mut Interp<'_, '_>,
    o: Value,
    k: PropKey,
    v: Value,
) -> Result<bool, Thrown> {
    define_own_property(
        it,
        o,
        k,
        &PropDesc {
            value: Some(v),
            writable: Some(true),
            enumerable: Some(true),
            configurable: Some(true),
            ..PropDesc::default()
        },
    )
}

/// CreateDataPropertyOrThrow (§7.3.7).
pub(crate) fn create_data_property_or_throw(
    it: &mut Interp<'_, '_>,
    o: Value,
    k: PropKey,
    v: Value,
) -> Result<(), Thrown> {
    if create_data_property(it, o, k, v)? {
        Ok(())
    } else {
        type_error(it, "the property can't be defined")
    }
}

/// DefinePropertyOrThrow (§7.3.8).
pub(crate) fn define_or_throw(
    it: &mut Interp<'_, '_>,
    o: Value,
    k: PropKey,
    desc: &PropDesc,
) -> Result<(), Thrown> {
    if define_own_property(it, o, k, desc)? {
        Ok(())
    } else {
        type_error(it, "the property can't be defined")
    }
}

/// \[\[DefineOwnProperty\]\] (OrdinaryDefineOwnProperty, §10.1.6.1, and
/// for an array's `length` §10.4.2.1 step 2) of object `o`. Accessor
/// elements don't exist yet: defining one fails cleanly.
pub(crate) fn define_own_property(
    it: &mut Interp<'_, '_>,
    o: Value,
    k: PropKey,
    desc: &PropDesc,
) -> Result<bool, Thrown> {
    let nogc = it.s.nogc();
    let Some(obj) = cell_of::<Object>(nogc, o, CellKind::Object) else {
        return it.fail();
    };
    if is_length(it, k) && elements::is_array(nogc, obj) {
        return define_array_length(it, o, desc);
    }
    if let PropKey::Symbol(sym) = k {
        // A non-configurable member the built-ins will have
        // (Function.prototype[@@hasInstance]) would refuse.
        let g = it.global_value();
        if super::unfinished_own_symbol(it.s.nogc(), it.intrinsics, g, o, sym) {
            return it.fail();
        }
    }
    if matches!(k, PropKey::Index(_)) && desc.is_accessor() {
        // Accessor elements: not yet (D-071).
        return it.fail();
    }
    let done = it.s.scope(|n| {
        let nogc = n.nogc();
        let obj = n.root(cell_of::<Object>(nogc, o, CellKind::Object).expect("checked"));
        let root = |v: Option<Value>| -> Result<Option<RootedValue<'_>>, ()> {
            match v {
                None => Ok(None),
                Some(v) => rooted(n, v).map(Some).ok_or(()),
            }
        };
        let (Ok(value), Ok(get), Ok(set)) = (root(desc.value), root(desc.get), root(desc.set))
        else {
            return Ok(None);
        };
        let d = Descriptor {
            value,
            writable: desc.writable,
            get,
            set,
            enumerable: desc.enumerable,
            configurable: desc.configurable,
        };
        match k {
            PropKey::Index(i) => elements::define_property(n, obj, i, d).map(Some),
            PropKey::Name(a) | PropKey::Symbol(a) => {
                let key = n.root(n.nogc().handle::<JsString>(a).expect("a live key"));
                object::define_property(n, obj, key, d).map(Some)
            }
        }
    });
    match done {
        Ok(Some(ok)) => Ok(ok),
        Ok(None) => it.fail(),
        Err(_) => Err(it.out_of_memory()),
    }
}

/// \[\[DefineOwnProperty\]\] of array `a`'s `length` (§10.4.2.1 step 2,
/// ArraySetLength §10.4.2.4).
fn define_array_length(it: &mut Interp<'_, '_>, a: Value, desc: &PropDesc) -> Result<bool, Thrown> {
    // Steps 3-5 come before any validation (their RangeError wins) and
    // before the old length is read (step 7): ToNumber can run script.
    let new_len = match desc.value {
        // ArraySetLength step 1: no [[Value]], OrdinaryDefineOwnProperty.
        None => None,
        Some(v) => Some(array_length_value(it, a, v)?),
    };
    let nogc = it.s.nogc();
    let obj = cell_of::<Object>(nogc, a, CellKind::Object).expect("an array");
    let writable = elements::length_writable(nogc, obj);
    let old = elements::length(nogc, obj);
    let new_len = new_len.unwrap_or(old);
    // `length` is a non-configurable, non-enumerable data property: the
    // generic validation (§10.1.6.3 step 5) for what's asked (steps 1
    // and 11 go through OrdinaryDefineOwnProperty).
    if desc.configurable == Some(true) || desc.enumerable == Some(true) || desc.is_accessor() {
        return Ok(false);
    }
    // Step 12-13 (and §10.1.6.3 step 5 for no [[Value]]): a non-writable
    // length can't become writable or change.
    if !writable && (desc.writable == Some(true) || new_len != old) {
        return Ok(false);
    }
    let shrank = it.s.scope(|n| {
        let obj = n.root(cell_of::<Object>(n.nogc(), a, CellKind::Object).expect("an array"));
        elements::set_length(n, obj, new_len)
    });
    let ok = match shrank {
        Ok(ok) => ok,
        Err(_) => return Err(it.out_of_memory()),
    };
    // Steps 15-19: a writable false in the descriptor applies even when
    // deleting stopped early.
    if desc.writable == Some(false) {
        let nogc = it.s.nogc();
        let obj = cell_of::<Object>(nogc, a, CellKind::Object).expect("an array");
        elements::set_length_readonly(nogc, obj);
    }
    Ok(ok)
}

/// ArraySetLength steps 3-5 (§10.4.2.4) for array `a`: ToUint32 and
/// ToNumber of `v` (each converting it, as the spec does), a
/// `RangeError` unless they agree.
fn array_length_value(it: &mut Interp<'_, '_>, a: Value, v: Value) -> Result<u32, Thrown> {
    let (len, number) = match v.as_number() {
        // A number converts without running script.
        Some(x) => (number::to_uint32(x), x),
        None => {
            // `a` and `v` stay reachable while valueOf or toString run.
            let mark = it.temps_mark();
            let converted = keep(it, a).and_then(|()| keep(it, v)).and_then(|()| {
                let len = number::to_uint32(primitives::to_number(it, v)?);
                let number = primitives::to_number(it, v)?;
                Ok((len, number))
            });
            it.pop_temps(mark);
            converted?
        }
    };
    if f64::from(len) != number {
        return Err(it.throw_error(ErrorType::Range, "invalid array length"));
    }
    Ok(len)
}

/// \[\[OwnPropertyKeys\]\] (OrdinaryOwnPropertyKeys, §10.1.11.1): array
/// indices ascending, then the other strings in creation order (an
/// array's `length` first).
pub(crate) fn own_property_keys(it: &Interp<'_, '_>, o: Value) -> Vec<PropKey> {
    let nogc = it.s.nogc();
    let Some(obj) = cell_of::<Object>(nogc, o, CellKind::Object) else {
        return Vec::new();
    };
    let mut keys: Vec<PropKey> = elements::keys(nogc, obj)
        .into_iter()
        .map(PropKey::Index)
        .collect();
    if elements::is_array(nogc, obj) {
        keys.push(PropKey::Name(it.intrinsics.length.get(nogc).offset()));
    }
    // Strings in creation order, then symbols in creation order.
    let named = object::own_keys(nogc, obj);
    keys.extend(
        named
            .iter()
            .filter(|&&k| !crate::symbol::is_symbol_cell(nogc, k))
            .map(|k| PropKey::Name(k.offset())),
    );
    keys.extend(
        named
            .iter()
            .filter(|&&k| crate::symbol::is_symbol_cell(nogc, k))
            .map(|k| PropKey::Symbol(k.offset())),
    );
    keys
}

/// \[\[SetPrototypeOf\]\] (OrdinarySetPrototypeOf, §10.1.2.1) of object
/// `o` to object `proto` or `null`.
pub(crate) fn set_prototype_of(
    it: &mut Interp<'_, '_>,
    o: Value,
    proto: Value,
) -> Result<bool, Thrown> {
    // Step 1. Let current be O.[[Prototype]].
    let current = prototype_value(it, o);
    // Step 2. If SameValue(V, current), return true.
    if current == proto {
        return Ok(true);
    }
    let nogc = it.s.nogc();
    // Object.prototype is an immutable prototype exotic object
    // (§10.4.7.1 SetImmutablePrototype): only its current value succeeds.
    if o == Value::object(HeapRef(it.intrinsics.object_prototype.get(nogc).offset())) {
        return Ok(false);
    }
    let obj = cell_of::<Object>(nogc, o, CellKind::Object).expect("an object");
    // Steps 3-4. If O is not extensible, return false.
    if !object::is_extensible(nogc, obj) {
        return Ok(false);
    }
    // Steps 5-8. No cycles: walk V's chain looking for O (every object is
    // ordinary, so the walk always ends).
    let mut p = proto;
    while !p.is_null() {
        if p == o {
            return Ok(false);
        }
        p = prototype_value(it, p);
    }
    // Step 9. Set O.[[Prototype]] to V.
    let done = it.s.scope(|n| {
        let nogc = n.nogc();
        let obj = n.root(cell_of::<Object>(nogc, o, CellKind::Object).expect("an object"));
        let p = cell_of::<Object>(nogc, proto, CellKind::Object).map(|p| n.root(p));
        object::set_prototype(n, obj, p)
    });
    done.map_err(|_| it.out_of_memory())?;
    Ok(true)
}

/// \[\[PreventExtensions\]\] (OrdinaryPreventExtensions, §10.1.4.1).
pub(crate) fn prevent_extensions(it: &mut Interp<'_, '_>, o: Value) -> Result<(), Thrown> {
    let nogc = it.s.nogc();
    let obj = cell_of::<Object>(nogc, o, CellKind::Object).expect("an object");
    if !object::is_extensible(nogc, obj) {
        return Ok(());
    }
    let done = it.s.scope(|n| {
        let obj = n.root(cell_of::<Object>(n.nogc(), o, CellKind::Object).expect("an object"));
        object::prevent_extensions(n, obj)
    });
    done.map_err(|_| it.out_of_memory())
}

/// \[\[IsExtensible\]\] of object `o`.
pub(crate) fn is_extensible(it: &Interp<'_, '_>, o: Value) -> bool {
    let nogc = it.s.nogc();
    cell_of::<Object>(nogc, o, CellKind::Object).is_some_and(|obj| object::is_extensible(nogc, obj))
}

/// OrdinaryObjectCreate(`proto`) (§10.1.12): a new ordinary object.
pub(crate) fn new_object(it: &mut Interp<'_, '_>, proto: Value) -> Completion {
    let tables = &mut *it.tables;
    let made = it.s.scope(|n| {
        let p = cell_of::<Object>(n.nogc(), proto, CellKind::Object).map(|p| n.root(p));
        object::new_object(n, tables, p, object::DEFAULT_INLINE).map(|o| o.bind(n.nogc()).offset())
    });
    match made {
        Ok(o) => Ok(Value::object(HeapRef(o))),
        Err(_) => Err(it.out_of_memory()),
    }
}

/// CreateArrayFromList(`values`) (§7.3.18). The values must be
/// reachable.
pub(crate) fn create_array(it: &mut Interp<'_, '_>, values: &[Value]) -> Completion {
    let tables = &mut *it.tables;
    let intr = it.intrinsics;
    let made =
        it.s.scope(|n| -> Result<Option<u32>, ferrojs_core::AllocError> {
            let proto = n.root(intr.array_prototype.get(n.nogc()));
            // Room for every value up front: no store regrown per element.
            let cap = u32::try_from(values.len()).unwrap_or(u32::MAX);
            let a = elements::new_array_with(n, tables, Some(proto), cap)?.bind(n.nogc());
            let a = n.root(a);
            for (i, &v) in values.iter().enumerate() {
                // The new array is extensible with a writable length and
                // its elements so far all appended: writing at its length
                // is CreateDataProperty. The general path below takes what
                // that refuses (a store past the dense limit, a dead cell).
                if elements::append_in_place(n.nogc(), a.get(n.nogc()), v) {
                    continue;
                }
                let Some(v) = rooted(n, v) else {
                    return Ok(None);
                };
                let i =
                    u32::try_from(i).map_err(|_| ferrojs_core::AllocError::BadSize(u64::MAX))?;
                // CreateDataPropertyOrThrow: inherited elements don't matter.
                elements::define_property(n, a, i, Descriptor::data(v, Attrs::DEFAULT))?;
            }
            Ok(Some(a.get(n.nogc()).offset()))
        });
    match made {
        Ok(Some(a)) => Ok(Value::object(HeapRef(a))),
        Ok(None) => it.fail(),
        Err(_) => Err(it.out_of_memory()),
    }
}

/// FromPropertyDescriptor (§6.2.6.4) of an own property: a new object
/// with `value` and `writable` or `get` and `set`, then `enumerable`
/// and `configurable`; `undefined` for no property. The property's
/// values must be reachable.
pub(crate) fn from_property_descriptor(
    it: &mut Interp<'_, '_>,
    p: Option<(PropertyValue, Attrs)>,
) -> Completion {
    // Step 1. If Desc is undefined, return undefined.
    let Some((pv, attrs)) = p else {
        return Ok(Value::UNDEFINED);
    };
    // Step 2. Let obj be OrdinaryObjectCreate(%Object.prototype%).
    let proto = Value::object(HeapRef(
        it.intrinsics.object_prototype.get(it.s.nogc()).offset(),
    ));
    let obj = new_object(it, proto)?;
    keep(it, obj)?;
    // Steps 4-9, in that order.
    let mut fields: Vec<(&str, Value)> = match pv {
        PropertyValue::Data(v) => vec![
            ("value", v),
            (
                "writable",
                Value::from_bool(attrs.contains(Attrs::WRITABLE)),
            ),
        ],
        PropertyValue::Accessor { get, set } => vec![("get", get), ("set", set)],
    };
    fields.push((
        "enumerable",
        Value::from_bool(attrs.contains(Attrs::ENUMERABLE)),
    ));
    fields.push((
        "configurable",
        Value::from_bool(attrs.contains(Attrs::CONFIGURABLE)),
    ));
    for (name, v) in fields {
        let k = atom(it, name)?;
        create_data_property_or_throw(it, obj, PropKey::Name(k), v)?;
    }
    // Step 10. Return obj.
    Ok(obj)
}

/// ToPropertyDescriptor (§6.2.6.5) of `v`. The values it finds are kept
/// reachable ([`keep`]).
pub(crate) fn to_property_descriptor(
    it: &mut Interp<'_, '_>,
    v: Value,
) -> Result<PropDesc, Thrown> {
    // Step 1. If Obj is not an Object, throw a TypeError.
    if object_of(it, v).is_none() {
        return type_error(it, "a property descriptor must be an object");
    }
    // Step 2. Let desc be a new Property Descriptor with no fields.
    let mut desc = PropDesc::default();
    // Steps 3-14: for each field in order, HasProperty, then Get.
    let field = |it: &mut Interp<'_, '_>, name: &str| -> Result<Option<Value>, Thrown> {
        let k = PropKey::Name(atom(it, name)?);
        if !has_property(it, v, k) {
            return Ok(None);
        }
        let x = get(it, v, k, v)?;
        keep(it, x)?;
        Ok(Some(x))
    };
    let truthy = |it: &Interp<'_, '_>, x: Value| to_boolean(it, x);
    if let Some(x) = field(it, "enumerable")? {
        desc.enumerable = Some(truthy(it, x));
    }
    if let Some(x) = field(it, "configurable")? {
        desc.configurable = Some(truthy(it, x));
    }
    desc.value = field(it, "value")?;
    if let Some(x) = field(it, "writable")? {
        desc.writable = Some(truthy(it, x));
    }
    if let Some(g) = field(it, "get")? {
        // Step 12c. If IsCallable(getter) is false and getter is not
        // undefined, throw a TypeError.
        if !g.is_undefined() && !is_callable(it, g) {
            return type_error(it, "a getter must be a function");
        }
        desc.get = Some(g);
    }
    if let Some(s) = field(it, "set")? {
        if !s.is_undefined() && !is_callable(it, s) {
            return type_error(it, "a setter must be a function");
        }
        desc.set = Some(s);
    }
    // Step 15. Both kinds of field: a TypeError.
    if desc.is_accessor() && desc.is_data() {
        return type_error(
            it,
            "a property descriptor can't have both a value and accessors",
        );
    }
    Ok(desc)
}

/// ToBoolean (§7.1.2).
pub(crate) fn to_boolean(it: &Interp<'_, '_>, v: Value) -> bool {
    match v.kind() {
        Kind::Undefined | Kind::Null | Kind::Uninitialized => false,
        Kind::Bool(b) => b,
        Kind::Int32(i) => i != 0,
        Kind::Double(d) => !(d == 0.0 || d.is_nan()),
        Kind::String(_) => it.text(v).is_some_and(|u| !u.is_empty()),
        Kind::Object(_) | Kind::Other(..) => true,
    }
}

/// ToObject (§7.1.18). A primitive's new wrapper object, which nothing
/// else refers to, is kept until the running built-in returns, so the
/// callers can allocate and run script code with it (D-129).
pub(crate) fn to_object(it: &mut Interp<'_, '_>, v: Value) -> Completion {
    let o = super::primitives::to_object(it, v)?;
    if o != v {
        keep(it, o)?;
    }
    Ok(o)
}

/// SameValue (§7.2.10).
pub(crate) fn same_value(it: &Interp<'_, '_>, a: Value, b: Value) -> bool {
    object::same_value(it.s.nogc(), a, b)
}
