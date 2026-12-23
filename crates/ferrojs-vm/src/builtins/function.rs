//! `Function.prototype.call`, `apply`, `bind` and `toString` (ECMA-262
//! §20.2.3) and bound function exotic objects (§10.4.1); task 1.13b,
//! D-090 to D-093.
//!
//! `call` and `apply` never run here. Built-ins run without a frame
//! (D-064), so they can't call a script function; instead the
//! interpreter's call path hands any callee that isn't a closure to
//! [`unwrap_call`] first, which applies `call`, `apply` and bound
//! functions to the callee, `this` and the arguments until it reaches a
//! closure (which then gets an ordinary frame) or a host function or
//! other built-in (which runs as before). `f.call(o, x)` therefore costs
//! one frame, like `f(x)`, and a tail call through `call` stays a tail
//! call (D-090).
//!
//! A bound function is a host function object with the [`object::BOUND`]
//! header flag. Its internal word's high half is an environment cell
//! (traced like a closure's) holding the bound target, the bound `this`
//! and the bound arguments, in that order; its low half is 0 (D-091).

use std::collections::VecDeque;

use ferrojs_bytecode::{Completion, ErrorKind, Thrown};
use ferrojs_value::{HeapRef, Value};

use super::{atom_of, checked_len, Builtin, ErrorType};
use crate::interp::{
    builtin_of, cell_of, define_fixed, function_word, rooted, EnvCell, Interp, ENV_PARENT,
    ENV_SLOTS, FUNCTION_INLINE, MAX_ENV_SLOTS,
};
use crate::{elements, object, CellKind, JsString, Object, PropertyValue, RootedValue};

/// At most this many steps through `call`, `apply` and bound functions
/// for one call; more is a `RangeError`, like a call stack overflowing
/// (`apply.apply(apply, a)` with `a = [apply, a]` never reaches a
/// function otherwise).
const MAX_HOPS: u32 = 1 << 16;

/// At most this many arguments from one `apply` or bound function; more
/// is a `RangeError` (they could never fit on the frame stack anyway).
const MAX_ARGS: usize = 1 << 16;

/// At most this many argument values copied while unwrapping one call.
const MAX_COPIED: usize = 1 << 20;

/// The callee, `this` and arguments a call of `callee` with `this` and
/// `args` ends up making once `Function.prototype.call`,
/// `Function.prototype.apply` and bound functions are applied: a closure,
/// or a callee that [`Interp`]'s host call path handles (a host function,
/// another built-in, or a value that isn't callable).
pub(crate) fn unwrap_call(
    it: &mut Interp<'_, '_>,
    mut callee: Value,
    mut this: Value,
    args: Vec<Value>,
) -> Result<(Value, Value, Vec<Value>), Thrown> {
    // A deque: `call` takes from the front, bound arguments go in front.
    let mut args = VecDeque::from(args);
    let mut work = Work::default();
    loop {
        let nogc = it.s.nogc();
        let Some((flags, word)) = function_word(nogc, callee) else {
            return Ok((callee, this, args.into()));
        };
        if flags & object::CLOSURE != 0 {
            return Ok((callee, this, args.into()));
        }
        if flags & object::BOUND != 0 {
            work.hop(it, 0)?;
            // [[Call]] of a bound function (§10.4.1.1).
            // Step 1. Let target be F.[[BoundTargetFunction]].
            // Step 2. Let boundThis be F.[[BoundThis]].
            // Step 3. Let boundArgs be F.[[BoundArguments]].
            // Step 4. Let args be the list-concatenation of boundArgs and
            // argumentsList.
            let (target, bound_this) = prepend_bound(it, word, &mut args, &mut work)?;
            // Step 5. Return ? Call(target, boundThis, args).
            (callee, this) = (target, bound_this);
            continue;
        }
        match builtin_of(nogc, callee) {
            Some(Builtin::FunctionCall) => {
                work.hop(it, 0)?;
                // Function.prototype.call(thisArg, ...args) (§20.2.3.3).
                // Step 1. Let func be the this value.
                let func = this;
                // Step 2. If IsCallable(func) is false, throw a TypeError.
                if function_word(it.s.nogc(), func).is_none() {
                    return Err(not_callable(it, "Function.prototype.call"));
                }
                // Step 3. Perform PrepareForTailCall(): this hop replaces
                // the call. Step 4. Return ? Call(func, thisArg, args).
                let this_arg = args.pop_front().unwrap_or(Value::UNDEFINED);
                (callee, this) = (func, this_arg);
            }
            Some(Builtin::FunctionApply) => {
                work.hop(it, 0)?;
                // Function.prototype.apply(thisArg, argArray) (§20.2.3.1).
                // Step 1. Let func be the this value.
                let func = this;
                // Step 2. If IsCallable(func) is false, throw a TypeError.
                if function_word(it.s.nogc(), func).is_none() {
                    return Err(not_callable(it, "Function.prototype.apply"));
                }
                let this_arg = args.front().copied().unwrap_or(Value::UNDEFINED);
                let arg_array = args.get(1).copied().unwrap_or(Value::UNDEFINED);
                let list = if arg_array.is_nullish() {
                    // Step 3. If argArray is either undefined or null:
                    // PrepareForTailCall(); return ? Call(func, thisArg).
                    Vec::new()
                } else {
                    // Step 4. Let argList be ?
                    // CreateListFromArrayLike(argArray).
                    list_from_array_like(it, arg_array, &mut work)?
                };
                // Step 5. Perform PrepareForTailCall(). Step 6. Return ?
                // Call(func, thisArg, argList).
                (callee, this, args) = (func, this_arg, VecDeque::from(list));
            }
            _ => return Ok((callee, this, args.into())),
        }
    }
}

/// How much one call has done unwrapping `call`, `apply` and bound
/// functions: hops and argument values copied. Over the limits is a
/// `RangeError` (a cycle such as `apply.apply(apply, a)` with
/// `a[1] = a` never ends otherwise), and every hop polls the interrupt
/// flag so the watchdog can stop a long chain.
#[derive(Default)]
struct Work {
    hops: u32,
    values: usize,
}

impl Work {
    /// Counts one hop that copies `values` argument values.
    fn hop(&mut self, it: &mut Interp<'_, '_>, values: usize) -> Result<(), Thrown> {
        it.poll_interrupt()?;
        self.hops += 1;
        self.copy(it, values)?;
        if self.hops > MAX_HOPS {
            return Err(it.error(ErrorKind::StackOverflow));
        }
        Ok(())
    }

    /// Counts `values` more argument values copied.
    fn copy(&mut self, it: &mut Interp<'_, '_>, values: usize) -> Result<(), Thrown> {
        self.values = self.values.saturating_add(values);
        if self.values > MAX_COPIED {
            return Err(it.error(ErrorKind::StackOverflow));
        }
        Ok(())
    }
}

/// Puts bound function `word`'s bound arguments in front of `args` and
/// returns its target and bound `this`.
fn prepend_bound(
    it: &mut Interp<'_, '_>,
    word: u64,
    args: &mut VecDeque<Value>,
    work: &mut Work,
) -> Result<(Value, Value), Thrown> {
    let e = bound_cell(it, word);
    let count = (it.s.nogc().read_u64(e_cell(it, e), 0) >> 32) as u32;
    let bound = count.saturating_sub(2) as usize;
    if bound.saturating_add(args.len()) > MAX_ARGS {
        return Err(it.error(ErrorKind::StackOverflow));
    }
    work.copy(it, bound)?;
    let nogc = it.s.nogc();
    let cell = e_cell(it, e);
    let value =
        |i: u32| Value::from_bits_checked(nogc.read_u64(cell, ENV_SLOTS + 8 * i)).expect("a value");
    for i in (2..count).rev() {
        args.push_front(value(i));
    }
    Ok((value(0), value(1)))
}

/// The callee and arguments `new callee(...args)` ends up constructing
/// once bound functions are applied ([[Construct]] of a bound function,
/// §10.4.1.2); `new.target` is then that callee. Anything that isn't a
/// bound function is returned as it is.
pub(crate) fn unwrap_construct(
    it: &mut Interp<'_, '_>,
    mut callee: Value,
    args: Vec<Value>,
) -> Result<(Value, Vec<Value>), Thrown> {
    if bound_word(it, callee).is_none() {
        return Ok((callee, args));
    }
    let mut args = VecDeque::from(args);
    let mut work = Work::default();
    while let Some(word) = bound_word(it, callee) {
        work.hop(it, 0)?;
        // Step 1. Let target be F.[[BoundTargetFunction]].
        // Step 2. Assert: IsConstructor(target) is true: the caller checks
        // the final target (a bound function is a constructor exactly when
        // its target is).
        // Step 3. Let boundArgs be F.[[BoundArguments]].
        // Step 4. Let args be the list-concatenation of boundArgs and
        // argumentsList.
        let (target, _) = prepend_bound(it, word, &mut args, &mut work)?;
        // Step 5. If SameValue(F, newTarget) is true, set newTarget to
        // target: `new` passes the callee itself, so newTarget follows the
        // target all the way down. Step 6. Return ? Construct(target, args,
        // newTarget).
        callee = target;
    }
    Ok((callee, args.into()))
}

/// The bound target at the end of a chain of bound functions starting at
/// `f`, or `f` itself (OrdinaryHasInstance step 2, §7.3.21).
pub(crate) fn bound_target(it: &Interp<'_, '_>, mut f: Value) -> Value {
    // A bound function's target is made before it, so the chain is
    // finite (and the walk linear in its length; no interrupt poll).
    while let Some(word) = bound_word(it, f) {
        let nogc = it.s.nogc();
        let cell = e_cell(it, bound_cell(it, word));
        f = Value::from_bits_checked(nogc.read_u64(cell, ENV_SLOTS)).expect("a value");
    }
    f
}

/// The offset of bound function `word`'s environment cell.
fn bound_cell(_it: &Interp<'_, '_>, word: u64) -> u32 {
    (word >> 32) as u32
}

/// The environment cell at offset `e`.
fn e_cell<'a>(it: &'a Interp<'_, '_>, e: u32) -> ferrojs_core::Gc<'a, EnvCell> {
    it.s.nogc()
        .handle::<EnvCell>(e)
        .expect("a bound function holds its environment cell")
}

/// Bound function `f`'s internal word, if `f` is one.
fn bound_word(it: &Interp<'_, '_>, f: Value) -> Option<u64> {
    match function_word(it.s.nogc(), f)? {
        (flags, word) if flags & object::BOUND != 0 => Some(word),
        _ => None,
    }
}

fn not_callable(it: &mut Interp<'_, '_>, what: &str) -> Thrown {
    let message = format!("{what} called on a value that is not a function");
    it.throw_error(ErrorType::Type, &message)
}

/// CreateListFromArrayLike(`v`) (§7.3.18), for `v` neither `undefined`
/// nor `null`.
fn list_from_array_like(
    it: &mut Interp<'_, '_>,
    v: Value,
    work: &mut Work,
) -> Result<Vec<Value>, Thrown> {
    // Step 1. If obj is not an Object, throw a TypeError.
    if cell_of::<Object>(it.s.nogc(), v, CellKind::Object).is_none() {
        return Err(it.throw_error(
            ErrorType::Type,
            "Function.prototype.apply: the argument list is not an object",
        ));
    }
    // Step 2. Let len be ? LengthOfArrayLike(obj).
    let len = length_of_array_like(it, v)?;
    if len > MAX_ARGS as f64 {
        return Err(it.error(ErrorKind::StackOverflow));
    }
    work.copy(it, len as usize)?;
    // Steps 3-5: Get(obj, ! ToString(index)) for each index below len.
    // Elements hold only data properties (an index key always goes to the
    // elements store), so no getter can run and nothing allocates.
    // A missing index walks the prototype chain, which can be long: the
    // interrupt flag is polled every `POLL_EVERY` elements (review of
    // 1.13b).
    const POLL_EVERY: u32 = 4096;
    let len = len as u32;
    let mut list = Vec::with_capacity(len as usize);
    let mut i = 0;
    while i < len {
        it.poll_interrupt()?;
        let end = len.min(i.saturating_add(POLL_EVERY));
        let nogc = it.s.nogc();
        let o = cell_of::<Object>(nogc, v, CellKind::Object).expect("checked above");
        list.extend((i..end).map(|k| elements::get(nogc, o, k)));
        i = end;
    }
    // Step 6. Return list.
    Ok(list)
}

/// LengthOfArrayLike(`v`) (§7.3.19): ToLength(? Get(obj, "length")).
fn length_of_array_like(it: &mut Interp<'_, '_>, v: Value) -> Result<f64, Thrown> {
    let nogc = it.s.nogc();
    let key = it.intrinsics.length.get(nogc);
    // Get(obj, "length"), with an array's own `length` (which isn't a
    // shape property) found where it sits on the prototype chain.
    let mut cur = cell_of::<Object>(nogc, v, CellKind::Object);
    let mut found = None;
    while let Some(o) = cur {
        if elements::is_array(nogc, o) {
            found = Some(PropertyValue::Data(Value::number(f64::from(
                elements::length(nogc, o),
            ))));
            break;
        }
        if let Some((p, _)) = object::get_own(nogc, o, key) {
            found = Some(p);
            break;
        }
        cur = object::prototype(nogc, o);
    }
    let len = match found {
        None => Value::UNDEFINED,
        Some(PropertyValue::Data(v)) => v,
        Some(PropertyValue::Accessor { get, .. }) if get.is_undefined() => Value::UNDEFINED,
        // A getter would run script code: a clean failure for now.
        Some(PropertyValue::Accessor { .. }) => return it.fail(),
    };
    // ToLength (§7.1.20): ToNumber, which needs ToPrimitive for objects
    // (1.13d) and fails cleanly on them until then.
    let Some(x) = it.num(len) else {
        return it.fail();
    };
    Ok(to_length(x))
}

/// ToLength of a number (§7.1.20): ToIntegerOrInfinity, clamped to
/// 0..=2^53-1.
fn to_length(x: f64) -> f64 {
    let n = to_integer_or_infinity(x);
    n.clamp(0.0, 9_007_199_254_740_991.0)
}

/// ToIntegerOrInfinity of a number (§7.1.5).
fn to_integer_or_infinity(x: f64) -> f64 {
    if x.is_nan() {
        0.0
    } else {
        // Truncation keeps infinities; `+ 0.0` turns -0 into +0.
        x.trunc() + 0.0
    }
}

/// `Function.prototype.bind(thisArg, ...args)` (§20.2.3.2).
///
/// The target's `length` and `name` are read before the bound function
/// is allocated instead of after: a getter on either fails cleanly here
/// (no script code can run), so the order can't be observed.
pub(super) fn bind(it: &mut Interp<'_, '_>, this: Value, args: &[Value]) -> Completion {
    // Step 1. Let Target be the this value.
    let target = this;
    // Step 2. If IsCallable(Target) is false, throw a TypeError.
    if function_word(it.s.nogc(), target).is_none() {
        return Err(not_callable(it, "Function.prototype.bind"));
    }
    let bound_this = args.first().copied().unwrap_or(Value::UNDEFINED);
    let bound_args = args.get(1..).unwrap_or(&[]);
    // Step 4. Let L be 0.
    let mut l = 0.0;
    // Step 5. Let targetHasLength be ? HasOwnProperty(Target, "length").
    let nogc = it.s.nogc();
    let t = cell_of::<Object>(nogc, target, CellKind::Object).expect("a function object");
    let length_key = it.intrinsics.length.get(nogc);
    if object::get_own(nogc, t, length_key).is_some() {
        // Step 6a. Let targetLen be ? Get(Target, "length").
        let key = atom_of(it, &it.intrinsics.length);
        let target_len = get(it, target, key)?;
        // Step 6b. If targetLen is a Number:
        if let Some(n) = target_len.as_number() {
            l = if n == f64::INFINITY {
                // Step 6b.i. +∞: L is +∞.
                f64::INFINITY
            } else if n == f64::NEG_INFINITY {
                // Step 6b.ii. -∞: L is 0.
                0.0
            } else {
                // Step 6b.iii. L = max(ToIntegerOrInfinity(targetLen) -
                // argCount, 0).
                let arg_count = bound_args.len() as f64;
                (to_integer_or_infinity(n) - arg_count).max(0.0)
            };
        }
    }
    // Step 8. Let targetName be ? Get(Target, "name").
    let key = atom_of(it, &it.intrinsics.name);
    let target_name = get(it, target, key)?;
    // Step 9. If targetName is not a String, set targetName to "".
    let mut name: Vec<u16> = "bound ".encode_utf16().collect();
    if target_name.is_string() {
        match it.text(target_name) {
            Some(units) => name.extend(units),
            None => return it.fail(),
        }
    }
    let name = checked_len(it, name)?;
    // Step 3. Let F be ? BoundFunctionCreate(Target, thisArg, args).
    // Step 7. Perform SetFunctionLength(F, L). Step 10. Perform
    // SetFunctionName(F, targetName, "bound"). Step 11. Return F.
    bound_function_create(it, target, bound_this, bound_args, l, &name)
}

/// BoundFunctionCreate(`target`, `bound_this`, `bound_args`) (§10.4.1.3)
/// with its `length` (`length`) and `name` (`name`) defined.
fn bound_function_create(
    it: &mut Interp<'_, '_>,
    target: Value,
    bound_this: Value,
    bound_args: &[Value],
    length: f64,
    name: &[u16],
) -> Completion {
    let count = bound_args.len() + 2;
    if count > MAX_ENV_SLOTS as usize || count > MAX_ARGS {
        return Err(it.error(ErrorKind::StackOverflow));
    }
    let count = count as u32;
    // Step 1. Let proto be ? targetFunction.[[GetPrototypeOf]]().
    let nogc = it.s.nogc();
    let t = cell_of::<Object>(nogc, target, CellKind::Object).expect("a function object");
    let Some(proto) = object::prototype(nogc, t).map(|p| p.offset()) else {
        // A function with a null prototype can only be made once
        // `Object.setPrototypeOf` exists (1.13a); function objects are
        // allocated with a prototype object, so this fails cleanly.
        return it.fail();
    };
    let tables = &mut *it.tables;
    let intr = it.intrinsics;
    let made = it.s.scope(|n| -> Result<u32, ()> {
        // Everything read before the allocations is rooted first.
        let mut parts = Vec::with_capacity(count as usize);
        for &v in [target, bound_this].iter().chain(bound_args) {
            parts.push(rooted(n, v).ok_or(())?);
        }
        let proto = n.nogc().handle::<Object>(proto).ok_or(())?;
        let proto = n.root(proto);
        // Steps 7-9: the bound target, this and arguments, in an
        // environment cell (no parent).
        let e = n
            .alloc::<EnvCell>(ENV_SLOTS + 8 * count)
            .map_err(|_| ())?
            .bind(n.nogc());
        let nogc = n.nogc();
        nogc.write_u64(e, 0, CellKind::Env as u64 | (u64::from(count) << 32));
        nogc.write_ref(e, ENV_PARENT, None::<ferrojs_core::Gc<'_, EnvCell>>);
        for (i, p) in parts.into_iter().enumerate() {
            let (bits, referent) = p.resolve(nogc);
            nogc.write_value_bits(e, ENV_SLOTS + 8 * i as u32, bits, referent);
        }
        let e = n.root(e);
        // Steps 3-6: a function object (with [[Call]], and [[Construct]]
        // exactly when the target has it, which the call path checks on
        // the target) whose prototype is proto.
        let f = object::new_function_object(n, tables, proto, FUNCTION_INLINE, object::HOST)
            .map_err(|_| ())?
            .bind(n.nogc());
        let nogc = n.nogc();
        object::set_bound(nogc, f);
        let at = object::internal_word(nogc, f);
        nogc.write_u32(f, at, 0);
        nogc.write_ref(f, at + 4, Some(e.get(nogc)));
        let f = n.root(f);
        // SetFunctionLength(F, L) (§10.2.10).
        let key = n.root(intr.length.get(n.nogc()));
        define_fixed(n, f, key, RootedValue::Primitive(Value::number(length)))?;
        // SetFunctionName(F, targetName, "bound") (§10.2.9).
        let s = crate::string::alloc_units(n, name)
            .map_err(|_| ())?
            .bind(n.nogc());
        let s = n.root(s);
        let key = n.root(intr.name.get(n.nogc()));
        define_fixed(n, f, key, RootedValue::String(s))?;
        Ok(f.get(n.nogc()).offset())
    });
    match made {
        Ok(f) => Ok(Value::object(HeapRef(f))),
        Err(()) => Err(it.out_of_memory()),
    }
}

/// `Function.prototype.toString()` (§20.2.3.5).
pub(super) fn to_string(it: &mut Interp<'_, '_>, this: Value) -> Completion {
    let units = source_units(it, this)?;
    it.make_string(&units)
}

/// The steps of `Function.prototype.toString` with `this` = `func`, as
/// code units.
pub(super) fn source_units(it: &mut Interp<'_, '_>, func: Value) -> Result<Vec<u16>, Thrown> {
    // Step 1. Let func be the this value.
    let nogc = it.s.nogc();
    let Some((flags, _)) = function_word(nogc, func) else {
        // Step 5. Throw a TypeError.
        return Err(it.throw_error(
            ErrorType::Type,
            "Function.prototype.toString called on a value that is not a function",
        ));
    };
    // Step 2. A function with [[SourceText]] returns its source text: the
    // compiler doesn't keep source text yet (D-093), so script functions
    // take step 4's form too, with their name.
    // Step 3. A built-in function object: NativeFunction syntax whose
    // name portion is the initial value of its `name`.
    // Step 4. Any other callable object: NativeFunction syntax.
    let name: Vec<u16> = if let Some(b) = builtin_of(nogc, func) {
        b.name().encode_utf16().collect()
    } else if flags & object::CLOSURE != 0 {
        own_string_name(it, func).unwrap_or_default()
    } else {
        // Host functions, `Function.prototype` and bound functions.
        Vec::new()
    };
    let mut out: Vec<u16> = "function ".encode_utf16().collect();
    if is_identifier_name(&name) {
        out.extend(name);
    }
    out.extend("() { [native code] }".encode_utf16());
    Ok(out)
}

/// The function's own `name` data property, if it is a string.
fn own_string_name(it: &Interp<'_, '_>, f: Value) -> Option<Vec<u16>> {
    let nogc = it.s.nogc();
    let o = cell_of::<Object>(nogc, f, CellKind::Object)?;
    let key = nogc.handle::<JsString>(atom_of(it, &it.intrinsics.name))?;
    match object::get_own(nogc, o, key)? {
        (PropertyValue::Data(v), _) if v.is_string() => it.text(v),
        _ => None,
    }
}

/// Whether `units` is a non-empty ASCII IdentifierName (the only names
/// written into NativeFunction text; others are left out, which the
/// syntax allows).
fn is_identifier_name(units: &[u16]) -> bool {
    let ok = |u: u16, first: bool| {
        u < 128 && {
            let c = u as u8 as char;
            c == '$' || c == '_' || c.is_ascii_alphabetic() || (!first && c.is_ascii_digit())
        }
    };
    !units.is_empty() && units.iter().enumerate().all(|(i, &u)| ok(u, i == 0))
}

/// Defines `call`, `apply`, `bind` and `toString` on
/// `Function.prototype` (§20.2.3).
pub(super) fn install(
    s: &mut ferrojs_core::gc::Scope<'_>,
    tables: &mut crate::Tables,
    intr: &crate::interp::Intrinsics,
) -> Result<(), ()> {
    for (b, name, length) in [
        (Builtin::FunctionApply, "apply", 2),
        (Builtin::FunctionBind, "bind", 1),
        (Builtin::FunctionCall, "call", 1),
        (Builtin::FunctionToString, "toString", 0),
    ] {
        let f = super::new_builtin(s, tables, intr, b, name, length, None)?;
        let v = super::value_of(&f, s);
        super::define_value(s, tables, &intr.function_prototype, name, v, super::METHOD)?;
    }
    Ok(())
}

/// Get(`o`, `key`) for an ordinary object `o` and a key that is never an
/// array index or an array's `length`. A getter would have to run script
/// code while this module holds values no root reaches (bound and spread
/// argument lists): a clean failure for now (D-094).
fn get(it: &mut Interp<'_, '_>, o: Value, key: u32) -> Completion {
    let found = {
        let nogc = it.s.nogc();
        let Some(key) = nogc.handle::<crate::JsString>(key) else {
            return Ok(Value::UNDEFINED);
        };
        let mut cur = cell_of::<Object>(nogc, o, CellKind::Object);
        let mut found = None;
        while let Some(obj) = cur {
            if let Some((v, _)) = object::get_own(nogc, obj, key) {
                found = Some(v);
                break;
            }
            cur = object::prototype(nogc, obj);
        }
        found
    };
    match found {
        None => Ok(Value::UNDEFINED),
        Some(PropertyValue::Data(v)) => Ok(v),
        Some(PropertyValue::Accessor { get, .. }) if get.is_undefined() => Ok(Value::UNDEFINED),
        Some(PropertyValue::Accessor { .. }) => it.fail(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_names() {
        let u = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        assert!(is_identifier_name(&u("f")));
        assert!(is_identifier_name(&u("$_a1")));
        assert!(!is_identifier_name(&u("")));
        assert!(!is_identifier_name(&u("1a")));
        assert!(!is_identifier_name(&u("bound f")));
        assert!(!is_identifier_name(&u("get x")));
        assert!(!is_identifier_name(&u("é")));
    }

    #[test]
    fn lengths() {
        assert_eq!(to_length(f64::NAN), 0.0);
        assert_eq!(to_length(-3.5), 0.0);
        assert_eq!(to_length(2.9), 2.0);
        assert_eq!(to_length(f64::INFINITY), 9_007_199_254_740_991.0);
        assert!(to_integer_or_infinity(-0.5).is_sign_positive());
        assert_eq!(to_integer_or_infinity(f64::NEG_INFINITY), f64::NEG_INFINITY);
    }
}
