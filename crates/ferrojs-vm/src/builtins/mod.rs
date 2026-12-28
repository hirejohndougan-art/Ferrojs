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
//! Built-ins call script functions (getters, setters, `toString`
//! methods) through [`Interp::call_value`] (task 1.13a, D-070); the
//! abstract operations they share are in [`props`].

mod array;
mod array_iter;
mod array_sort;
mod destructure;
mod error;
mod function;
mod generator;
pub(crate) mod iterator;
mod json;
mod math;
mod number_format;
mod objects;
mod primitives;
pub(crate) mod promise;
pub(crate) mod props;
mod string;
mod string_methods;
mod symbol;
mod unfinished;
mod unicode_case;

pub(crate) use generator::GeneratorIntrinsics;
pub(crate) use iterator::IteratorIntrinsics;
pub(crate) use primitives::PrimitiveIntrinsics;
pub(crate) use symbol::{SymbolIntrinsics, WellKnown};
pub(crate) use unfinished::{
    names_unfinished, unfinished_name, unfinished_own, unfinished_own_symbol, unfinished_symbol,
};

pub(crate) use function::{bound_target, unwrap_call, unwrap_construct};

pub(crate) use promise::{run_job, PromiseIntrinsics};

use ferrojs_bytecode::{Completion, ErrorKind, Thrown};
use ferrojs_core::gc::{Global, Scope};
use ferrojs_value::{HeapRef, Value};

use crate::interp::{
    new_host_function, rooted, ErrorIntrinsics, Interp, Intrinsics, MAX_STRING_UNITS,
};
use crate::shape::Attrs;
use crate::{object, JsString, Object, PropertyValue, RootedValue, Tables};

/// The high half of a built-in function object's internal word (a host
/// function's is 0).
pub(crate) const BUILTIN_TAG: u64 = 1 << 32;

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
    FunctionApply,
    FunctionBind,
    FunctionCall,
    FunctionToString,
    Object,
    ObjectAssign,
    ObjectCreate,
    ObjectDefineProperties,
    ObjectDefineProperty,
    ObjectEntries,
    ObjectFreeze,
    ObjectGetOwnPropertyDescriptor,
    ObjectGetOwnPropertyDescriptors,
    ObjectGetOwnPropertyNames,
    ObjectGetPrototypeOf,
    ObjectHasOwn,
    ObjectIs,
    ObjectIsExtensible,
    ObjectIsFrozen,
    ObjectIsSealed,
    ObjectKeys,
    ObjectPreventExtensions,
    ObjectSeal,
    ObjectSetPrototypeOf,
    ObjectValues,
    ObjectProtoHasOwnProperty,
    ObjectProtoIsPrototypeOf,
    ObjectProtoPropertyIsEnumerable,
    ObjectProtoToLocaleString,
    ObjectProtoToString,
    ObjectProtoValueOf,
    Array,
    ArrayIsArray,
    ArrayOf,
    ArrayProtoAt,
    ArrayProtoConcat,
    ArrayProtoFill,
    ArrayProtoIncludes,
    ArrayProtoIndexOf,
    ArrayProtoJoin,
    ArrayProtoLastIndexOf,
    ArrayProtoPop,
    ArrayProtoPush,
    ArrayProtoReverse,
    ArrayProtoShift,
    ArrayProtoSlice,
    ArrayProtoSplice,
    ArrayProtoToString,
    ArrayProtoUnshift,
    ArrayProtoEvery,
    ArrayProtoFilter,
    ArrayProtoFind,
    ArrayProtoFindIndex,
    ArrayProtoFindLast,
    ArrayProtoFindLastIndex,
    ArrayProtoForEach,
    ArrayProtoMap,
    ArrayProtoReduce,
    ArrayProtoReduceRight,
    ArrayProtoSome,
    ArrayProtoSort,
    ObjectGetOwnPropertySymbols,
    Symbol,
    SymbolFor,
    SymbolKeyFor,
    SymbolProtoToString,
    SymbolProtoValueOf,
    SymbolProtoToPrimitive,
    SymbolProtoDescription,
    Boolean,
    BooleanProtoToString,
    BooleanProtoValueOf,
    Number,
    NumberIsFinite,
    NumberIsInteger,
    NumberIsNaN,
    NumberIsSafeInteger,
    ParseFloat,
    ParseInt,
    GlobalIsNaN,
    GlobalIsFinite,
    NumberProtoToString,
    NumberProtoToFixed,
    NumberProtoToExponential,
    NumberProtoToPrecision,
    NumberProtoValueOf,
    NumberProtoToLocaleString,
    StringProtoToString,
    StringProtoValueOf,
    StringFromCharCode,
    StringFromCodePoint,
    StringAt,
    StringCharAt,
    StringCharCodeAt,
    StringCodePointAt,
    StringConcat,
    StringEndsWith,
    StringIncludes,
    StringIndexOf,
    StringIsWellFormed,
    StringLastIndexOf,
    StringPadEnd,
    StringPadStart,
    StringRepeat,
    StringSlice,
    StringSplit,
    StringStartsWith,
    StringSubstr,
    StringSubstring,
    StringToLocaleLowerCase,
    StringToLocaleUpperCase,
    StringToLowerCase,
    StringToUpperCase,
    StringToWellFormed,
    StringTrim,
    StringTrimEnd,
    StringTrimStart,
    JsonParse,
    JsonStringify,
    /// The `@@species` getter of `Array` and `Promise`: returns `this`.
    SpeciesGetter,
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
    // The `Math` functions, in `math::MathFn` order (`Builtin::math_fn`).
    MathAbs,
    MathAcos,
    MathAcosh,
    MathAsin,
    MathAsinh,
    MathAtan,
    MathAtanh,
    MathAtan2,
    MathCbrt,
    MathCeil,
    MathClz32,
    MathCos,
    MathCosh,
    MathExp,
    MathExpm1,
    MathF16round,
    MathFloor,
    MathFround,
    MathHypot,
    MathImul,
    MathLog,
    MathLog1p,
    MathLog10,
    MathLog2,
    MathMax,
    MathMin,
    MathPow,
    MathRandom,
    MathRound,
    MathSign,
    MathSin,
    MathSinh,
    MathSqrt,
    MathTan,
    MathTanh,
    MathTrunc,
    /// %ThrowTypeError% (§10.2.4.1), task 1.12d.
    ThrowTypeError,
    // Iteration (task 1.12c).
    IteratorProtoIterator,
    ArrayIteratorProtoNext,
    ArrayProtoEntries,
    ArrayProtoKeys,
    ArrayProtoValues,
    // Generators (task 1.12f).
    GeneratorFunction,
    GeneratorProtoNext,
    GeneratorProtoReturn,
    GeneratorProtoThrow,
    // Async functions (task 1.12g).
    AsyncFunction,
    /// Await Fulfilled Functions (§27.7.5.3 step 3).
    AwaitFulfilled,
    /// Await Rejected Functions (§27.7.5.3 step 5).
    AwaitRejected,
}

const BUILTINS: [Builtin; 193] = [
    Builtin::Error,
    Builtin::EvalError,
    Builtin::RangeError,
    Builtin::ReferenceError,
    Builtin::SyntaxError,
    Builtin::TypeError,
    Builtin::UriError,
    Builtin::ErrorToString,
    Builtin::String,
    Builtin::FunctionApply,
    Builtin::FunctionBind,
    Builtin::FunctionCall,
    Builtin::FunctionToString,
    Builtin::Object,
    Builtin::ObjectAssign,
    Builtin::ObjectCreate,
    Builtin::ObjectDefineProperties,
    Builtin::ObjectDefineProperty,
    Builtin::ObjectEntries,
    Builtin::ObjectFreeze,
    Builtin::ObjectGetOwnPropertyDescriptor,
    Builtin::ObjectGetOwnPropertyDescriptors,
    Builtin::ObjectGetOwnPropertyNames,
    Builtin::ObjectGetPrototypeOf,
    Builtin::ObjectHasOwn,
    Builtin::ObjectIs,
    Builtin::ObjectIsExtensible,
    Builtin::ObjectIsFrozen,
    Builtin::ObjectIsSealed,
    Builtin::ObjectKeys,
    Builtin::ObjectPreventExtensions,
    Builtin::ObjectSeal,
    Builtin::ObjectSetPrototypeOf,
    Builtin::ObjectValues,
    Builtin::ObjectProtoHasOwnProperty,
    Builtin::ObjectProtoIsPrototypeOf,
    Builtin::ObjectProtoPropertyIsEnumerable,
    Builtin::ObjectProtoToLocaleString,
    Builtin::ObjectProtoToString,
    Builtin::ObjectProtoValueOf,
    Builtin::Array,
    Builtin::ArrayIsArray,
    Builtin::ArrayOf,
    Builtin::ArrayProtoAt,
    Builtin::ArrayProtoConcat,
    Builtin::ArrayProtoFill,
    Builtin::ArrayProtoIncludes,
    Builtin::ArrayProtoIndexOf,
    Builtin::ArrayProtoJoin,
    Builtin::ArrayProtoLastIndexOf,
    Builtin::ArrayProtoPop,
    Builtin::ArrayProtoPush,
    Builtin::ArrayProtoReverse,
    Builtin::ArrayProtoShift,
    Builtin::ArrayProtoSlice,
    Builtin::ArrayProtoSplice,
    Builtin::ArrayProtoToString,
    Builtin::ArrayProtoUnshift,
    Builtin::ArrayProtoEvery,
    Builtin::ArrayProtoFilter,
    Builtin::ArrayProtoFind,
    Builtin::ArrayProtoFindIndex,
    Builtin::ArrayProtoFindLast,
    Builtin::ArrayProtoFindLastIndex,
    Builtin::ArrayProtoForEach,
    Builtin::ArrayProtoMap,
    Builtin::ArrayProtoReduce,
    Builtin::ArrayProtoReduceRight,
    Builtin::ArrayProtoSome,
    Builtin::ArrayProtoSort,
    Builtin::ObjectGetOwnPropertySymbols,
    Builtin::Symbol,
    Builtin::SymbolFor,
    Builtin::SymbolKeyFor,
    Builtin::SymbolProtoToString,
    Builtin::SymbolProtoValueOf,
    Builtin::SymbolProtoToPrimitive,
    Builtin::SymbolProtoDescription,
    Builtin::Boolean,
    Builtin::BooleanProtoToString,
    Builtin::BooleanProtoValueOf,
    Builtin::Number,
    Builtin::NumberIsFinite,
    Builtin::NumberIsInteger,
    Builtin::NumberIsNaN,
    Builtin::NumberIsSafeInteger,
    Builtin::ParseFloat,
    Builtin::ParseInt,
    Builtin::GlobalIsNaN,
    Builtin::GlobalIsFinite,
    Builtin::NumberProtoToString,
    Builtin::NumberProtoToFixed,
    Builtin::NumberProtoToExponential,
    Builtin::NumberProtoToPrecision,
    Builtin::NumberProtoValueOf,
    Builtin::NumberProtoToLocaleString,
    Builtin::StringProtoToString,
    Builtin::StringProtoValueOf,
    Builtin::StringFromCharCode,
    Builtin::StringFromCodePoint,
    Builtin::StringAt,
    Builtin::StringCharAt,
    Builtin::StringCharCodeAt,
    Builtin::StringCodePointAt,
    Builtin::StringConcat,
    Builtin::StringEndsWith,
    Builtin::StringIncludes,
    Builtin::StringIndexOf,
    Builtin::StringIsWellFormed,
    Builtin::StringLastIndexOf,
    Builtin::StringPadEnd,
    Builtin::StringPadStart,
    Builtin::StringRepeat,
    Builtin::StringSlice,
    Builtin::StringSplit,
    Builtin::StringStartsWith,
    Builtin::StringSubstr,
    Builtin::StringSubstring,
    Builtin::StringToLocaleLowerCase,
    Builtin::StringToLocaleUpperCase,
    Builtin::StringToLowerCase,
    Builtin::StringToUpperCase,
    Builtin::StringToWellFormed,
    Builtin::StringTrim,
    Builtin::StringTrimEnd,
    Builtin::StringTrimStart,
    Builtin::JsonParse,
    Builtin::JsonStringify,
    Builtin::SpeciesGetter,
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
    Builtin::MathAbs,
    Builtin::MathAcos,
    Builtin::MathAcosh,
    Builtin::MathAsin,
    Builtin::MathAsinh,
    Builtin::MathAtan,
    Builtin::MathAtanh,
    Builtin::MathAtan2,
    Builtin::MathCbrt,
    Builtin::MathCeil,
    Builtin::MathClz32,
    Builtin::MathCos,
    Builtin::MathCosh,
    Builtin::MathExp,
    Builtin::MathExpm1,
    Builtin::MathF16round,
    Builtin::MathFloor,
    Builtin::MathFround,
    Builtin::MathHypot,
    Builtin::MathImul,
    Builtin::MathLog,
    Builtin::MathLog1p,
    Builtin::MathLog10,
    Builtin::MathLog2,
    Builtin::MathMax,
    Builtin::MathMin,
    Builtin::MathPow,
    Builtin::MathRandom,
    Builtin::MathRound,
    Builtin::MathSign,
    Builtin::MathSin,
    Builtin::MathSinh,
    Builtin::MathSqrt,
    Builtin::MathTan,
    Builtin::MathTanh,
    Builtin::MathTrunc,
    Builtin::ThrowTypeError,
    Builtin::IteratorProtoIterator,
    Builtin::ArrayIteratorProtoNext,
    Builtin::ArrayProtoEntries,
    Builtin::ArrayProtoKeys,
    Builtin::ArrayProtoValues,
    Builtin::GeneratorFunction,
    Builtin::GeneratorProtoNext,
    Builtin::GeneratorProtoReturn,
    Builtin::GeneratorProtoThrow,
    Builtin::AsyncFunction,
    Builtin::AwaitFulfilled,
    Builtin::AwaitRejected,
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
                | Builtin::Object
                | Builtin::Array
                | Builtin::Symbol
                | Builtin::Boolean
                | Builtin::Number
                | Builtin::Promise
                | Builtin::GeneratorFunction
                | Builtin::AsyncFunction
        )
    }

    /// The initial value of its `name` property.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Builtin::ErrorToString | Builtin::FunctionToString => "toString",
            Builtin::String => "String",
            Builtin::Object => "Object",
            Builtin::Array => "Array",
            Builtin::FunctionApply => "apply",
            Builtin::FunctionBind => "bind",
            Builtin::FunctionCall => "call",
            Builtin::Promise => "Promise",
            Builtin::SpeciesGetter => "get [Symbol.species]",
            Builtin::JsonParse => "parse",
            Builtin::JsonStringify => "stringify",
            _ => {
                if let Some(ty) = self.error_type() {
                    return ty.name();
                }
                if let Some(f) = self.math_fn() {
                    return f.name();
                }
                Self::OBJECT_FUNCTIONS
                    .iter()
                    .chain(Self::OBJECT_PROTOTYPE_FUNCTIONS.iter())
                    .chain(Self::ARRAY_FUNCTIONS.iter())
                    .chain(Self::ARRAY_PROTOTYPE_FUNCTIONS.iter())
                    .chain(promise::METHODS.iter())
                    .chain(promise::STATICS.iter())
                    .find(|(b, _, _)| *b == self)
                    .map_or("", |(_, name, _)| name)
            }
        }
    }

    /// The error type of an error constructor.
    fn error_type(self) -> Option<ErrorType> {
        ERROR_TYPES.get(self as usize).copied()
    }

    /// The built-ins installed as `Object`'s own functions, with their
    /// names and `length`s (§20.1.2).
    const OBJECT_FUNCTIONS: [(Builtin, &'static str, u32); 21] = [
        (Builtin::ObjectAssign, "assign", 2),
        (Builtin::ObjectCreate, "create", 2),
        (Builtin::ObjectDefineProperties, "defineProperties", 2),
        (Builtin::ObjectDefineProperty, "defineProperty", 3),
        (Builtin::ObjectEntries, "entries", 1),
        (Builtin::ObjectFreeze, "freeze", 1),
        (
            Builtin::ObjectGetOwnPropertyDescriptor,
            "getOwnPropertyDescriptor",
            2,
        ),
        (
            Builtin::ObjectGetOwnPropertyDescriptors,
            "getOwnPropertyDescriptors",
            1,
        ),
        (Builtin::ObjectGetOwnPropertyNames, "getOwnPropertyNames", 1),
        (
            Builtin::ObjectGetOwnPropertySymbols,
            "getOwnPropertySymbols",
            1,
        ),
        (Builtin::ObjectGetPrototypeOf, "getPrototypeOf", 1),
        (Builtin::ObjectHasOwn, "hasOwn", 2),
        (Builtin::ObjectIs, "is", 2),
        (Builtin::ObjectIsExtensible, "isExtensible", 1),
        (Builtin::ObjectIsFrozen, "isFrozen", 1),
        (Builtin::ObjectIsSealed, "isSealed", 1),
        (Builtin::ObjectKeys, "keys", 1),
        (Builtin::ObjectPreventExtensions, "preventExtensions", 1),
        (Builtin::ObjectSeal, "seal", 1),
        (Builtin::ObjectSetPrototypeOf, "setPrototypeOf", 2),
        (Builtin::ObjectValues, "values", 1),
    ];

    /// `Object.prototype`'s methods (§20.1.3).
    const OBJECT_PROTOTYPE_FUNCTIONS: [(Builtin, &'static str, u32); 6] = [
        (Builtin::ObjectProtoHasOwnProperty, "hasOwnProperty", 1),
        (Builtin::ObjectProtoIsPrototypeOf, "isPrototypeOf", 1),
        (
            Builtin::ObjectProtoPropertyIsEnumerable,
            "propertyIsEnumerable",
            1,
        ),
        (Builtin::ObjectProtoToLocaleString, "toLocaleString", 0),
        (Builtin::ObjectProtoToString, "toString", 0),
        (Builtin::ObjectProtoValueOf, "valueOf", 0),
    ];

    /// The built-ins installed as `Array`'s own functions (§23.1.2).
    const ARRAY_FUNCTIONS: [(Builtin, &'static str, u32); 2] = [
        (Builtin::ArrayIsArray, "isArray", 1),
        (Builtin::ArrayOf, "of", 0),
    ];

    /// `Array.prototype`'s methods so far (§23.1.3; 1.13f and 1.13g).
    const ARRAY_PROTOTYPE_FUNCTIONS: [(Builtin, &'static str, u32); 27] = [
        (Builtin::ArrayProtoAt, "at", 1),
        (Builtin::ArrayProtoConcat, "concat", 1),
        (Builtin::ArrayProtoFill, "fill", 1),
        (Builtin::ArrayProtoIncludes, "includes", 1),
        (Builtin::ArrayProtoIndexOf, "indexOf", 1),
        (Builtin::ArrayProtoJoin, "join", 1),
        (Builtin::ArrayProtoLastIndexOf, "lastIndexOf", 1),
        (Builtin::ArrayProtoPop, "pop", 0),
        (Builtin::ArrayProtoPush, "push", 1),
        (Builtin::ArrayProtoReverse, "reverse", 0),
        (Builtin::ArrayProtoShift, "shift", 0),
        (Builtin::ArrayProtoSlice, "slice", 2),
        (Builtin::ArrayProtoSplice, "splice", 2),
        (Builtin::ArrayProtoToString, "toString", 0),
        (Builtin::ArrayProtoUnshift, "unshift", 1),
        (Builtin::ArrayProtoEvery, "every", 1),
        (Builtin::ArrayProtoFilter, "filter", 1),
        (Builtin::ArrayProtoFind, "find", 1),
        (Builtin::ArrayProtoFindIndex, "findIndex", 1),
        (Builtin::ArrayProtoFindLast, "findLast", 1),
        (Builtin::ArrayProtoFindLastIndex, "findLastIndex", 1),
        (Builtin::ArrayProtoForEach, "forEach", 1),
        (Builtin::ArrayProtoMap, "map", 1),
        (Builtin::ArrayProtoReduce, "reduce", 1),
        (Builtin::ArrayProtoReduceRight, "reduceRight", 1),
        (Builtin::ArrayProtoSome, "some", 1),
        (Builtin::ArrayProtoSort, "sort", 1),
    ];

    /// The `Math` function it is, if it is one (module [`math`], D-120).
    #[inline]
    fn math_fn(self) -> Option<math::MathFn> {
        (self as u32)
            .checked_sub(Builtin::MathAbs as u32)
            .and_then(math::MathFn::from_index)
    }

    /// Whether it is `Array` or one of its functions (module [`array`]).
    fn is_array_builtin(self) -> bool {
        (Builtin::Array as u32..=Builtin::ArrayProtoSort as u32).contains(&(self as u32))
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
        ErrorKind::RestrictedProperty => (ErrorType::Type, "this property can't be accessed here"),
        ErrorKind::NotIterable => (ErrorType::Type, "the value is not iterable"),
        ErrorKind::ClassConstructorCall => (
            ErrorType::Type,
            "a class constructor can't be called without 'new'",
        ),
        ErrorKind::BadHeritage => (
            ErrorType::Type,
            "a class can only extend a constructor or null",
        ),
        ErrorKind::ThisAlreadyBound => (
            ErrorType::Reference,
            "super() was already called in this constructor",
        ),
        ErrorKind::DerivedReturn => (
            ErrorType::Type,
            "a derived constructor may only return an object or undefined",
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
    // Temporaries the built-in pushes (props::keep) end with it.
    let mark = it.temps_mark();
    let result = match b {
        Builtin::ErrorToString => error::to_string(it, this),
        Builtin::String => string::call(it, args, new_target),
        // §23.1.2.5, §27.2.4.9: return the this value.
        Builtin::SpeciesGetter => Ok(this),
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
        | Builtin::Thrower
        | Builtin::AwaitFulfilled
        | Builtin::AwaitRejected => promise::call(it, b, callee, this, args, new_target),
        Builtin::FunctionBind => function::bind(it, this, args),
        Builtin::FunctionToString => function::to_string(it, this),
        // The interpreter's call path applies `call` and `apply` before it
        // calls anything (`function::unwrap_call`), so they never get here.
        Builtin::FunctionApply | Builtin::FunctionCall => it.fail(),
        // %ThrowTypeError% (§10.2.4.1): step 1.
        Builtin::ThrowTypeError => Err(it.error(ErrorKind::RestrictedProperty)),
        Builtin::IteratorProtoIterator
        | Builtin::ArrayIteratorProtoNext
        | Builtin::ArrayProtoEntries
        | Builtin::ArrayProtoKeys
        | Builtin::ArrayProtoValues => iterator::call(it, b, this),
        Builtin::GeneratorFunction
        | Builtin::AsyncFunction
        | Builtin::GeneratorProtoNext
        | Builtin::GeneratorProtoReturn
        | Builtin::GeneratorProtoThrow => generator::call(it, b, this, args),
        _ if b.error_type().is_some() => {
            let ty = b.error_type().expect("an error constructor");
            error::construct(it, ty, args, new_target)
        }
        _ if b.is_array_builtin() => array::call(it, b, callee, this, args, new_target),
        Builtin::Symbol
        | Builtin::SymbolFor
        | Builtin::SymbolKeyFor
        | Builtin::SymbolProtoToString
        | Builtin::SymbolProtoValueOf
        | Builtin::SymbolProtoToPrimitive
        | Builtin::SymbolProtoDescription => symbol::call(it, b, this, args, new_target),
        Builtin::Boolean
        | Builtin::BooleanProtoToString
        | Builtin::BooleanProtoValueOf
        | Builtin::Number
        | Builtin::NumberIsFinite
        | Builtin::NumberIsInteger
        | Builtin::NumberIsNaN
        | Builtin::NumberIsSafeInteger
        | Builtin::ParseFloat
        | Builtin::ParseInt
        | Builtin::GlobalIsNaN
        | Builtin::GlobalIsFinite
        | Builtin::NumberProtoToString
        | Builtin::NumberProtoToFixed
        | Builtin::NumberProtoToExponential
        | Builtin::NumberProtoToPrecision
        | Builtin::NumberProtoValueOf
        | Builtin::NumberProtoToLocaleString
        | Builtin::StringProtoToString
        | Builtin::StringProtoValueOf => primitives::call(it, b, this, args, new_target),
        Builtin::StringSplit => string_methods::split(it, this, args),
        Builtin::StringFromCharCode
        | Builtin::StringFromCodePoint
        | Builtin::StringAt
        | Builtin::StringCharAt
        | Builtin::StringCharCodeAt
        | Builtin::StringCodePointAt
        | Builtin::StringConcat
        | Builtin::StringEndsWith
        | Builtin::StringIncludes
        | Builtin::StringIndexOf
        | Builtin::StringIsWellFormed
        | Builtin::StringLastIndexOf
        | Builtin::StringPadEnd
        | Builtin::StringPadStart
        | Builtin::StringRepeat
        | Builtin::StringSlice
        | Builtin::StringStartsWith
        | Builtin::StringSubstr
        | Builtin::StringSubstring
        | Builtin::StringToLocaleLowerCase
        | Builtin::StringToLocaleUpperCase
        | Builtin::StringToLowerCase
        | Builtin::StringToUpperCase
        | Builtin::StringToWellFormed
        | Builtin::StringTrim
        | Builtin::StringTrimEnd
        | Builtin::StringTrimStart => string_methods::call(it, b, this, args),
        Builtin::JsonParse | Builtin::JsonStringify => json::call(it, b, args),
        _ if b.math_fn().is_some() => math::call(it, b.math_fn().expect("a Math function"), args),
        _ => objects::call(it, b, callee, this, args, new_target),
    };
    it.pop_temps(mark);
    result
}

/// Set(`a`, "length", `v`) for array `a` from script (OrdinarySet, then
/// ArraySetLength, ECMA-262 §10.4.2.4): whether it was accepted; a
/// `RangeError` for an invalid length.
pub(crate) fn set_array_length(
    it: &mut Interp<'_, '_>,
    a: Value,
    v: Value,
) -> Result<bool, Thrown> {
    let k = props::PropKey::Name(it.intrinsics.length.get(it.s.nogc()).offset());
    props::set(it, a, k, v)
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
    // %Object% (§20.1.1) and Object.prototype's methods (§20.1.3); the
    // global `Object` is read back from Object.prototype.constructor.
    let object = new_builtin(s, tables, intr, Builtin::Object, "Object", 1, None)?;
    let (ov, opv) = (value_of(&object, s), value_of(&intr.object_prototype, s));
    // Object.prototype: not writable, enumerable or configurable
    // (§20.1.2.21).
    define_value(s, tables, &object, "prototype", opv, Attrs(0))?;
    define_value(s, tables, &intr.object_prototype, "constructor", ov, METHOD)?;
    for (b, name, length) in Builtin::OBJECT_FUNCTIONS {
        let f = new_builtin(s, tables, intr, b, name, length, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, &object, name, fv, METHOD)?;
    }
    for (b, name, length) in Builtin::OBJECT_PROTOTYPE_FUNCTIONS {
        let f = new_builtin(s, tables, intr, b, name, length, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, &intr.object_prototype, name, fv, METHOD)?;
    }
    // %Array% (§23.1.1) and Array.prototype's methods (§23.1.3); the
    // global `Array` is read back from Array.prototype.constructor.
    let array = new_builtin(s, tables, intr, Builtin::Array, "Array", 1, None)?;
    let (av, apv) = (value_of(&array, s), value_of(&intr.array_prototype, s));
    // Array.prototype: not writable, enumerable or configurable
    // (§23.1.2.4).
    define_value(s, tables, &array, "prototype", apv, Attrs(0))?;
    define_value(s, tables, &intr.array_prototype, "constructor", av, METHOD)?;
    for (b, name, length) in Builtin::ARRAY_FUNCTIONS {
        let f = new_builtin(s, tables, intr, b, name, length, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, &array, name, fv, METHOD)?;
    }
    for (b, name, length) in Builtin::ARRAY_PROTOTYPE_FUNCTIONS {
        let f = new_builtin(s, tables, intr, b, name, length, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, &intr.array_prototype, name, fv, METHOD)?;
    }
    intr.symbols = Some(symbol::make_intrinsics(s, tables, intr)?);
    symbol::define_species(s, tables, intr, &array)?;
    intr.primitives = Some(primitives::make_intrinsics(s, tables, intr)?);
    intr.iterators = Some(iterator::make_intrinsics(s, tables, intr)?);
    intr.generators = Some(generator::make_intrinsics(s, tables, intr)?);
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
    intr.throw_type_error = Some(make_throw_type_error(s, tables, intr)?);
    // Function.prototype's methods (§20.2.3; task 1.13b).
    function::install(s, tables, intr)
}

/// %ThrowTypeError% (§10.2.4.1): a built-in that throws a `TypeError`,
/// with `length` 0 and `name` "" (neither writable, enumerable nor
/// configurable), not extensible. Task 1.12d.
fn make_throw_type_error(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
) -> Result<Global<Object>, ()> {
    let f = new_builtin(s, tables, intr, Builtin::ThrowTypeError, "", 0, None)?;
    define_value(s, tables, &f, "length", Value::from_i32(0), Attrs(0))?;
    let empty = crate::string::atom(s, tables, "")
        .map_err(|_| ())?
        .bind(s.nogc());
    let empty = Value::string(HeapRef(empty.offset()));
    define_value(s, tables, &f, "name", empty, Attrs(0))?;
    s.scope(|n| {
        let o = n.root(f.get(n.nogc()));
        object::prevent_extensions(n, o).map_err(|_| ())
    })?;
    Ok(f)
}

/// Installs the built-in globals on the new global object `global`: the
/// error constructors, `String`, `Object`, `Array`, `Symbol`, `JSON`,
/// `Math`, `Promise` and the primitives' constructors and functions.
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
    primitives::install_globals(s, tables, intr, global)?;
    // `Object`: Object.prototype.constructor, which nothing has changed
    // yet.
    let object = {
        let nogc = s.nogc();
        let key = intr.constructor.get(nogc);
        match object::get_own(nogc, intr.object_prototype.get(nogc), key) {
            Some((PropertyValue::Data(v), _)) => v,
            _ => return Err(()),
        }
    };
    define_value(s, tables, global, "Object", object, METHOD)?;
    // `Array`: Array.prototype.constructor, likewise.
    let array = {
        let nogc = s.nogc();
        let key = intr.constructor.get(nogc);
        match object::get_own(nogc, intr.array_prototype.get(nogc), key) {
            Some((PropertyValue::Data(v), _)) => v,
            _ => return Err(()),
        }
    };
    define_value(s, tables, global, "Array", array, METHOD)?;
    let sym = intr.symbols.as_ref().ok_or(())?;
    let v = value_of(&sym.constructor, s);
    define_value(s, tables, global, "Symbol", v, METHOD)?;
    // `JSON` (§25.5; task 1.13i).
    json::install(s, tables, intr, global)?;
    // `Math` (§21.3; task 1.13h).
    math::install(s, tables, intr, global)?;
    // `Promise` (§27.2; task 1.14).
    let p = intr.promise.as_ref().ok_or(())?;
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

/// The offset of atom global `g`.
fn atom_of(it: &Interp<'_, '_>, g: &Global<JsString>) -> u32 {
    g.get(it.s.nogc()).offset()
}

/// ToString(`v`) (ECMA-262 §7.1.17) as code units.
fn to_string_units(it: &mut Interp<'_, '_>, v: Value) -> Result<Vec<u16>, Thrown> {
    props::to_string(it, v)
}

/// The string value of `units`, or a clean failure if it is too long.
fn checked_len(it: &mut Interp<'_, '_>, units: Vec<u16>) -> Result<Vec<u16>, Thrown> {
    if units.len() > MAX_STRING_UNITS {
        return it.fail();
    }
    Ok(units)
}

/// The conversions the interpreter's operators need (task 1.13d, D-074):
/// they can call script code (`valueOf`, `toString`,
/// `@@toPrimitive`), so the operands must be reachable (registers are).
pub(crate) mod convert {
    use ferrojs_bytecode::{Completion, Thrown};
    use ferrojs_value::Value;

    pub(crate) use super::props::Hint;
    use super::props::{self, PropKey};
    use crate::interp::Interp;

    /// ToPrimitive (§7.1.1).
    pub(crate) fn to_primitive(it: &mut Interp<'_, '_>, v: Value, hint: Hint) -> Completion {
        let mark = it.temps_mark();
        let r = props::to_primitive(it, v, hint);
        it.pop_temps(mark);
        r
    }

    /// ToNumber (§7.1.4).
    pub(crate) fn to_number(it: &mut Interp<'_, '_>, v: Value) -> Result<f64, Thrown> {
        let mark = it.temps_mark();
        let r = super::primitives::to_number(it, v);
        it.pop_temps(mark);
        r
    }

    /// ToString (§7.1.17), as code units.
    pub(crate) fn to_string(it: &mut Interp<'_, '_>, v: Value) -> Result<Vec<u16>, Thrown> {
        let mark = it.temps_mark();
        let r = props::to_string(it, v);
        it.pop_temps(mark);
        r
    }

    /// ToObject (§7.1.18).
    pub(crate) fn to_object(it: &mut Interp<'_, '_>, v: Value) -> Completion {
        let mark = it.temps_mark();
        let r = props::to_object(it, v);
        it.pop_temps(mark);
        r
    }

    /// ToPropertyKey (§7.1.19) for a key that is only looked up.
    pub(crate) fn to_lookup_key(
        it: &mut Interp<'_, '_>,
        v: Value,
    ) -> Result<props::LookupKey, Thrown> {
        let mark = it.temps_mark();
        let r = props::to_lookup_key(it, v);
        it.pop_temps(mark);
        r
    }

    /// ToPropertyKey (§7.1.19), as a [`PropKey`] (a name is an atom, which
    /// never dies; a symbol only the caller's operand may hold).
    pub(crate) fn to_prop_key(it: &mut Interp<'_, '_>, v: Value) -> Result<PropKey, Thrown> {
        let mark = it.temps_mark();
        let r = props::to_property_key(it, v);
        it.pop_temps(mark);
        r
    }

    /// A property key from ToPropertyKey (§7.1.19).
    pub(crate) enum Key {
        Index(u32),
        /// An atom's code units.
        Name(Vec<u16>),
        /// A symbol cell's offset.
        Symbol(u32),
    }

    /// ToPropertyKey (§7.1.19).
    pub(crate) fn to_property_key(it: &mut Interp<'_, '_>, v: Value) -> Result<Key, Thrown> {
        let mark = it.temps_mark();
        let r = props::to_property_key(it, v);
        it.pop_temps(mark);
        Ok(match r? {
            PropKey::Index(i) => Key::Index(i),
            PropKey::Symbol(s) => Key::Symbol(s),
            PropKey::Name(a) => {
                let nogc = it.s.nogc();
                let k = nogc.handle::<crate::JsString>(a).expect("a live atom");
                Key::Name(crate::string::units(nogc, k))
            }
        })
    }
}
