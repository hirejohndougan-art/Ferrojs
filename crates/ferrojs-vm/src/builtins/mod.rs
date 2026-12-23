//! Built-in functions (ECMA-262 §19 onward), hand-written for now
//! (D-063): one file per constructor or namespace, each step of a spec
//! algorithm marked with a `// Step N.` comment.
//!
//! A built-in is a host function object (D-057) whose internal word holds
//! [`BUILTIN_TAG`] and its [`Builtin`] index. Unlike the embedder's host
//! functions ([`crate::native`]) a built-in runs inside the interpreter
//! and works on the heap directly; it runs to completion without a frame
//! (task 1.10c, D-064).
//!
//! Built-ins can't call script functions yet. Where a spec algorithm
//! would call one (a getter, a `toString` method written in JavaScript)
//! the built-in fails cleanly, like the rest of the engine does for what
//! it can't do yet.

mod error;
mod promise;
mod string;

pub(crate) use promise::{run_job, PromiseIntrinsics};

use ferrojs_bytecode::{Completion, ErrorKind, Thrown};
use ferrojs_core::gc::{Global, Scope};
use ferrojs_value::{HeapRef, Kind, Value};

use crate::interp::{
    builtin_of, cell_of, function_word, new_host_function, rooted, ErrorIntrinsics, Interp,
    Intrinsics, MAX_STRING_UNITS,
};
use crate::shape::Attrs;
use crate::{object, CellKind, JsString, Object, PropertyValue, RootedValue, Tables};

/// The high half of a built-in function object's internal word (a host
/// function's is 0).
pub(crate) const BUILTIN_TAG: u64 = 1 << 32;

/// How deep ToString may recurse through `Error.prototype.toString`
/// (an error whose `name` is itself an error, ...); deeper is a
/// `RangeError`, like the call stack overflowing.
const MAX_TO_STRING_DEPTH: u32 = 64;

/// The built-in functions, by their index in the internal word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub(crate) enum Builtin {
    Error,
    EvalError,
    RangeError,
    ReferenceError,
    SyntaxError,
    TypeError,
    UriError,
    ErrorToString,
    String,
    Promise,
    PromiseThen,
    PromiseCatch,
    PromiseFinally,
    PromiseResolve,
    PromiseReject,
    PromiseWithResolvers,
    PromiseTry,
    /// A promise's resolve function (ECMA-262 §27.2.1.3.2).
    ResolveFunction,
    /// A promise's reject function (§27.2.1.3.1).
    RejectFunction,
    /// NewPromiseCapability's executor (§27.2.1.5 step 4).
    CapabilityExecutor,
    /// `finally`'s Then Finally function (§27.2.5.3 step 6a).
    ThenFinally,
    /// `finally`'s Catch Finally function (§27.2.5.3 step 6c).
    CatchFinally,
    /// Returns its captured value (§27.2.5.3 step 6a.iii).
    ValueThunk,
    /// Throws its captured value (§27.2.5.3 step 6c.iii).
    Thrower,
}

const BUILTINS: [Builtin; 24] = [
    Builtin::Error,
    Builtin::EvalError,
    Builtin::RangeError,
    Builtin::ReferenceError,
    Builtin::SyntaxError,
    Builtin::TypeError,
    Builtin::UriError,
    Builtin::ErrorToString,
    Builtin::String,
    Builtin::Promise,
    Builtin::PromiseThen,
    Builtin::PromiseCatch,
    Builtin::PromiseFinally,
    Builtin::PromiseResolve,
    Builtin::PromiseReject,
    Builtin::PromiseWithResolvers,
    Builtin::PromiseTry,
    Builtin::ResolveFunction,
    Builtin::RejectFunction,
    Builtin::CapabilityExecutor,
    Builtin::ThenFinally,
    Builtin::CatchFinally,
    Builtin::ValueThunk,
    Builtin::Thrower,
];

impl Builtin {
    pub(crate) fn from_index(i: u32) -> Option<Builtin> {
        BUILTINS.get(i as usize).copied()
    }

    fn word(self) -> u64 {
        BUILTIN_TAG | self as u64
    }

    /// Whether `new` may call it (ECMA-262 §10.3: built-in functions that
    /// aren't constructors have no \[\[Construct\]\]).
    pub(crate) fn is_constructor(self) -> bool {
        matches!(
            self,
            Builtin::Error
                | Builtin::EvalError
                | Builtin::RangeError
                | Builtin::ReferenceError
                | Builtin::SyntaxError
                | Builtin::TypeError
                | Builtin::UriError
                | Builtin::String
                | Builtin::Promise
        )
    }

    /// The error type of an error constructor.
    fn error_type(self) -> Option<ErrorType> {
        ERROR_TYPES.get(self as usize).copied()
    }
}

/// The error types (ECMA-262 §20.5): `Error` and the NativeErrors.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub(crate) enum ErrorType {
    Error,
    Eval,
    Range,
    Reference,
    Syntax,
    Type,
    Uri,
}

const ERROR_TYPES: [ErrorType; 7] = [
    ErrorType::Error,
    ErrorType::Eval,
    ErrorType::Range,
    ErrorType::Reference,
    ErrorType::Syntax,
    ErrorType::Type,
    ErrorType::Uri,
];

impl ErrorType {
    /// The constructor's name.
    pub(crate) fn name(self) -> &'static str {
        match self {
            ErrorType::Error => "Error",
            ErrorType::Eval => "EvalError",
            ErrorType::Range => "RangeError",
            ErrorType::Reference => "ReferenceError",
            ErrorType::Syntax => "SyntaxError",
            ErrorType::Type => "TypeError",
            ErrorType::Uri => "URIError",
        }
    }

    fn builtin(self) -> Builtin {
        BUILTINS[self as usize]
    }
}

/// The error type and message of an error the engine throws.
pub(crate) fn describe(k: ErrorKind) -> (ErrorType, &'static str) {
    match k {
        ErrorKind::UninitializedBinding => (
            ErrorType::Reference,
            "cannot access a variable before its declaration has run",
        ),
        ErrorKind::ConstAssignment => (ErrorType::Type, "assignment to a constant"),
        ErrorKind::NotCallable => (ErrorType::Type, "not a function"),
        ErrorKind::StackOverflow => (ErrorType::Range, "maximum call stack size exceeded"),
        ErrorKind::UnresolvableReference => (ErrorType::Reference, "a name is not defined"),
        ErrorKind::GlobalRedeclaration => (
            ErrorType::Syntax,
            "a global declaration clashes with an existing one",
        ),
        ErrorKind::InvalidAssignmentTarget => (ErrorType::Reference, "invalid assignment target"),
        ErrorKind::NullishBase => (
            ErrorType::Type,
            "cannot read or write properties of undefined or null",
        ),
        ErrorKind::NotAnObject => (ErrorType::Type, "the right side of 'in' is not an object"),
        ErrorKind::PropertyRefused => {
            (ErrorType::Type, "the property can't be assigned or deleted")
        }
        ErrorKind::HostResult => (
            ErrorType::Type,
            "a host function returned an object or a function",
        ),
        ErrorKind::NotAConstructor => (ErrorType::Type, "not a constructor"),
        ErrorKind::BadInstanceOf => (
            ErrorType::Type,
            "the right side of 'instanceof' is not callable or has no object prototype",
        ),
    }
}

/// The constructor name and message of the error object the engine
/// throws for `k` (what [`Outcome::Threw`](crate::interp::Outcome)'s value
/// holds).
pub fn error_kind_info(k: ErrorKind) -> (&'static str, &'static str) {
    let (ty, message) = describe(k);
    (ty.name(), message)
}

/// Runs built-in `b` (the function object `callee`) with `this` and
/// `args`; `new_target` is `undefined` for a call and the callee for
/// `new`.
pub(crate) fn call(
    it: &mut Interp<'_, '_>,
    b: Builtin,
    callee: Value,
    this: Value,
    args: &[Value],
    new_target: Value,
) -> Completion {
    match b {
        Builtin::ErrorToString => error::to_string(it, this),
        Builtin::String => string::call(it, args, new_target),
        Builtin::Promise
        | Builtin::PromiseThen
        | Builtin::PromiseCatch
        | Builtin::PromiseFinally
        | Builtin::PromiseResolve
        | Builtin::PromiseReject
        | Builtin::PromiseWithResolvers
        | Builtin::PromiseTry
        | Builtin::ResolveFunction
        | Builtin::RejectFunction
        | Builtin::CapabilityExecutor
        | Builtin::ThenFinally
        | Builtin::CatchFinally
        | Builtin::ValueThunk
        | Builtin::Thrower => promise::call(it, b, callee, this, args, new_target),
        _ => {
            let ty = b.error_type().expect("the rest are error constructors");
            error::construct(it, ty, args, new_target)
        }
    }
}

/// A built-in function object for `b`, named `name`, with prototype
/// `proto` (`Function.prototype` unless given).
fn new_builtin(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
    b: Builtin,
    name: &str,
    length: u32,
    proto: Option<&Global<Object>>,
) -> Result<Global<Object>, ()> {
    s.scope(|n| {
        let k = crate::string::atom(n, tables, name)
            .map_err(|_| ())?
            .bind(n.nogc());
        let k = n.root(k);
        let proto = n.root(proto.unwrap_or(&intr.function_prototype).get(n.nogc()));
        let f = new_host_function(n, tables, intr, proto, b.word(), k, length)?.bind(n.nogc());
        Ok(n.nogc().global(f))
    })
}

/// Defines data property `key` (an atom's text) of `o` with `attrs`.
fn define_value(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    o: &Global<Object>,
    key: &str,
    v: Value,
    attrs: Attrs,
) -> Result<(), ()> {
    s.scope(|n| {
        let Some(v) = rooted(n, v) else {
            return Err(());
        };
        let o = n.root(o.get(n.nogc()));
        let k = crate::string::atom(n, tables, key)
            .map_err(|_| ())?
            .bind(n.nogc());
        let k = n.root(k);
        match object::define(n, o, k, v, attrs) {
            Ok(true) => Ok(()),
            _ => Err(()),
        }
    })
}

/// Writable and configurable, not enumerable: built-in methods, a
/// prototype's `constructor`, global constructors (ECMA-262 §18).
const METHOD: Attrs = Attrs(Attrs::WRITABLE.0 | Attrs::CONFIGURABLE.0);

fn value_of(o: &Global<Object>, s: &Scope<'_>) -> Value {
    Value::object(HeapRef(o.get(s.nogc()).offset()))
}

/// Makes the error constructors and prototypes (ECMA-262 §20.5) and adds
/// them to `intr` (in [`ErrorType`] order).
pub(crate) fn make_intrinsics(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &mut Intrinsics,
) -> Result<(), ()> {
    for ty in ERROR_TYPES {
        // %Error.prototype% inherits from Object.prototype, the
        // NativeError prototypes from %Error.prototype%; %Error% is a
        // function, the NativeError constructors inherit from %Error%
        // (§20.5.6.2, §20.5.6.3).
        let (proto_parent, ctor_parent) = match intr.errors.first() {
            None => (&intr.object_prototype, None),
            Some(e) => (&e.prototype, Some(&e.constructor)),
        };
        let prototype = s.scope(|n| -> Result<Global<Object>, ()> {
            let p = n.root(proto_parent.get(n.nogc()));
            let o = object::new_object(n, tables, Some(p), object::DEFAULT_INLINE)
                .map_err(|_| ())?
                .bind(n.nogc());
            Ok(n.nogc().global(o))
        })?;
        let constructor = new_builtin(s, tables, intr, ty.builtin(), ty.name(), 1, ctor_parent)?;
        // %NativeError%.prototype: not writable, enumerable or
        // configurable (§20.5.5.2, §20.5.6.2.1).
        let (cv, pv) = (value_of(&constructor, s), value_of(&prototype, s));
        define_value(s, tables, &constructor, "prototype", pv, Attrs(0))?;
        // The prototype's constructor, name and message (§20.5.3.1,
        // §20.5.3.2, §20.5.3.3; §20.5.6.3.1-3).
        define_value(s, tables, &prototype, "constructor", cv, METHOD)?;
        let name = crate::string::atom(s, tables, ty.name())
            .map_err(|_| ())?
            .bind(s.nogc());
        let name = Value::string(HeapRef(name.offset()));
        define_value(s, tables, &prototype, "name", name, METHOD)?;
        let empty = crate::string::atom(s, tables, "")
            .map_err(|_| ())?
            .bind(s.nogc());
        let empty = Value::string(HeapRef(empty.offset()));
        define_value(s, tables, &prototype, "message", empty, METHOD)?;
        if ty == ErrorType::Error {
            // Error.prototype.toString (§20.5.3.4).
            let f = new_builtin(s, tables, intr, Builtin::ErrorToString, "toString", 0, None)?;
            let fv = value_of(&f, s);
            define_value(s, tables, &prototype, "toString", fv, METHOD)?;
        }
        intr.errors.push(ErrorIntrinsics {
            constructor,
            prototype,
        });
    }
    intr.promise = Some(promise::make_intrinsics(s, tables, intr)?);
    Ok(())
}

/// Installs the built-in globals on the new global object `global`: the
/// error constructors and `String`.
pub(crate) fn install_globals(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
    global: &Global<Object>,
) -> Result<(), ()> {
    for (ty, e) in ERROR_TYPES.iter().zip(&intr.errors) {
        let v = value_of(&e.constructor, s);
        define_value(s, tables, global, ty.name(), v, METHOD)?;
    }
    let f = new_builtin(s, tables, intr, Builtin::String, "String", 1, None)?;
    let v = value_of(&f, s);
    define_value(s, tables, global, "String", v, METHOD)?;
    let p = intr.promise.as_ref().expect("made with the intrinsics");
    let v = value_of(&p.constructor, s);
    define_value(s, tables, global, "Promise", v, METHOD)
}

/// A new error object (with \[\[ErrorData\]\]) whose prototype is the
/// object at `proto`, with own `message` and `cause` properties if given
/// (writable, configurable, not enumerable). `Err` means out of memory.
pub(crate) fn new_error_object(
    it: &mut Interp<'_, '_>,
    proto: u32,
    message: Option<&[u16]>,
    cause: Option<Value>,
) -> Result<Value, ()> {
    let tables = &mut *it.tables;
    let intr = it.intrinsics;
    it.s.scope(|n| {
        // Everything read before the allocations is rooted first.
        let p = n.nogc().handle::<Object>(proto).ok_or(())?;
        let p = n.root(p);
        let cause = match cause {
            Some(c) => Some(rooted(n, c).ok_or(())?),
            None => None,
        };
        let o = object::new_object(n, tables, Some(p), object::DEFAULT_INLINE)
            .map_err(|_| ())?
            .bind(n.nogc());
        object::set_error_data(n.nogc(), o);
        let o = n.root(o);
        if let Some(m) = message {
            let m = crate::string::alloc_units(n, m)
                .map_err(|_| ())?
                .bind(n.nogc());
            let m = n.root(m);
            let k = n.root(intr.message.get(n.nogc()));
            if object::define(n, o, k, RootedValue::String(m), METHOD) != Ok(true) {
                return Err(());
            }
        }
        if let Some(c) = cause {
            let k = n.root(intr.cause.get(n.nogc()));
            if object::define(n, o, k, c, METHOD) != Ok(true) {
                return Err(());
            }
        }
        Ok(Value::object(HeapRef(o.get(n.nogc()).offset())))
    })
}

/// Property `key` (an atom offset) of object `o` or its prototypes, if
/// any.
fn lookup(it: &Interp<'_, '_>, o: Value, key: u32) -> Option<PropertyValue> {
    let nogc = it.s.nogc();
    let key = nogc.handle::<JsString>(key)?;
    let mut cur = cell_of::<Object>(nogc, o, CellKind::Object);
    while let Some(obj) = cur {
        if let Some((v, _)) = object::get_own(nogc, obj, key) {
            return Some(v);
        }
        cur = object::prototype(nogc, obj);
    }
    None
}

/// Get(`o`, `key`) for an ordinary object `o` and a key that is never an
/// array index or an array's `length`. A getter would have to run script
/// code: a clean failure for now.
fn get(it: &mut Interp<'_, '_>, o: Value, key: u32) -> Completion {
    match lookup(it, o, key) {
        None => Ok(Value::UNDEFINED),
        Some(PropertyValue::Data(v)) => Ok(v),
        Some(PropertyValue::Accessor { get, .. }) if get.is_undefined() => Ok(Value::UNDEFINED),
        Some(PropertyValue::Accessor { .. }) => it.fail(),
    }
}

/// The offset of atom global `g`.
fn atom_of(it: &Interp<'_, '_>, g: &Global<JsString>) -> u32 {
    g.get(it.s.nogc()).offset()
}

/// ToString(`v`) (ECMA-262 §7.1.17) as code units. Objects go through
/// ToPrimitive with hint string (§7.1.1; no symbols, so no
/// `@@toPrimitive`) and OrdinaryToPrimitive (§7.1.1.1), which works
/// only when the `toString` it finds is a built-in that needs no script
/// code; the rest fails cleanly until built-ins can call script
/// functions.
fn to_string_units(it: &mut Interp<'_, '_>, v: Value, depth: u32) -> Result<Vec<u16>, Thrown> {
    if !matches!(v.kind(), Kind::Object(_)) {
        // Symbols (a TypeError) don't exist yet.
        return match it.text(v) {
            Some(units) => Ok(units),
            None => it.fail(),
        };
    }
    if depth >= MAX_TO_STRING_DEPTH {
        return Err(it.error(ErrorKind::StackOverflow));
    }
    // OrdinaryToPrimitive(O, string). Step 1-2: "toString", then
    // "valueOf".
    // Step 3a.
    let key = atom_of(it, &it.intrinsics.to_string);
    let method = get(it, v, key)?;
    // Step 3b.
    if let Some(b) = builtin_of(it.s.nogc(), method) {
        if b == Builtin::ErrorToString {
            // Step 3b.i-ii: the result is a string.
            return error::message_units(it, v, depth + 1);
        }
    }
    if function_word(it.s.nogc(), method).is_some() {
        // A script function (or a built-in this path can't run yet).
        return it.fail();
    }
    if let Some(k) = it.find_atom(&"valueOf".encode_utf16().collect::<Vec<_>>()) {
        let key = k.offset();
        let method = get(it, v, key)?;
        if function_word(it.s.nogc(), method).is_some() {
            return it.fail();
        }
    }
    // Step 4: a TypeError. Until Object.prototype has `toString` and
    // `valueOf` (1.13a) every ordinary object ends up here, so this fails
    // cleanly instead.
    it.fail()
}

/// The string value of `units`, or a clean failure if it is too long.
fn checked_len(it: &mut Interp<'_, '_>, units: Vec<u16>) -> Result<Vec<u16>, Thrown> {
    if units.len() > MAX_STRING_UNITS {
        return it.fail();
    }
    Ok(units)
}
