//! Primitive wrappers and conversions (task 1.13d, D-074, D-075):
//! ToObject's wrapper objects, `Boolean` (ECMA-262 §20.3), `Number`
//! (§21.1), the global `parseInt`, `parseFloat`, `isNaN`, `isFinite`
//! (§19.2) and value properties (§19.1), and `String.prototype`'s
//! `toString` / `valueOf` with `new String` (§22.1). The rest of
//! `String.prototype` is 1.13e.

use ferrojs_bytecode::number;
use ferrojs_bytecode::{Completion, Thrown};
use ferrojs_core::gc::{Global, Scope};
use ferrojs_value::{HeapRef, Kind, Value};

use super::error::prototype_from_constructor;
use super::number_format;
use super::props::{self, keep, type_error, Hint};
use super::{define_value, new_builtin, value_of, Builtin, ErrorType, METHOD};
use crate::interp::{cell_of, rooted, Interp, Intrinsics};
use crate::shape::Attrs;
use crate::{elements, object, CellKind, Object, RootedValue, Tables};

/// The constructors and prototypes of the primitive types.
pub(crate) struct PrimitiveIntrinsics {
    pub(crate) boolean: Global<Object>,
    pub(crate) boolean_prototype: Global<Object>,
    pub(crate) number: Global<Object>,
    pub(crate) number_prototype: Global<Object>,
    pub(crate) string: Global<Object>,
    pub(crate) string_prototype: Global<Object>,
    /// `parseInt`, `parseFloat`, `isNaN`, `isFinite`: installed as
    /// globals (the first two are also `Number`'s).
    globals: Vec<(&'static str, Global<Object>)>,
}

/// A new wrapper object for primitive `v` with prototype `proto` (a
/// String one gets its index properties and `length`, StringCreate
/// §10.4.3.4). `v` must be reachable.
fn new_wrapper(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
    proto: u32,
    v: Value,
    units: Option<&[u16]>,
) -> Result<Value, ()> {
    s.scope(|n| {
        let p = n.root(n.nogc().handle::<Object>(proto).ok_or(())?);
        let v = rooted(n, v).ok_or(())?;
        let o = object::new_wrapper_object(n, tables, p, v)
            .map_err(|_| ())?
            .bind(n.nogc());
        let o = n.root(o);
        if let Some(units) = units {
            elements::init_string_elements(n, tables, o, units).map_err(|_| ())?;
            let len = n.root(intr.length.get(n.nogc()));
            let l = Value::number(units.len() as f64);
            // length: not writable, enumerable or configurable.
            if object::define(n, o, len, RootedValue::Primitive(l), Attrs(0)) != Ok(true) {
                return Err(());
            }
        }
        Ok(Value::object(HeapRef(o.get(n.nogc()).offset())))
    })
}

/// ToObject (§7.1.18): an object is itself, `undefined` and `null` are a
/// TypeError, other primitives get a new wrapper object.
pub(crate) fn to_object(it: &mut Interp<'_, '_>, v: Value) -> Completion {
    let nogc = it.s.nogc();
    let intr = it.intrinsics;
    let proto = match v.kind() {
        Kind::Undefined | Kind::Null | Kind::Uninitialized => {
            return Err(it.error(ferrojs_bytecode::ErrorKind::NullishBase))
        }
        Kind::Object(_) => return Ok(v),
        Kind::Bool(_) => primitive_intrinsics(intr)
            .boolean_prototype
            .get(nogc)
            .offset(),
        Kind::Int32(_) | Kind::Double(_) => primitive_intrinsics(intr)
            .number_prototype
            .get(nogc)
            .offset(),
        Kind::String(_) => primitive_intrinsics(intr)
            .string_prototype
            .get(nogc)
            .offset(),
        Kind::Other(..) => match &intr.symbols {
            Some(sym) if crate::symbol::of_value(nogc, v).is_some() => {
                sym.prototype.get(nogc).offset()
            }
            _ => return it.fail(),
        },
    };
    wrap(it, v, proto)
}

/// A new wrapper for primitive `v` (reachable) with prototype `proto`.
fn wrap(it: &mut Interp<'_, '_>, v: Value, proto: u32) -> Completion {
    let units = if v.is_string() {
        match it.units(v) {
            Some(u) => Some(u),
            None => return it.fail(),
        }
    } else {
        None
    };
    let tables = &mut *it.tables;
    let intr = it.intrinsics;
    match new_wrapper(it.s, tables, intr, proto, v, units.as_deref()) {
        Ok(o) => Ok(o),
        Err(()) => Err(it.out_of_memory()),
    }
}

/// The primitive intrinsics (made with the others).
pub(crate) fn primitive_intrinsics(intr: &Intrinsics) -> &PrimitiveIntrinsics {
    intr.primitives.as_ref().expect("made with the intrinsics")
}

/// The primitive in wrapper object `v`, if it is one.
pub(crate) fn wrapped(it: &Interp<'_, '_>, v: Value) -> Option<Value> {
    let nogc = it.s.nogc();
    cell_of::<Object>(nogc, v, CellKind::Object).and_then(|o| object::wrapped_value(nogc, o))
}

/// ToNumber (§7.1.4).
pub(crate) fn to_number(it: &mut Interp<'_, '_>, v: Value) -> Result<f64, Thrown> {
    // Steps 1-6 for primitives; step 7-8: objects through ToPrimitive.
    let v = props::to_primitive(it, v, Hint::Number)?;
    if crate::symbol::of_value(it.s.nogc(), v).is_some() {
        return type_error(it, "cannot convert a symbol to a number");
    }
    match it.number_of(v) {
        Some(x) => Ok(x),
        None => it.fail(),
    }
}

/// ToIntegerOrInfinity (§7.1.5).
pub(crate) fn to_integer_or_infinity(it: &mut Interp<'_, '_>, v: Value) -> Result<f64, Thrown> {
    let x = to_number(it, v)?;
    Ok(if x.is_nan() { 0.0 } else { x.trunc() + 0.0 })
}

/// Makes the primitive constructors, prototypes and global functions.
pub(crate) fn make_intrinsics(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
) -> Result<PrimitiveIntrinsics, ()> {
    let op = intr.object_prototype.get(s.nogc()).offset();
    // Boolean.prototype is a Boolean object whose value is false
    // (§20.3.3), Number.prototype a Number object for +0 (§21.1.3),
    // String.prototype a String object for "" (§22.1.3).
    // Each made into a Global at once: the next allocation could
    // collect it otherwise.
    let global_of = |s: &mut Scope<'_>, v: Value| {
        let Kind::Object(HeapRef(r)) = v.kind() else {
            unreachable!("a wrapper object")
        };
        let o = s.nogc().handle::<Object>(r).expect("just made");
        s.nogc().global(o)
    };
    let bp = new_wrapper(s, tables, intr, op, Value::FALSE, None)?;
    let boolean_prototype = global_of(s, bp);
    let np = new_wrapper(s, tables, intr, op, Value::from_i32(0), None)?;
    let number_prototype = global_of(s, np);
    // The empty atom lives as long as the engine.
    let empty = crate::string::atom(s, tables, "")
        .map_err(|_| ())?
        .bind(s.nogc());
    let ev = Value::string(HeapRef(empty.offset()));
    let sp = new_wrapper(s, tables, intr, op, ev, Some(&[]))?;
    let string_prototype = global_of(s, sp);
    let boolean = new_builtin(s, tables, intr, Builtin::Boolean, "Boolean", 1, None)?;
    let number = new_builtin(s, tables, intr, Builtin::Number, "Number", 1, None)?;
    let string = new_builtin(s, tables, intr, Builtin::String, "String", 1, None)?;
    for (ctor, proto) in [
        (&boolean, &boolean_prototype),
        (&number, &number_prototype),
        (&string, &string_prototype),
    ] {
        let (cv, pv) = (value_of(ctor, s), value_of(proto, s));
        define_value(s, tables, ctor, "prototype", pv, Attrs(0))?;
        define_value(s, tables, proto, "constructor", cv, METHOD)?;
    }
    let methods: [(&Global<Object>, Builtin, &str, u32); 10] = [
        (
            &boolean_prototype,
            Builtin::BooleanProtoToString,
            "toString",
            0,
        ),
        (
            &boolean_prototype,
            Builtin::BooleanProtoValueOf,
            "valueOf",
            0,
        ),
        (
            &number_prototype,
            Builtin::NumberProtoToExponential,
            "toExponential",
            1,
        ),
        (&number_prototype, Builtin::NumberProtoToFixed, "toFixed", 1),
        (
            &number_prototype,
            Builtin::NumberProtoToLocaleString,
            "toLocaleString",
            0,
        ),
        (
            &number_prototype,
            Builtin::NumberProtoToPrecision,
            "toPrecision",
            1,
        ),
        (
            &number_prototype,
            Builtin::NumberProtoToString,
            "toString",
            1,
        ),
        (&number_prototype, Builtin::NumberProtoValueOf, "valueOf", 0),
        (
            &string_prototype,
            Builtin::StringProtoToString,
            "toString",
            0,
        ),
        (&string_prototype, Builtin::StringProtoValueOf, "valueOf", 0),
    ];
    for (o, b, name, length) in methods {
        let f = new_builtin(s, tables, intr, b, name, length, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, o, name, fv, METHOD)?;
    }
    for (b, name) in [
        (Builtin::NumberIsFinite, "isFinite"),
        (Builtin::NumberIsInteger, "isInteger"),
        (Builtin::NumberIsNaN, "isNaN"),
        (Builtin::NumberIsSafeInteger, "isSafeInteger"),
    ] {
        let f = new_builtin(s, tables, intr, b, name, 1, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, &number, name, fv, METHOD)?;
    }
    // Number's value properties: not writable, enumerable or
    // configurable (§21.1.2).
    for (name, x) in [
        ("EPSILON", f64::EPSILON),
        ("MAX_SAFE_INTEGER", 9007199254740991.0),
        ("MAX_VALUE", f64::MAX),
        ("MIN_SAFE_INTEGER", -9007199254740991.0),
        ("MIN_VALUE", f64::from_bits(1)),
        ("NaN", f64::NAN),
        ("NEGATIVE_INFINITY", f64::NEG_INFINITY),
        ("POSITIVE_INFINITY", f64::INFINITY),
    ] {
        define_value(s, tables, &number, name, Value::number(x), Attrs(0))?;
    }
    super::string_methods::install(s, tables, intr, &string, &string_prototype)?;
    let mut globals = Vec::new();
    for (b, name, length) in [
        (Builtin::ParseFloat, "parseFloat", 1),
        (Builtin::ParseInt, "parseInt", 2),
        (Builtin::GlobalIsNaN, "isNaN", 1),
        (Builtin::GlobalIsFinite, "isFinite", 1),
    ] {
        let f = new_builtin(s, tables, intr, b, name, length, None)?;
        if matches!(b, Builtin::ParseFloat | Builtin::ParseInt) {
            // Number.parseFloat and Number.parseInt are the same
            // functions (§21.1.2.12, §21.1.2.13).
            let fv = value_of(&f, s);
            define_value(s, tables, &number, name, fv, METHOD)?;
        }
        globals.push((name, f));
    }
    Ok(PrimitiveIntrinsics {
        boolean,
        boolean_prototype,
        number,
        number_prototype,
        string,
        string_prototype,
        globals,
    })
}

/// Installs `Boolean`, `Number`, `String`, the global functions and the
/// global value properties (§19.1) on `global`.
pub(crate) fn install_globals(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
    global: &Global<Object>,
) -> Result<(), ()> {
    let p = primitive_intrinsics(intr);
    for (name, f) in [
        ("Boolean", &p.boolean),
        ("Number", &p.number),
        ("String", &p.string),
    ] {
        let v = value_of(f, s);
        define_value(s, tables, global, name, v, METHOD)?;
    }
    for (name, f) in &p.globals {
        let v = value_of(f, s);
        define_value(s, tables, global, name, v, METHOD)?;
    }
    // globalThis: writable, configurable, not enumerable (§19.1.1).
    let g = value_of(global, s);
    define_value(s, tables, global, "globalThis", g, METHOD)?;
    // Infinity, NaN, undefined: not writable, enumerable or configurable.
    for (name, v) in [
        ("Infinity", Value::number(f64::INFINITY)),
        ("NaN", Value::number(f64::NAN)),
        ("undefined", Value::UNDEFINED),
    ] {
        define_value(s, tables, global, name, v, Attrs(0))?;
    }
    Ok(())
}

/// Runs one of this module's built-ins.
pub(super) fn call(
    it: &mut Interp<'_, '_>,
    b: Builtin,
    this: Value,
    args: &[Value],
    new_target: Value,
) -> Completion {
    let arg = |i: usize| args.get(i).copied().unwrap_or(Value::UNDEFINED);
    match b {
        Builtin::Boolean => {
            // Step 1. Let b be ToBoolean(value).
            let v = Value::from_bool(props::to_boolean(it, arg(0)));
            // Step 2. If NewTarget is undefined, return b.
            if new_target.is_undefined() {
                return Ok(v);
            }
            // Steps 3-5. A Boolean object from NewTarget.
            let default = primitive_intrinsics(it.intrinsics)
                .boolean_prototype
                .get(it.s.nogc())
                .offset();
            let proto = prototype_from_constructor(it, new_target, default)?;
            wrap(it, v, proto)
        }
        Builtin::BooleanProtoToString => {
            let b = this_boolean_value(it, this)?;
            let text: Vec<u16> = if b { "true" } else { "false" }.encode_utf16().collect();
            it.make_string(&text)
        }
        Builtin::BooleanProtoValueOf => this_boolean_value(it, this).map(Value::from_bool),
        Builtin::Number => {
            // Steps 1-2. ToNumeric(value), or +0 with no argument.
            let n = if args.is_empty() {
                0.0
            } else {
                to_number(it, arg(0))?
            };
            let v = Value::number(n);
            // Step 3. If NewTarget is undefined, return n.
            if new_target.is_undefined() {
                return Ok(v);
            }
            // Steps 4-6.
            let default = primitive_intrinsics(it.intrinsics)
                .number_prototype
                .get(it.s.nogc())
                .offset();
            let proto = prototype_from_constructor(it, new_target, default)?;
            wrap(it, v, proto)
        }
        Builtin::NumberIsFinite => Ok(Value::from_bool(
            arg(0).as_number().is_some_and(f64::is_finite),
        )),
        Builtin::NumberIsInteger => Ok(Value::from_bool(
            arg(0).as_number().is_some_and(is_integral),
        )),
        Builtin::NumberIsNaN => Ok(Value::from_bool(
            arg(0).as_number().is_some_and(f64::is_nan),
        )),
        Builtin::NumberIsSafeInteger => {
            Ok(Value::from_bool(arg(0).as_number().is_some_and(|x| {
                is_integral(x) && x.abs() <= 9007199254740991.0
            })))
        }
        Builtin::GlobalIsNaN => {
            // Step 1. Let num be ? ToNumber(number).
            let x = to_number(it, arg(0))?;
            Ok(Value::from_bool(x.is_nan()))
        }
        Builtin::GlobalIsFinite => {
            let x = to_number(it, arg(0))?;
            Ok(Value::from_bool(x.is_finite()))
        }
        Builtin::ParseFloat => {
            // Step 1. Let inputString be ? ToString(string).
            let units = props::to_string(it, arg(0))?;
            Ok(Value::number(parse_float(&units)))
        }
        Builtin::ParseInt => {
            // Steps 1-2. ? ToString(string), then trim.
            let units = props::to_string(it, arg(0))?;
            // Step 6. Let R be ℝ(? ToInt32(radix)).
            let r = number::to_int32(to_number(it, arg(1))?);
            Ok(Value::number(parse_int(&units, r)))
        }
        Builtin::NumberProtoValueOf => this_number_value(it, this).map(Value::number),
        Builtin::NumberProtoToString => {
            let x = this_number_value(it, this)?;
            number_to_string(it, x, arg(0))
        }
        Builtin::NumberProtoToLocaleString => {
            let x = this_number_value(it, this)?;
            number_to_string(it, x, Value::UNDEFINED)
        }
        Builtin::NumberProtoToFixed => {
            // Step 1. Let x be ? ThisNumberValue(this value).
            let x = this_number_value(it, this)?;
            // Step 2. Let f be ? ToIntegerOrInfinity(fractionDigits).
            let f = to_integer_or_infinity(it, arg(0))?;
            // Steps 3-4. f finite and in 0..=100, else a RangeError.
            if !(0.0..=100.0).contains(&f) {
                return range_error(it, "toFixed() digits must be between 0 and 100");
            }
            // Step 5. If x is not finite, return Number::toString(x).
            // Step 7-8 (part). If x >= 10^21, ToString(x).
            if !x.is_finite() || x.abs() >= 1e21 {
                return string_of(it, x);
            }
            text(it, &number_format::to_fixed(x, f as usize))
        }
        Builtin::NumberProtoToExponential => {
            let x = this_number_value(it, this)?;
            let fd = arg(0);
            // Step 2. Let f be ? ToIntegerOrInfinity(fractionDigits).
            let f = to_integer_or_infinity(it, fd)?;
            // Step 4. If x is not finite, return Number::toString(x).
            if !x.is_finite() {
                return string_of(it, x);
            }
            // Step 5. f in 0..=100, else a RangeError.
            if !(0.0..=100.0).contains(&f) {
                return range_error(it, "toExponential() digits must be between 0 and 100");
            }
            let fd = (!fd.is_undefined()).then_some(f as usize);
            text(it, &number_format::to_exponential(x, fd))
        }
        Builtin::NumberProtoToPrecision => {
            let x = this_number_value(it, this)?;
            // Step 2. If precision is undefined, return ! ToString(x).
            if arg(0).is_undefined() {
                return string_of(it, x);
            }
            // Step 3. Let p be ? ToIntegerOrInfinity(precision).
            let p = to_integer_or_infinity(it, arg(0))?;
            // Step 4. If x is not finite, return Number::toString(x).
            if !x.is_finite() {
                return string_of(it, x);
            }
            // Step 5. p in 1..=100, else a RangeError.
            if !(1.0..=100.0).contains(&p) {
                return range_error(it, "toPrecision() argument must be between 1 and 100");
            }
            text(it, &number_format::to_precision(x, p as usize))
        }
        Builtin::StringProtoToString | Builtin::StringProtoValueOf => {
            // Return ? ThisStringValue(this value) (§22.1.3.32.1).
            if this.is_string() {
                return Ok(this);
            }
            match wrapped(it, this) {
                Some(v) if v.is_string() => Ok(v),
                _ => type_error(it, "String.prototype method called on a non-string"),
            }
        }
        _ => unreachable!("not a primitive built-in"),
    }
}

/// `new String(value)` (§22.1.1.1 steps 4-5): StringCreate(s,
/// GetPrototypeFromConstructor(NewTarget, %String.prototype%)). `s`
/// must be reachable.
pub(crate) fn new_string_object(
    it: &mut Interp<'_, '_>,
    s: Value,
    new_target: Value,
) -> Completion {
    let default = primitive_intrinsics(it.intrinsics)
        .string_prototype
        .get(it.s.nogc())
        .offset();
    let proto = prototype_from_constructor(it, new_target, default)?;
    keep(it, Value::object(HeapRef(proto)))?;
    wrap(it, s, proto)
}

fn is_integral(x: f64) -> bool {
    x.is_finite() && x.trunc() == x
}

fn range_error<T>(it: &mut Interp<'_, '_>, message: &str) -> Result<T, Thrown> {
    Err(it.throw_error(ErrorType::Range, message))
}

fn text(it: &mut Interp<'_, '_>, s: &str) -> Completion {
    let units: Vec<u16> = s.encode_utf16().collect();
    it.make_string(&units)
}

/// Number::toString(x, 10).
fn string_of(it: &mut Interp<'_, '_>, x: f64) -> Completion {
    text(it, &number::to_js_string(x))
}

/// `Number.prototype.toString(radix)` steps 2-7 (§21.1.3.6).
fn number_to_string(it: &mut Interp<'_, '_>, x: f64, radix: Value) -> Completion {
    // Steps 2-3. radixMV: 10 if undefined, else ? ToIntegerOrInfinity.
    let r = if radix.is_undefined() {
        10.0
    } else {
        to_integer_or_infinity(it, radix)?
    };
    // Step 4. Outside 2..=36: a RangeError.
    if !(2.0..=36.0).contains(&r) {
        return range_error(it, "toString() radix must be between 2 and 36");
    }
    // Step 5-6. Number::toString(x, radixMV).
    if r == 10.0 || !x.is_finite() {
        return string_of(it, x);
    }
    text(it, &number_format::to_radix(x, r as u32))
}

/// ThisNumberValue (§21.1.3.7.1).
fn this_number_value(it: &mut Interp<'_, '_>, v: Value) -> Result<f64, Thrown> {
    if let Some(x) = v.as_number() {
        return Ok(x);
    }
    match wrapped(it, v).and_then(Value::as_number) {
        Some(x) => Ok(x),
        None => type_error(it, "Number.prototype method called on a non-number"),
    }
}

/// ThisBooleanValue (§20.3.3.3.1).
fn this_boolean_value(it: &mut Interp<'_, '_>, v: Value) -> Result<bool, Thrown> {
    let b = match v.kind() {
        Kind::Bool(b) => Some(b),
        _ => wrapped(it, v).and_then(|w| match w.kind() {
            Kind::Bool(b) => Some(b),
            _ => None,
        }),
    };
    match b {
        Some(b) => Ok(b),
        None => type_error(it, "Boolean.prototype method called on a non-boolean"),
    }
}

/// Whether `u` is WhiteSpace or a LineTerminator (what TrimString and
/// StringToNumber trim).
fn is_space(u: u16) -> bool {
    char::from_u32(u32::from(u)).is_some_and(number::is_js_whitespace)
}

/// `parseFloat` steps 2-5 (§19.2.4) on the string's code units.
fn parse_float(units: &[u16]) -> f64 {
    // Step 2. Let trimmedString be ! TrimString(inputString, start).
    let start = units
        .iter()
        .position(|&u| !is_space(u))
        .unwrap_or(units.len());
    let t: String = units[start..]
        .iter()
        .map_while(|&u| char::from_u32(u32::from(u)).filter(char::is_ascii))
        .collect();
    let b = t.as_bytes();
    // Steps 3-4. The longest prefix that is a StrDecimalLiteral.
    let mut i = 0;
    let negative = matches!(b.first(), Some(b'-'));
    if matches!(b.first(), Some(b'+' | b'-')) {
        i = 1;
    }
    if t[i..].starts_with("Infinity") {
        return if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let digits = |mut j: usize| {
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        j
    };
    let int_end = digits(i);
    let mut end = int_end;
    let mut any = int_end > i;
    if end < b.len() && b[end] == b'.' {
        let frac_end = digits(end + 1);
        any |= frac_end > end + 1;
        end = frac_end;
    }
    if !any {
        // Step 4. No prefix: NaN.
        return f64::NAN;
    }
    if end < b.len() && (b[end] == b'e' || b[end] == b'E') {
        let mut j = end + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let exp_end = digits(j);
        if exp_end > j {
            end = exp_end;
        }
    }
    // Step 5. Its MV (correctly rounded; "-0" stays -0).
    let text = &t[..end];
    let text = text.strip_suffix('.').unwrap_or(text);
    text.parse::<f64>().unwrap_or(f64::NAN)
}

/// `parseInt` steps 2-16 (§19.2.5) on the string's code units, with
/// radix `r` (already ToInt32).
fn parse_int(units: &[u16], r: i32) -> f64 {
    // Step 2. Let S be ! TrimString(inputString, start).
    let start = units
        .iter()
        .position(|&u| !is_space(u))
        .unwrap_or(units.len());
    let mut s = &units[start..];
    // Steps 3-5. The sign.
    let mut sign = 1.0;
    if let Some(&c) = s.first() {
        if c == u16::from(b'-') {
            sign = -1.0;
        }
        if c == u16::from(b'-') || c == u16::from(b'+') {
            s = &s[1..];
        }
    }
    // Steps 6-10. The radix, and a 0x prefix for 16 (or no radix).
    let mut strip = true;
    let mut r = r;
    if r != 0 {
        if !(2..=36).contains(&r) {
            return f64::NAN;
        }
        if r != 16 {
            strip = false;
        }
    } else {
        r = 10;
    }
    if strip
        && s.len() >= 2
        && s[0] == u16::from(b'0')
        && (s[1] == u16::from(b'x') || s[1] == u16::from(b'X'))
    {
        s = &s[2..];
        r = 16;
    }
    // Steps 11-12. The digits up to the first non-digit.
    let r = r as u32;
    let end = s
        .iter()
        .position(|&u| {
            char::from_u32(u32::from(u))
                .and_then(|c| c.to_digit(r))
                .is_none()
        })
        .unwrap_or(s.len());
    let z = &s[..end];
    // Step 13. No digits: NaN.
    if z.is_empty() {
        return f64::NAN;
    }
    // Steps 14-16. The value (decimal through the correctly rounded
    // parser; other radixes accumulated, which the spec allows past 20
    // significant digits), with the sign (-0 for "-0").
    let digits: String = z
        .iter()
        .map(|&u| char::from_u32(u32::from(u)).unwrap_or('0'))
        .collect();
    let magnitude = if r == 10 {
        digits.parse::<f64>().unwrap_or(f64::NAN)
    } else if r.is_power_of_two() {
        // Exact, rounded once (the spec allows approximation only for
        // radixes that aren't powers of two).
        power_of_two_value(&digits, r)
    } else {
        digits.chars().fold(0.0, |acc, c| {
            acc * f64::from(r) + f64::from(c.to_digit(r).unwrap_or(0))
        })
    };
    sign * magnitude
}

/// The value of `digits` in radix `r` (a power of two), rounded once to
/// the nearest double (ties to even).
fn power_of_two_value(digits: &str, r: u32) -> f64 {
    let width = r.trailing_zeros();
    let mut bits: Vec<bool> = Vec::with_capacity(digits.len() * width as usize);
    for c in digits.chars() {
        let d = c.to_digit(r).unwrap_or(0);
        for b in (0..width).rev() {
            bits.push(d >> b & 1 == 1);
        }
    }
    let Some(first) = bits.iter().position(|&b| b) else {
        return 0.0;
    };
    let bits = &bits[first..];
    if bits.len() <= 53 {
        return bits
            .iter()
            .fold(0.0, |acc, &b| acc * 2.0 + f64::from(u8::from(b)));
    }
    let mut mantissa: u64 = bits[..53].iter().fold(0, |acc, &b| acc << 1 | u64::from(b));
    let round = bits[53];
    let sticky = bits[54..].iter().any(|&b| b);
    if round && (sticky || mantissa & 1 == 1) {
        mantissa += 1;
    }
    let exp = (bits.len() - 53) as i32;
    if exp > 1023 {
        return f64::INFINITY;
    }
    // mantissa may be 2^53 after rounding: still exact as a double.
    mantissa as f64 * 2f64.powi(exp)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    #[test]
    fn parse_float_takes_the_longest_prefix() {
        for (s, want) in [
            ("3.25abc", 3.25),
            ("  -0.5e3x", -500.0),
            (".5", 0.5),
            ("5.", 5.0),
            ("1e", 1.0),
            ("1e+", 1.0),
            ("-Infinityx", f64::NEG_INFINITY),
            ("0x10", 0.0),
        ] {
            assert_eq!(parse_float(&u(s)), want, "{s}");
        }
        assert!(parse_float(&u("abc")).is_nan());
        assert!(parse_float(&u(".")).is_nan());
        assert!(parse_float(&u("-0")).is_sign_negative());
    }

    #[test]
    fn parse_int_follows_the_radix() {
        for (s, r, want) in [
            ("42px", 0, 42.0),
            ("  0x1F", 0, 31.0),
            ("0x1F", 16, 31.0),
            ("0x1F", 10, 0.0),
            ("-17", 0, -17.0),
            ("z", 36, 35.0),
            ("101", 2, 5.0),
            ("12", 3, 5.0),
        ] {
            assert_eq!(parse_int(&u(s), r), want, "{s} {r}");
        }
        assert!(parse_int(&u("8"), 8).is_nan());
        assert!(parse_int(&u("1"), 37).is_nan());
        assert!(parse_int(&u(""), 0).is_nan());
        assert!(parse_int(&u("-0"), 0).is_sign_negative());
        let s = format!("1{}11", "0".repeat(52));
        assert_eq!(parse_int(&u(&s), 2), 18014398509481988.0);
    }
}
