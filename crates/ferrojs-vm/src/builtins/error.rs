//! `Error` and the NativeError constructors (ECMA-262 §20.5), and
//! `Error.prototype.toString`.

use ferrojs_bytecode::{Completion, Thrown};
use ferrojs_value::{HeapRef, Value};

use super::props::{self, PropKey};
use super::{atom_of, checked_len, new_error_object, to_string_units, ErrorType};
use crate::interp::{cell_of, Interp};
use crate::{CellKind, Object};

/// `Error(message, options)` (§20.5.1.1) and `NativeError(message,
/// options)` (§20.5.6.1.1), called or constructed.
///
/// O is allocated after ToString(message) and InstallErrorCause's reads
/// instead of before: no script code can reach O before it is returned,
/// so the difference can't be observed (the prototype is read first, as
/// in the spec, and kept reachable meanwhile).
pub(super) fn construct(
    it: &mut Interp<'_, '_>,
    ty: ErrorType,
    args: &[Value],
    new_target: Value,
) -> Completion {
    let intr = it.intrinsics;
    let nogc = it.s.nogc();
    let own = &intr.errors[ty as usize];
    // Step 1. If NewTarget is undefined, let newTarget be the active
    // function object; else let newTarget be NewTarget.
    let new_target = if new_target.is_undefined() {
        Value::object(HeapRef(own.constructor.get(nogc).offset()))
    } else {
        new_target
    };
    // Step 2. OrdinaryCreateFromConstructor(newTarget,
    // "%NativeError.prototype%", « [[ErrorData]] »): the prototype now,
    // the object below.
    let default = own.prototype.get(nogc).offset();
    let proto = prototype_from_constructor(it, new_target, default)?;
    props::keep(it, Value::object(HeapRef(proto)))?;
    // Step 3. If message is not undefined, let msg be ? ToString(message)
    // (the property is defined with O below).
    let message = args.first().copied().unwrap_or(Value::UNDEFINED);
    let msg = if message.is_undefined() {
        None
    } else {
        let units = to_string_units(it, message)?;
        Some(checked_len(it, units)?)
    };
    // Step 4. InstallErrorCause(O, options) (§20.5.8.1): if options is an
    // Object and ? HasProperty(options, "cause"), the value of
    // ? Get(options, "cause").
    let options = args.get(1).copied().unwrap_or(Value::UNDEFINED);
    let cause = if cell_of::<Object>(it.s.nogc(), options, CellKind::Object).is_some() {
        let key = PropKey::Name(atom_of(it, &intr.cause));
        if props::has_property(it, options, key) {
            let c = props::get(it, options, key, options)?;
            props::keep(it, c)?;
            Some(c)
        } else {
            None
        }
    } else {
        None
    };
    // Steps 2-4: O with its message and cause
    // (CreateNonEnumerableDataPropertyOrThrow can't fail on a new
    // object). Step 5. Return O.
    new_error_object(it, proto, msg.as_deref(), cause).map_err(|()| it.out_of_memory())
}

/// GetPrototypeFromConstructor(`f`, the intrinsic at `default`)
/// (§10.1.14): `f.prototype` if it is an object, else the default. `f`
/// is a function object (the callee of `new`, or the active function).
pub(super) fn prototype_from_constructor(
    it: &mut Interp<'_, '_>,
    f: Value,
    default: u32,
) -> Result<u32, Thrown> {
    // Step 1 (the default is an intrinsic of this realm). Step 2.
    let key = PropKey::Name(atom_of(it, &it.intrinsics.prototype));
    let proto = props::get(it, f, key, f)?;
    // Step 3. If proto is not an Object, the realm's intrinsic (there is
    // one realm).
    let nogc = it.s.nogc();
    Ok(cell_of::<Object>(nogc, proto, CellKind::Object).map_or(default, |p| p.offset()))
}

/// `Error.prototype.toString()` (§20.5.3.4).
pub(super) fn to_string(it: &mut Interp<'_, '_>, this: Value) -> Completion {
    let units = message_units(it, this)?;
    it.make_string(&units)
}

/// The steps of `Error.prototype.toString` with `this` = `o`, as code
/// units.
fn message_units(it: &mut Interp<'_, '_>, o: Value) -> Result<Vec<u16>, Thrown> {
    // Step 1. Let O be the this value.
    // Step 2. If O is not an Object, throw a TypeError.
    if cell_of::<Object>(it.s.nogc(), o, CellKind::Object).is_none() {
        return Err(it.throw_error(
            ErrorType::Type,
            "Error.prototype.toString called on a value that is not an object",
        ));
    }
    let intr = it.intrinsics;
    // Step 3. Let name be ? Get(O, "name").
    let key = PropKey::Name(atom_of(it, &intr.name));
    let name = props::get(it, o, key, o)?;
    props::keep(it, name)?;
    // Step 4. If name is undefined, "Error"; else ? ToString(name).
    let name: Vec<u16> = if name.is_undefined() {
        "Error".encode_utf16().collect()
    } else {
        super::to_string_units(it, name)?
    };
    // Step 5. Let msg be ? Get(O, "message").
    let key = PropKey::Name(atom_of(it, &intr.message));
    let msg = props::get(it, o, key, o)?;
    props::keep(it, msg)?;
    // Step 6. If msg is undefined, the empty String; else ? ToString(msg).
    let msg = if msg.is_undefined() {
        Vec::new()
    } else {
        super::to_string_units(it, msg)?
    };
    // Step 7. If name is the empty String, return msg.
    if name.is_empty() {
        return Ok(msg);
    }
    // Step 8. If msg is the empty String, return name.
    if msg.is_empty() {
        return Ok(name);
    }
    // Step 9. name, ": ", msg.
    let mut out = name;
    if out.len().saturating_add(2).saturating_add(msg.len()) > crate::interp::MAX_STRING_UNITS {
        return it.fail();
    }
    out.extend(": ".encode_utf16());
    out.extend(msg);
    Ok(out)
}
