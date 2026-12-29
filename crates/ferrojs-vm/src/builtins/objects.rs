//! The `Object` constructor and its functions (ECMA-262 §20.1.1–§20.1.2)
//! and `Object.prototype`'s methods (§20.1.3), task 1.13a (D-070).
//!
//! Wrapper objects for primitives come with 1.13d: until then ToObject
//! of a boolean, number or string fails cleanly, except where the
//! result can't be observed (a number or boolean source of
//! `Object.assign` has no own properties).

use ferrojs_bytecode::{Completion, Thrown};
use ferrojs_value::{HeapRef, Kind, Value};

use super::error::prototype_from_constructor;
use super::props::{
    self, create_array, create_data_property_or_throw, define_or_throw, from_property_descriptor,
    get, get_own_property, keep, key_value, object_of, own_property_keys, to_object,
    to_property_descriptor, to_property_key, type_error, PropDesc, PropKey,
};
use super::Builtin;
use crate::interp::Interp;
use crate::shape::Attrs;
use crate::{elements, CellKind, Object, PropertyValue};

/// Runs `Object` or one of the functions of this module.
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
        Builtin::Object => construct(it, callee, arg(0), new_target),
        Builtin::ObjectAssign => assign(it, arg(0), args.get(1..).unwrap_or(&[])),
        Builtin::ObjectCreate => create(it, arg(0), arg(1)),
        Builtin::ObjectDefineProperties => {
            if object_of(it, arg(0)).is_none() {
                return type_error(it, "Object.defineProperties called on a non-object");
            }
            define_properties(it, arg(0), arg(1))
        }
        Builtin::ObjectDefineProperty => define_property(it, arg(0), arg(1), arg(2)),
        Builtin::ObjectEntries => enumerable_own(it, arg(0), Collect::Entries),
        Builtin::ObjectFreeze => integrity(it, arg(0), true),
        Builtin::ObjectGetOwnPropertyDescriptor => {
            // Step 1. Let obj be ? ToObject(O). Step 2. Let key be
            // ? ToPropertyKey(P).
            let obj = to_object(it, arg(0))?;
            let key = props::to_lookup_key(it, arg(1))?;
            props::check_reflection(it, obj, Some(&key))?;
            // Steps 3-4.
            let desc = key.key.and_then(|key| get_own_property(it, obj, key));
            from_property_descriptor(it, desc)
        }
        Builtin::ObjectGetOwnPropertyDescriptors => descriptors(it, arg(0)),
        Builtin::ObjectGetOwnPropertyNames => {
            // GetOwnPropertyKeys(O, string) (§20.1.2.11.1).
            let obj = to_object(it, arg(0))?;
            props::check_reflection(it, obj, None)?;
            let keys: Vec<PropKey> = own_property_keys(it, obj)
                .into_iter()
                .filter(|k| k.is_string())
                .collect();
            keys_array(it, &keys)
        }
        Builtin::ObjectGetOwnPropertySymbols => {
            // GetOwnPropertyKeys(O, symbol) (§20.1.2.11.1).
            let obj = to_object(it, arg(0))?;
            props::check_reflection(it, obj, None)?;
            let keys: Vec<PropKey> = own_property_keys(it, obj)
                .into_iter()
                .filter(|k| !k.is_string())
                .collect();
            keys_array(it, &keys)
        }
        Builtin::ObjectGetPrototypeOf => {
            // Step 1. Let obj be ? ToObject(O). Step 2.
            let obj = to_object(it, arg(0))?;
            Ok(props::prototype_value(it, obj))
        }
        Builtin::ObjectHasOwn => {
            // Steps 1-3.
            let obj = to_object(it, arg(0))?;
            let key = props::to_lookup_key(it, arg(1))?;
            props::check_reflection(it, obj, Some(&key))?;
            Ok(Value::from_bool(key.key.is_some_and(|key| {
                get_own_property(it, obj, key).is_some()
            })))
        }
        Builtin::ObjectIs => Ok(Value::from_bool(props::same_value(it, arg(0), arg(1)))),
        Builtin::ObjectIsExtensible => {
            // Step 1. If O is not an Object, return false.
            Ok(Value::from_bool(props::is_extensible(it, arg(0))))
        }
        Builtin::ObjectIsFrozen => test_integrity(it, arg(0), true),
        Builtin::ObjectIsSealed => test_integrity(it, arg(0), false),
        Builtin::ObjectKeys => enumerable_own(it, arg(0), Collect::Keys),
        Builtin::ObjectPreventExtensions => {
            // Step 1. If O is not an Object, return O.
            if object_of(it, arg(0)).is_some() {
                // Steps 2-3 (ordinary objects always succeed).
                props::prevent_extensions(it, arg(0))?;
            }
            // Step 4. Return O.
            Ok(arg(0))
        }
        Builtin::ObjectSeal => integrity(it, arg(0), false),
        Builtin::ObjectSetPrototypeOf => set_prototype_of(it, arg(0), arg(1)),
        Builtin::ObjectValues => enumerable_own(it, arg(0), Collect::Values),
        Builtin::ObjectProtoHasOwnProperty => {
            // Step 1. Let P be ? ToPropertyKey(V). Step 2. Let O be
            // ? ToObject(this value). Step 3. HasOwnProperty(O, P).
            let key = props::to_lookup_key(it, arg(0))?;
            let o = to_object(it, this)?;
            props::check_reflection(it, o, Some(&key))?;
            Ok(Value::from_bool(
                key.key
                    .is_some_and(|key| get_own_property(it, o, key).is_some()),
            ))
        }
        Builtin::ObjectProtoIsPrototypeOf => is_prototype_of(it, this, arg(0)),
        Builtin::ObjectProtoPropertyIsEnumerable => {
            // Steps 1-2.
            let key = props::to_lookup_key(it, arg(0))?;
            let o = to_object(it, this)?;
            props::check_reflection(it, o, Some(&key))?;
            // Steps 3-4.
            let enumerable = key
                .key
                .and_then(|key| get_own_property(it, o, key))
                .is_some_and(|(_, a)| a.contains(Attrs::ENUMERABLE));
            Ok(Value::from_bool(enumerable))
        }
        Builtin::ObjectProtoToLocaleString => {
            // Step 1. Let O be the this value. Step 2. Return
            // ? Invoke(O, "toString").
            let o = to_object(it, this)?;
            let k = PropKey::Name(it.intrinsics.to_string.get(it.s.nogc()).offset());
            let f = get(it, o, k, this)?;
            if !props::is_callable(it, f) {
                return type_error(it, "toString is not a function");
            }
            keep(it, f)?;
            it.call_value(f, this, &[])
        }
        Builtin::ObjectProtoToString => to_string(it, this),
        Builtin::ObjectProtoValueOf => {
            // Step 1. Return ? ToObject(this value).
            to_object(it, this)
        }
        _ => unreachable!("not an Object built-in"),
    }
}

/// `Object(value)` (§20.1.1.1).
fn construct(
    it: &mut Interp<'_, '_>,
    callee: Value,
    value: Value,
    new_target: Value,
) -> Completion {
    // Step 1. If NewTarget is neither undefined nor the active function
    // object, return ? OrdinaryCreateFromConstructor(NewTarget,
    // "%Object.prototype%").
    let object_prototype = it.intrinsics.object_prototype.get(it.s.nogc()).offset();
    if !new_target.is_undefined() && new_target != callee {
        let proto = prototype_from_constructor(it, new_target, object_prototype)?;
        return props::new_object(it, Value::object(HeapRef(proto)));
    }
    // Step 2. If value is undefined or null, return
    // OrdinaryObjectCreate(%Object.prototype%).
    if value.is_undefined() || value.is_null() {
        return props::new_object(it, Value::object(HeapRef(object_prototype)));
    }
    // Step 3. Return ! ToObject(value).
    to_object(it, value)
}

/// `Object.assign(target, ...sources)` (§20.1.2.1).
fn assign(it: &mut Interp<'_, '_>, target: Value, sources: &[Value]) -> Completion {
    // Step 1. Let to be ? ToObject(target).
    let to = to_object(it, target)?;
    // Step 3. For each element nextSource of sources.
    for &source in sources {
        // Step 3a. Skip undefined and null.
        match source.kind() {
            Kind::Undefined | Kind::Null => continue,
            // A Number or Boolean wrapper has no own properties.
            Kind::Bool(_) | Kind::Int32(_) | Kind::Double(_) => continue,
            Kind::String(_) => {
                // A String wrapper's own enumerable properties are its
                // indices, each one code unit.
                let units = it.text(source).unwrap_or_default();
                for (i, &u) in units.iter().enumerate() {
                    let v = it.make_string(&[u])?;
                    let mark = it.temps_mark();
                    keep(it, v)?;
                    let i = u32::try_from(i).expect("strings are shorter than 2^32");
                    let done = props::set_or_throw(it, to, PropKey::Index(i), v);
                    it.pop_temps(mark);
                    done?;
                }
                continue;
            }
            _ => {}
        }
        // Step 3a.i. Let from be ! ToObject(nextSource).
        let from = to_object(it, source)?;
        // Step 3a.ii. Let keys be ? from.[[OwnPropertyKeys]]().
        let keys = own_property_keys(it, from);
        props::keep_keys(it, &keys)?;
        // Step 3a.iii. For each element nextKey of keys.
        for key in keys {
            // Step 3a.iii.1. Let desc be ? from.[[GetOwnProperty]](nextKey).
            let desc = get_own_property(it, from, key);
            // Step 3a.iii.2. If desc is not undefined and
            // desc.[[Enumerable]] is true.
            if let Some((pv, _)) = desc.filter(|(_, a)| a.contains(Attrs::ENUMERABLE)) {
                // Step 3a.iii.2.a. Let propValue be ? Get(from, nextKey).
                let v = own_get(it, from, key, pv)?;
                let mark = it.temps_mark();
                keep(it, v)?;
                // Step 3a.iii.2.b. Perform ? Set(to, nextKey, propValue,
                // true).
                let done = props::set_or_throw(it, to, key, v);
                it.pop_temps(mark);
                done?;
            }
        }
    }
    // Step 4. Return to.
    Ok(to)
}

/// `Object.create(O, Properties)` (§20.1.2.2).
fn create(it: &mut Interp<'_, '_>, proto: Value, properties: Value) -> Completion {
    // Step 1. If O is not an Object and not null, throw a TypeError.
    if object_of(it, proto).is_none() && !proto.is_null() {
        return type_error(it, "Object.create's prototype must be an object or null");
    }
    // Step 2. Let obj be OrdinaryObjectCreate(O).
    let obj = props::new_object(it, proto)?;
    keep(it, obj)?;
    // Step 3. If Properties is not undefined, return
    // ? ObjectDefineProperties(obj, Properties).
    if !properties.is_undefined() {
        return define_properties(it, obj, properties);
    }
    // Step 4. Return obj.
    Ok(obj)
}

/// ObjectDefineProperties(`o`, `properties`) (§20.1.2.3.1).
fn define_properties(it: &mut Interp<'_, '_>, o: Value, properties: Value) -> Completion {
    // Step 1. Let props be ? ToObject(Properties).
    let props_obj = match properties.kind() {
        // A Number or Boolean wrapper has no own properties.
        Kind::Bool(_) | Kind::Int32(_) | Kind::Double(_) => return Ok(o),
        Kind::String(_) => {
            // A String wrapper's enumerable own properties are one-unit
            // strings, which ToPropertyDescriptor rejects.
            if it.text(properties).is_some_and(|u| u.is_empty()) {
                return Ok(o);
            }
            return type_error(it, "a property descriptor must be an object");
        }
        _ => to_object(it, properties)?,
    };
    // Step 2. Let keys be ? props.[[OwnPropertyKeys]]().
    let keys = own_property_keys(it, props_obj);
    props::keep_keys(it, &keys)?;
    // Step 3. Let descriptors be a new empty List.
    let mut descriptors: Vec<(PropKey, PropDesc)> = Vec::new();
    // Step 4. For each element nextKey of keys.
    for key in keys {
        // Step 4a. Let propDesc be ? props.[[GetOwnProperty]](nextKey).
        let enumerable = get_own_property(it, props_obj, key)
            .is_some_and(|(_, a)| a.contains(Attrs::ENUMERABLE));
        // Step 4b. If propDesc is not undefined and
        // propDesc.[[Enumerable]] is true.
        if enumerable {
            // Step 4b.i. Let descObj be ? Get(props, nextKey).
            let desc_obj = get(it, props_obj, key, props_obj)?;
            keep(it, desc_obj)?;
            // Step 4b.ii. Let desc be ? ToPropertyDescriptor(descObj).
            let desc = to_property_descriptor(it, desc_obj)?;
            // Step 4b.iii. Append the pair.
            descriptors.push((key, desc));
        }
    }
    // Step 5. For each pair: ? DefinePropertyOrThrow(O, P, desc).
    for (key, desc) in descriptors {
        define_or_throw(it, o, key, &desc)?;
    }
    // Step 6. Return O.
    Ok(o)
}

/// `Object.defineProperty(O, P, Attributes)` (§20.1.2.4).
fn define_property(it: &mut Interp<'_, '_>, o: Value, p: Value, attributes: Value) -> Completion {
    // Step 1. If O is not an Object, throw a TypeError.
    if object_of(it, o).is_none() {
        return type_error(it, "Object.defineProperty called on a non-object");
    }
    // Step 2. Let key be ? ToPropertyKey(P).
    let key = to_property_key(it, p)?;
    props::keep_keys(it, &[key])?;
    // Step 3. Let desc be ? ToPropertyDescriptor(Attributes).
    let desc = to_property_descriptor(it, attributes)?;
    // Step 4. Perform ? DefinePropertyOrThrow(O, key, desc).
    define_or_throw(it, o, key, &desc)?;
    // Step 5. Return O.
    Ok(o)
}

/// What EnumerableOwnProperties collects.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Collect {
    Keys,
    Values,
    Entries,
}

/// `Object.keys`, `Object.values` and `Object.entries` (§20.1.2.18,
/// §20.1.2.23, §20.1.2.5): EnumerableOwnProperties (§7.3.23) as an
/// array. The result array is made first and filled as it goes, so it
/// keeps what it holds reachable (no temporary per property).
fn enumerable_own(it: &mut Interp<'_, '_>, o: Value, kind: Collect) -> Completion {
    // Step 1. Let obj be ? ToObject(O).
    let obj = to_object(it, o)?;
    keep(it, obj)?;
    // Steps 1 and 3 for the elements first, in one pass over the store:
    // they are data properties, and nothing below runs script code until
    // the named keys, so they can't change meanwhile (each value stays
    // reachable through the object until it is appended).
    let nogc = it.s.nogc();
    let elems = crate::interp::cell_of::<Object>(nogc, obj, CellKind::Object)
        .map(|o| elements::entries(nogc, o))
        .unwrap_or_default();
    // EnumerableOwnProperties step 1. Let ownKeys be
    // ? O.[[OwnPropertyKeys]]() (the named ones; no script has run).
    let keys = own_property_keys(it, obj);
    // Step 2. Let results be a new empty List (here the array), with
    // room for every candidate so appending never regrows its store.
    let named = keys
        .iter()
        .filter(|k| matches!(k, PropKey::Name(_)))
        .count();
    let cap = u32::try_from(elems.len().saturating_add(named)).unwrap_or(u32::MAX);
    let out = it.new_array(cap)?;
    keep(it, out)?;
    let mut n = 0u32;
    for (i, v, attrs) in elems {
        if !attrs.contains(Attrs::ENUMERABLE) {
            continue;
        }
        let item = collect_item(it, PropKey::Index(i), v, kind)?;
        append(it, out, &mut n, item)?;
    }
    // Step 3. For each element key of ownKeys that is a String.
    for key in keys {
        if !matches!(key, PropKey::Name(_)) {
            continue;
        }
        // Step 3a.i. Let desc be ? O.[[GetOwnProperty]](key).
        let desc = get_own_property(it, obj, key);
        // Step 3a.ii. If desc is not undefined and desc.[[Enumerable]].
        let Some((pv, _)) = desc.filter(|(_, a)| a.contains(Attrs::ENUMERABLE)) else {
            continue;
        };
        // Step 3a.ii.2.a. Let value be ? Get(O, key) (not for keys).
        let v = if kind == Collect::Keys {
            Value::UNDEFINED
        } else {
            own_get(it, obj, key, pv)?
        };
        let mark = it.temps_mark();
        keep(it, v)?;
        let item = collect_item(it, key, v, kind)?;
        append(it, out, &mut n, item)?;
        it.pop_temps(mark);
    }
    Ok(out)
}

/// Get(`obj`, `key`) (§7.3.2) right after `obj.[[GetOwnProperty]](key)`
/// returned a descriptor with value `pv`, with no script run in between:
/// an own data property's value is the descriptor's (OrdinaryGet steps
/// 1-3), so the lookup isn't repeated. Accessors, and Object.prototype
/// (whose [[Get]] checks for built-ins that don't exist yet first), take
/// the full [[Get]].
fn own_get(it: &mut Interp<'_, '_>, obj: Value, key: PropKey, pv: PropertyValue) -> Completion {
    let op = it.intrinsics.object_prototype.get(it.s.nogc()).offset();
    match pv {
        PropertyValue::Data(v) if obj != Value::object(HeapRef(op)) => Ok(v),
        _ => get(it, obj, key, obj),
    }
}

/// What EnumerableOwnProperties appends for `key` with `value`: the key
/// (step 3a.ii.1), the value (3a.ii.2.b) or CreateArrayFromList(« key,
/// value ») (3a.ii.2.c). `value` must be reachable.
fn collect_item(it: &mut Interp<'_, '_>, key: PropKey, value: Value, kind: Collect) -> Completion {
    if kind == Collect::Values {
        return Ok(value);
    }
    let k = key_value(it, key)?;
    if kind == Collect::Keys {
        return Ok(k);
    }
    let mark = it.temps_mark();
    keep(it, k)?;
    let entry = create_array(it, &[k, value]);
    it.pop_temps(mark);
    entry
}

/// Appends `v` to the new array `out` at index `*n`, its length: in
/// place when its store has room (`out` is a fresh, extensible array
/// with a writable length whose elements were all appended, so that is
/// CreateDataPropertyOrThrow), else through the general path.
fn append(it: &mut Interp<'_, '_>, out: Value, n: &mut u32, v: Value) -> Result<(), Thrown> {
    let nogc = it.s.nogc();
    let in_place = crate::interp::cell_of::<Object>(nogc, out, CellKind::Object)
        .is_some_and(|a| elements::length(nogc, a) == *n && elements::append_in_place(nogc, a, v));
    if !in_place {
        create_data_property_or_throw(it, out, PropKey::Index(*n), v)?;
    }
    *n += 1;
    Ok(())
}

/// The keys of an object as an array of strings.
fn keys_array(it: &mut Interp<'_, '_>, keys: &[PropKey]) -> Completion {
    let out = it.new_array(u32::try_from(keys.len()).unwrap_or(u32::MAX))?;
    keep(it, out)?;
    let mut n = 0u32;
    for &k in keys {
        let v = key_value(it, k)?;
        append(it, out, &mut n, v)?;
    }
    Ok(out)
}

/// `Object.getOwnPropertyDescriptors(O)` (§20.1.2.9).
fn descriptors(it: &mut Interp<'_, '_>, o: Value) -> Completion {
    // Step 1. Let obj be ? ToObject(O).
    let obj = to_object(it, o)?;
    props::check_reflection(it, obj, None)?;
    // Step 2. Let ownKeys be ? obj.[[OwnPropertyKeys]]().
    let keys = own_property_keys(it, obj);
    // Step 3. Let descriptors be OrdinaryObjectCreate(%Object.prototype%).
    let proto = Value::object(HeapRef(
        it.intrinsics.object_prototype.get(it.s.nogc()).offset(),
    ));
    let out = props::new_object(it, proto)?;
    keep(it, out)?;
    // Step 4. For each element key of ownKeys.
    for key in keys {
        // Step 4a-b.
        let desc = get_own_property(it, obj, key);
        let mark = it.temps_mark();
        let d = from_property_descriptor(it, desc)?;
        // Step 4c. If descriptor is not undefined, perform
        // ! CreateDataPropertyOrThrow(descriptors, key, descriptor).
        if !d.is_undefined() {
            create_data_property_or_throw(it, out, key, d)?;
        }
        it.pop_temps(mark);
    }
    // Step 5. Return descriptors.
    Ok(out)
}

/// `Object.freeze(O)` and `Object.seal(O)` (§20.1.2.6, §20.1.2.20).
fn integrity(it: &mut Interp<'_, '_>, o: Value, freeze: bool) -> Completion {
    // Step 1. If O is not an Object, return O.
    if object_of(it, o).is_none() {
        return Ok(o);
    }
    // Step 2. Let status be ? SetIntegrityLevel(O, level).
    set_integrity_level(it, o, freeze)?;
    // Steps 3-4 (ordinary objects always succeed). Return O.
    Ok(o)
}

/// SetIntegrityLevel(`o`, sealed or frozen) (§7.3.15) for an ordinary
/// object: never fails.
fn set_integrity_level(it: &mut Interp<'_, '_>, o: Value, freeze: bool) -> Result<(), Thrown> {
    // Steps 3-4. Let status be ? O.[[PreventExtensions]]().
    props::prevent_extensions(it, o)?;
    // Step 5. Let keys be ? O.[[OwnPropertyKeys]]().
    let keys = own_property_keys(it, o);
    // Elements all at once (each gets the same attributes as below).
    let done = it.s.scope(|n| {
        let obj = n.root(
            crate::interp::cell_of::<Object>(n.nogc(), o, CellKind::Object).expect("an object"),
        );
        elements::set_integrity(n, obj, freeze)
    });
    done.map_err(|_| it.out_of_memory())?;
    // Steps 6-7.
    for key in keys {
        if matches!(key, PropKey::Index(_)) {
            continue;
        }
        let desc = if !freeze {
            // Step 6a. { [[Configurable]]: false }.
            PropDesc {
                configurable: Some(false),
                ..PropDesc::default()
            }
        } else {
            // Step 7b.i. Let currentDesc be ? O.[[GetOwnProperty]](k).
            match get_own_property(it, o, key) {
                None => continue,
                // Step 7b.ii.1. An accessor: { [[Configurable]]: false }.
                Some((PropertyValue::Accessor { .. }, _)) => PropDesc {
                    configurable: Some(false),
                    ..PropDesc::default()
                },
                // Step 7b.ii.2. { [[Configurable]]: false,
                // [[Writable]]: false }.
                Some((PropertyValue::Data(_), _)) => PropDesc {
                    configurable: Some(false),
                    writable: Some(false),
                    ..PropDesc::default()
                },
            }
        };
        // Step 6b.i / 7b.ii.3. Perform ? DefinePropertyOrThrow(O, k, desc).
        define_or_throw(it, o, key, &desc)?;
    }
    Ok(())
}

/// `Object.isFrozen(O)` and `Object.isSealed(O)` (§20.1.2.15,
/// §20.1.2.16): TestIntegrityLevel (§7.3.16).
fn test_integrity(it: &mut Interp<'_, '_>, o: Value, frozen: bool) -> Completion {
    // Step 1. If O is not an Object, return true.
    if object_of(it, o).is_none() {
        return Ok(Value::TRUE);
    }
    // TestIntegrityLevel steps 1-3. If O is extensible, return false.
    if props::is_extensible(it, o) {
        return Ok(Value::FALSE);
    }
    // Steps 4-5 for the elements, in one pass over the store.
    let nogc = it.s.nogc();
    let obj = crate::interp::cell_of::<Object>(nogc, o, CellKind::Object).expect("an object");
    for (_, _, attrs) in elements::entries(nogc, obj) {
        if attrs.contains(Attrs::CONFIGURABLE) || (frozen && attrs.contains(Attrs::WRITABLE)) {
            return Ok(Value::FALSE);
        }
    }
    // Step 4. Let keys be ? O.[[OwnPropertyKeys]]().
    // Step 5. For each element k of keys (the named ones).
    for key in own_property_keys(it, o) {
        if matches!(key, PropKey::Index(_)) {
            continue;
        }
        // Step 5a. Let currentDesc be ? O.[[GetOwnProperty]](k).
        if let Some((pv, attrs)) = get_own_property(it, o, key) {
            // Step 5b.i. If currentDesc.[[Configurable]] is true, return
            // false.
            if attrs.contains(Attrs::CONFIGURABLE) {
                return Ok(Value::FALSE);
            }
            // Step 5b.ii. Frozen: a writable data property means false.
            if frozen && matches!(pv, PropertyValue::Data(_)) && attrs.contains(Attrs::WRITABLE) {
                return Ok(Value::FALSE);
            }
        }
    }
    // Step 6. Return true.
    Ok(Value::TRUE)
}

/// `Object.setPrototypeOf(O, proto)` (§20.1.2.22).
fn set_prototype_of(it: &mut Interp<'_, '_>, o: Value, proto: Value) -> Completion {
    // Step 1. Set O to ? RequireObjectCoercible(O).
    if o.is_undefined() || o.is_null() {
        return type_error(it, "Object.setPrototypeOf called on undefined or null");
    }
    // Step 2. If proto is not an Object and not null, throw a TypeError.
    if object_of(it, proto).is_none() && !proto.is_null() {
        return type_error(it, "a prototype must be an object or null");
    }
    // Step 3. If O is not an Object, return O.
    if object_of(it, o).is_none() {
        return Ok(o);
    }
    // Step 4. Let status be ? O.[[SetPrototypeOf]](proto).
    // Step 5. If status is false, throw a TypeError.
    if !props::set_prototype_of(it, o, proto)? {
        return type_error(it, "the prototype can't be set");
    }
    // Step 6. Return O.
    Ok(o)
}

/// `Object.prototype.isPrototypeOf(V)` (§20.1.3.3).
fn is_prototype_of(it: &mut Interp<'_, '_>, this: Value, v: Value) -> Completion {
    // Step 1. If V is not an Object, return false.
    if object_of(it, v).is_none() {
        return Ok(Value::FALSE);
    }
    // Step 2. Let O be ? ToObject(this value).
    let o = to_object(it, this)?;
    // Step 3. Repeat: V = ? V.[[GetPrototypeOf]](); null is false; O is
    // true.
    let mut cur = props::prototype_value(it, v);
    while !cur.is_null() {
        if cur == o {
            return Ok(Value::TRUE);
        }
        cur = props::prototype_value(it, cur);
    }
    Ok(Value::FALSE)
}

/// `Object.prototype.toString()` (§20.1.3.6).
fn to_string(it: &mut Interp<'_, '_>, this: Value) -> Completion {
    let nogc = it.s.nogc();
    // Steps 1-2. Undefined and null.
    let tag = match this.kind() {
        Kind::Undefined => "Undefined",
        Kind::Null => "Null",
        // Steps 3-14 for primitives: ToObject makes a wrapper whose
        // builtinTag this is. Boolean, Number and String prototypes
        // don't exist yet (1.13d, 1.13e), so their wrappers' chain is
        // Object.prototype's (walked below); a Symbol wrapper's starts at
        // Symbol.prototype.
        Kind::Other(ferrojs_value::OtherKind::Symbol, _) => "Object",
        Kind::Bool(_) => "Boolean",
        Kind::Int32(_) | Kind::Double(_) => "Number",
        Kind::String(_) => "String",
        Kind::Object(_) => match crate::interp::cell_of::<Object>(nogc, this, CellKind::Object) {
            // Step 4. IsArray(O).
            Some(o) if elements::is_array(nogc, o) => "Array",
            // Step 6. [[ParameterMap]].
            Some(o) if crate::object::is_arguments(nogc, o) => "Arguments",
            // Step 7. [[Call]].
            Some(_) if props::is_callable(it, this) => "Function",
            // Step 8. [[ErrorData]].
            Some(o) if crate::object::has_error_data(nogc, o) => "Error",
            // Steps 9-11. [[BooleanData]], [[NumberData]], [[StringData]].
            Some(o) => match crate::object::wrapped_value(nogc, o).map(|v| v.kind()) {
                Some(Kind::Bool(_)) => "Boolean",
                Some(Kind::Int32(_) | Kind::Double(_)) => "Number",
                Some(Kind::String(_)) => "String",
                _ => "Object",
            },
            // Step 14. "Object" (Date and RegExp objects don't
            // exist yet).
            None => "Object",
        },
        _ => return it.fail(),
    };
    // Step 15. Let tag be ? Get(O, @@toStringTag).
    let key = super::symbol::well_known(it, super::WellKnown::ToStringTag);
    let key = PropKey::Symbol(
        crate::symbol::of_value(it.s.nogc(), key)
            .expect("a symbol")
            .offset(),
    );
    let found = if props::object_of(it, this).is_some() {
        get(it, this, key, this)?
    } else if !this.is_undefined() && !this.is_null() {
        // A wrapper's chain: Symbol.prototype for a symbol, else (until
        // the other prototypes exist) Object.prototype. A getter would
        // see the wrapper object as `this`: a clean failure.
        let nogc = it.s.nogc();
        let proto = match (crate::symbol::of_value(nogc, this), &it.intrinsics.symbols) {
            (Some(_), Some(sym)) => sym.prototype.get(nogc).offset(),
            _ => it.intrinsics.object_prototype.get(nogc).offset(),
        };
        let proto = Value::object(HeapRef(proto));
        // Get up the chain from Symbol.prototype.
        let mut cur = proto;
        loop {
            match props::get_own_property(it, cur, key) {
                Some((PropertyValue::Data(v), _)) => break v,
                // A getter would see the wrapper object as `this`.
                Some(_) => return it.fail(),
                None => {
                    cur = props::prototype_value(it, cur);
                    if cur.is_null() {
                        break Value::UNDEFINED;
                    }
                }
            }
        }
    } else {
        Value::UNDEFINED
    };
    // Step 16. If tag is not a String, set tag to builtinTag.
    let mut units: Vec<u16> = "[object ".encode_utf16().collect();
    match it.units(found) {
        Some(t) => units.extend(t),
        None => units.extend(tag.encode_utf16()),
    }
    // Step 17. Return "[object ", tag, and "]".
    units.push(u16::from(b']'));
    it.make_string(&units)
}
