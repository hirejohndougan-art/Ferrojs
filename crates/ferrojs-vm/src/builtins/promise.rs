//! `Promise` (ECMA-262 §27.2) and the promise jobs (§27.2.2), task 1.14.
//!
//! A promise is an ordinary object with internal slots (D-110): its
//! state, result, two reaction lists and the handled flag. Reactions,
//! jobs and the state the anonymous built-in functions capture
//! (resolving functions, NewPromiseCapability's executor, `finally`'s
//! helpers) are objects with internal slots too, never visible to
//! script code; the internal slot tag says which kind each is.
//!
//! Built-ins call script code through [`Interp::call_value`] (D-111).
//! Everything a built-in needs after a call or an allocation is kept
//! in frame stack temporaries ([`Interp::push_temp`]); [`call`] pushes
//! the callee, `this` and the arguments on entry and drops them all on
//! exit. Rust locals that copy a value reachable some other way (a
//! promise held in a temporary, a reaction reachable from its job) are
//! used after allocations too: sound only because the collector doesn't
//! move cells (Phase 1); a moving collector must revisit this file.
//!
//! Jobs go to the host's queue (D-008, D-112): the record stays in the
//! engine's job table and the host gets its id; [`run_job`] runs one.
//!
//! Not here yet: `Promise.all`, `allSettled`, `any` and `race` (they
//! need iterators, 1.12c). HostPromiseRejectionTracker does nothing
//! (D-114).

use ferrojs_bytecode::{Completion, ErrorKind, Thrown};
use ferrojs_core::gc::{Global, Scope};
use ferrojs_value::{HeapRef, Value};

use super::props::{self, is_callable, PropKey};
use super::symbol::{define_species, define_to_string_tag, well_known_key};
use super::{define_value, error, new_builtin, value_of, Builtin, ErrorType, WellKnown, METHOD};
use crate::host::JobId;
use crate::interp::{cell_of, define_fixed, Interp, Intrinsics, Outcome, Resume};
use crate::object::tag;
use crate::shape::Attrs;
use crate::{object, CellKind, JsString, Object, RootedValue, Tables};

/// `%Promise%` and `%Promise.prototype%`.
pub(crate) struct PromiseIntrinsics {
    pub(crate) constructor: Global<Object>,
    pub(crate) prototype: Global<Object>,
    /// The atom "then", looked up on every resolution with an object.
    then: Global<JsString>,
}

// Internal slot tags (what kind of internal object it is) and their
// slots.

/// A promise: [[PromiseState]], [[PromiseResult]], the two reaction
/// lists (newest first, linked through the reactions), [[PromiseIsHandled]].
const PROMISE: u32 = tag::PROMISE;
const STATE: u32 = 0;
const RESULT: u32 = 1;
const FULFILL_REACTIONS: u32 = 2;
const REJECT_REACTIONS: u32 = 3;
const IS_HANDLED: u32 = 4;
const PROMISE_SLOTS: u32 = 5;

const PENDING: i32 = 0;
const FULFILLED: i32 = 1;
const REJECTED: i32 = 2;

/// A resolve or reject function: [[Promise]], [[AlreadyResolved]].
const RESOLVING: u32 = tag::RESOLVING;
/// The shared [[AlreadyResolved]] record: one boolean.
const ALREADY: u32 = tag::ALREADY_RESOLVED;
/// NewPromiseCapability's executor: the resolve and reject functions it
/// was given (`undefined` until then).
const EXECUTOR: u32 = tag::CAPABILITY_EXECUTOR;
/// A PromiseReaction record: the capability's promise, resolve and
/// reject (all `undefined` for none), whether it is a fulfill reaction,
/// the handler (`undefined` for empty), and the next reaction (slots 0
/// to 5; the promise, slot 0, is only read through the job).
const REACTION: u32 = tag::PROMISE_REACTION;
const R_RESOLVE: u32 = 1;
const R_REJECT: u32 = 2;
const R_FULFILL: u32 = 3;
const R_HANDLER: u32 = 4;
const R_NEXT: u32 = 5;
/// `finally`'s Then Finally and Catch Finally: onFinally and C.
const FINALLY: u32 = tag::FINALLY;
/// A value thunk or thrower: the value.
const THUNK: u32 = tag::THUNK;
/// A PromiseReactionJob: the reaction and the argument.
const REACTION_JOB: u32 = tag::REACTION_JOB;
/// A PromiseResolveThenableJob: the promise, the thenable and its
/// `then`.
const THENABLE_JOB: u32 = tag::THENABLE_JOB;

/// Frame stack temporaries `trigger_reactions` pushes.
const TRIGGER_TEMPS: u32 = 2;
/// Temporaries a resolution needs before it settles or queues a job
/// (`resolve_promise_inner` pushes three; settling reserves its own).
const RESOLVE_TEMPS: u32 = 3 + TRIGGER_TEMPS;

/// An Await Fulfilled or Await Rejected function: the async function's
/// frame object (task 1.12g).
const AWAIT: u32 = tag::AWAIT;

/// Inline slots of a built-in function (`length`, `name`, one more).
const FUNCTION_INLINE: u32 = 3;

/// A resolving promise capability: three temporaries.
#[derive(Clone, Copy)]
struct Capability {
    promise: u32,
    resolve: u32,
    reject: u32,
}

/// `Promise.prototype`'s methods (§27.2.5), with their `length`s.
pub(super) const METHODS: [(Builtin, &str, u32); 3] = [
    (Builtin::PromiseThen, "then", 2),
    (Builtin::PromiseCatch, "catch", 1),
    (Builtin::PromiseFinally, "finally", 1),
];

/// `Promise`'s own functions (§27.2.4).
pub(super) const STATICS: [(Builtin, &str, u32); 4] = [
    (Builtin::PromiseReject, "reject", 1),
    (Builtin::PromiseResolve, "resolve", 1),
    (Builtin::PromiseTry, "try", 1),
    (Builtin::PromiseWithResolvers, "withResolvers", 0),
];

/// Makes `%Promise%` and `%Promise.prototype%` with their properties.
pub(super) fn make_intrinsics(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
) -> Result<PromiseIntrinsics, ()> {
    let prototype = s.scope(|n| -> Result<Global<Object>, ()> {
        let p = n.root(intr.object_prototype.get(n.nogc()));
        let o = object::new_object(n, tables, Some(p), object::DEFAULT_INLINE)
            .map_err(|_| ())?
            .bind(n.nogc());
        Ok(n.nogc().global(o))
    })?;
    let constructor = new_builtin(s, tables, intr, Builtin::Promise, "Promise", 1, None)?;
    // Promise.prototype: not writable, enumerable or configurable
    // (§27.2.4.4); Promise.prototype.constructor (§27.2.5.2).
    let (cv, pv) = (value_of(&constructor, s), value_of(&prototype, s));
    define_value(s, tables, &constructor, "prototype", pv, Attrs(0))?;
    define_value(s, tables, &prototype, "constructor", cv, METHOD)?;
    for (b, name, length) in METHODS {
        let f = new_builtin(s, tables, intr, b, name, length, None)?;
        let v = value_of(&f, s);
        define_value(s, tables, &prototype, name, v, METHOD)?;
    }
    for (b, name, length) in STATICS {
        let f = new_builtin(s, tables, intr, b, name, length, None)?;
        let v = value_of(&f, s);
        define_value(s, tables, &constructor, name, v, METHOD)?;
    }
    // Promise.prototype[@@toStringTag] (§27.2.5.5) and
    // Promise[@@species] (§27.2.4.9).
    define_to_string_tag(s, tables, intr, &prototype, "Promise")?;
    define_species(s, tables, intr, &constructor)?;
    // Keys looked up later without allocating ("then", "resolve" and
    // "reject" are interned above).
    let _ = crate::string::atom(s, tables, "promise")
        .map_err(|_| ())?
        .bind(s.nogc());
    let then = crate::string::atom(s, tables, "then")
        .map_err(|_| ())?
        .bind(s.nogc());
    let then = s.nogc().global(then);
    Ok(PromiseIntrinsics {
        constructor,
        prototype,
        then,
    })
}

/// Runs Promise built-in `b`. The callee, `this` and the arguments stay
/// in temporaries for the whole call.
pub(super) fn call(
    it: &mut Interp<'_, '_>,
    b: Builtin,
    callee: Value,
    this: Value,
    args: &[Value],
    new_target: Value,
) -> Completion {
    let mark = it.temps_mark();
    let r = keep_and_call(it, b, callee, this, args, new_target);
    it.pop_temps(mark);
    r
}

fn keep_and_call(
    it: &mut Interp<'_, '_>,
    b: Builtin,
    callee: Value,
    this: Value,
    args: &[Value],
    new_target: Value,
) -> Completion {
    it.push_temp(callee)?;
    it.push_temp(this)?;
    it.push_temp(new_target)?;
    for &a in args {
        it.push_temp(a)?;
    }
    let arg = |i: usize| args.get(i).copied().unwrap_or(Value::UNDEFINED);
    match b {
        Builtin::Promise => construct(it, arg(0), new_target),
        Builtin::PromiseThen => then(it, this, arg(0), arg(1)),
        Builtin::PromiseCatch => {
            // §27.2.5.1: Return ? Invoke(promise, "then", « undefined,
            // onRejected »).
            invoke(it, this, "then", &[Value::UNDEFINED, arg(0)])
        }
        Builtin::PromiseFinally => finally(it, this, arg(0)),
        Builtin::PromiseResolve => {
            // §27.2.4.7 Step 1-2. If C is not an Object, throw a
            // TypeError. Step 3.
            if !is_object(it, this) {
                return Err(type_error(it, "Promise.resolve called on a non-object"));
            }
            promise_resolve(it, this, arg(0))
        }
        Builtin::PromiseReject => {
            // §27.2.4.6 Step 1-2.
            let cap = new_promise_capability(it, this)?;
            // Step 3.
            let reject = it.temp(cap.reject);
            call_kept(it, reject, Value::UNDEFINED, &[arg(0)])?;
            // Step 4.
            Ok(it.temp(cap.promise))
        }
        Builtin::PromiseWithResolvers => with_resolvers(it, this),
        Builtin::PromiseTry => promise_try(it, this, args),
        Builtin::ResolveFunction => resolve_function(it, callee, arg(0)),
        Builtin::RejectFunction => reject_function(it, callee, arg(0)),
        Builtin::CapabilityExecutor => capability_executor(it, callee, arg(0), arg(1)),
        Builtin::ThenFinally | Builtin::CatchFinally => {
            finally_function(it, callee, arg(0), b == Builtin::ThenFinally)
        }
        Builtin::ValueThunk => Ok(slot(it, callee, THUNK, 0)),
        Builtin::Thrower => {
            let v = slot(it, callee, THUNK, 0);
            Err(it.throw_value(v))
        }
        // §27.7.5.3 steps 3.a-e and 5.a-e: resume the async function with
        // a normal or a throw completion; return undefined.
        Builtin::AwaitFulfilled => {
            let gen = slot(it, callee, AWAIT, 0);
            it.async_resume(gen, Resume::Next, arg(0))
        }
        Builtin::AwaitRejected => {
            let gen = slot(it, callee, AWAIT, 0);
            it.async_resume(gen, Resume::Throw, arg(0))
        }
        _ => unreachable!("not a Promise built-in: {b:?}"),
    }
}

// ---------------------------------------------------------------------
// Small helpers.

/// Call(`f`, `this`, `args`) with all of them kept in temporaries for
/// the call ([`Interp::call_value`] leaves that to its caller).
fn call_kept(it: &mut Interp<'_, '_>, f: Value, this: Value, args: &[Value]) -> Completion {
    let mark = it.temps_mark();
    let r = keep_all(it, &[f, this], args).and_then(|()| it.call_value(f, this, args));
    it.pop_temps(mark);
    r
}

/// Construct(`c`, `args`), likewise.
fn construct_kept(it: &mut Interp<'_, '_>, c: Value, args: &[Value]) -> Completion {
    let mark = it.temps_mark();
    let r = keep_all(it, &[c], args).and_then(|()| it.construct_value(c, args));
    it.pop_temps(mark);
    r
}

fn keep_all(it: &mut Interp<'_, '_>, a: &[Value], b: &[Value]) -> Result<(), Thrown> {
    a.iter().chain(b).try_for_each(|&v| props::keep(it, v))
}

fn is_object(it: &Interp<'_, '_>, v: Value) -> bool {
    cell_of::<Object>(it.s.nogc(), v, CellKind::Object).is_some()
}

/// IsPromise(`v`) (§27.2.1.6): an object with a [[PromiseState]] slot.
pub(crate) fn is_promise(it: &Interp<'_, '_>, v: Value) -> bool {
    cell_of::<Object>(it.s.nogc(), v, CellKind::Object)
        .and_then(|o| object::internals(it.s.nogc(), o))
        .is_some_and(|(tag, _, _)| tag == PROMISE)
}

/// Internal slot `i` of internal object `v` (tagged `tag`).
fn slot(it: &Interp<'_, '_>, v: Value, tag: u32, i: u32) -> Value {
    let nogc = it.s.nogc();
    let o = cell_of::<Object>(nogc, v, CellKind::Object).expect("an internal object");
    object::internal_get(nogc, o, tag, i).expect("an internal slot")
}

fn set_slot(it: &Interp<'_, '_>, v: Value, tag: u32, i: u32, x: Value) {
    let nogc = it.s.nogc();
    let o = cell_of::<Object>(nogc, v, CellKind::Object).expect("an internal object");
    object::internal_set(nogc, o, tag, i, x);
}

fn type_error(it: &mut Interp<'_, '_>, message: &str) -> Thrown {
    it.throw_error(ErrorType::Type, message)
}

/// The completion of `r`: `Ok(Ok(v))` normal, `Ok(Err(e))` a throw
/// (taken), `Err` one that can't be caught (termination, out of memory).
fn completion(it: &mut Interp<'_, '_>, r: Completion) -> Result<Result<Value, Value>, Thrown> {
    match r {
        Ok(v) => Ok(Ok(v)),
        Err(Thrown) => it.take_exception().map(Err).ok_or(Thrown),
    }
}

/// A new internal object tagged `tag` holding `values` (each kept
/// reachable by the caller), prototype `null`.
fn new_internal(it: &mut Interp<'_, '_>, tag: u32, values: &[Value]) -> Completion {
    let tables = &mut *it.tables;
    let count = values.len() as u32;
    let made = it.s.scope(|n| {
        object::new_object_with_internals(n, tables, None, 0, 0, tag, count)
            .map(|o| o.bind(n.nogc()).offset())
    });
    let Ok(o) = made else {
        return Err(it.out_of_memory());
    };
    let v = Value::object(HeapRef(o));
    for (i, &x) in values.iter().enumerate() {
        set_slot(it, v, tag, i as u32, x);
    }
    Ok(v)
}

/// CreateBuiltinFunction for an anonymous built-in `b` with `length`
/// whose internal slots (tagged `tag`) hold `captures` (each kept
/// reachable by the caller). Its `name` is the empty string.
fn new_function(
    it: &mut Interp<'_, '_>,
    b: Builtin,
    length: u32,
    tag: u32,
    captures: &[Value],
) -> Completion {
    let tables = &mut *it.tables;
    let intr = it.intrinsics;
    let count = captures.len() as u32;
    let made = it.s.scope(|n| -> Result<u32, ()> {
        let proto = n.root(intr.function_prototype.get(n.nogc()));
        let f = object::new_object_with_internals(
            n,
            tables,
            Some(proto),
            FUNCTION_INLINE,
            object::HOST,
            tag,
            count,
        )
        .map_err(|_| ())?
        .bind(n.nogc());
        let nogc = n.nogc();
        nogc.write_u64(f, object::internal_word(nogc, f), b.word());
        let f = n.root(f);
        let len = n.root(intr.length.get(n.nogc()));
        let length = Value::from_i32(i32::try_from(length).unwrap_or(i32::MAX));
        define_fixed(n, f, len, RootedValue::Primitive(length))?;
        let key = n.root(intr.name.get(n.nogc()));
        let empty = crate::string::atom(n, tables, "")
            .map_err(|_| ())?
            .bind(n.nogc());
        let empty = RootedValue::String(n.root(empty));
        define_fixed(n, f, key, empty)?;
        Ok(f.get(n.nogc()).offset())
    });
    let Ok(f) = made else {
        return Err(it.out_of_memory());
    };
    let v = Value::object(HeapRef(f));
    for (i, &x) in captures.iter().enumerate() {
        set_slot(it, v, tag, i as u32, x);
    }
    Ok(v)
}

/// A new pending promise whose prototype is the object at `proto`.
fn new_promise_object(it: &mut Interp<'_, '_>, proto: u32) -> Completion {
    let tables = &mut *it.tables;
    let made = it.s.scope(|n| -> Result<u32, ()> {
        let p = n.nogc().handle::<Object>(proto).ok_or(())?;
        let p = n.root(p);
        object::new_object_with_internals(
            n,
            tables,
            Some(p),
            object::DEFAULT_INLINE,
            0,
            PROMISE,
            PROMISE_SLOTS,
        )
        .map(|o| o.bind(n.nogc()).offset())
        .map_err(|_| ())
    });
    let Ok(o) = made else {
        return Err(it.out_of_memory());
    };
    let v = Value::object(HeapRef(o));
    // [[PromiseState]] pending, empty reaction lists, not handled.
    set_slot(it, v, PROMISE, STATE, Value::from_i32(PENDING));
    set_slot(it, v, PROMISE, IS_HANDLED, Value::FALSE);
    Ok(v)
}

fn promise_constructor(it: &Interp<'_, '_>) -> Value {
    let p = it
        .intrinsics
        .promise
        .as_ref()
        .expect("made with the intrinsics");
    value_of(&p.constructor, it.s)
}

fn promise_prototype(it: &Interp<'_, '_>) -> u32 {
    let p = it
        .intrinsics
        .promise
        .as_ref()
        .expect("made with the intrinsics");
    p.prototype.get(it.s.nogc()).offset()
}

/// Get(`o`, `key`) for an object `o`, with `receiver` as a getter's
/// `this`.
fn get_from(it: &mut Interp<'_, '_>, o: Value, key: &str, receiver: Value) -> Completion {
    let nogc = it.s.nogc();
    let k = match key {
        // The keys of the hot paths, without a table lookup.
        "then" => {
            let p = it
                .intrinsics
                .promise
                .as_ref()
                .expect("made with the intrinsics");
            p.then.get(nogc).offset()
        }
        "constructor" => it.intrinsics.constructor.get(nogc).offset(),
        _ => {
            let units: Vec<u16> = key.encode_utf16().collect();
            // No property can have a key that isn't an atom.
            match it.find_atom(&units) {
                Some(a) => a.offset(),
                None => return Ok(Value::UNDEFINED),
            }
        }
    };
    props::get(it, o, PropKey::Name(k), receiver)
}

/// Get(`o`, `key`) for an object `o`.
fn get(it: &mut Interp<'_, '_>, o: Value, key: &str) -> Completion {
    get_from(it, o, key, o)
}

/// Invoke(`v`, `key`, `args`) (§7.3.20). `v` and `args` are kept by the
/// caller.
fn invoke(it: &mut Interp<'_, '_>, v: Value, key: &str, args: &[Value]) -> Completion {
    // Step 1. Let func be ? GetV(V, P): V's own properties and its
    // prototype's for a primitive, with V itself as the receiver.
    let mark = it.temps_mark();
    let o = props::to_object(it, v)?;
    let func = get_from(it, o, key, v)?;
    it.pop_temps(mark);
    // Step 2. Return ? Call(func, V, argumentsList).
    call_kept(it, func, v, args)
}

/// Queues job record `job` (HostEnqueuePromiseJob, §9.5.5): the record
/// goes to the job table, its id to the host.
fn enqueue(it: &mut Interp<'_, '_>, job: Value) {
    let nogc = it.s.nogc();
    let o = cell_of::<Object>(nogc, job, CellKind::Object).expect("a job record");
    let g = nogc.global(o);
    let id = it.tables.next_job;
    it.tables.next_job += 1;
    it.tables.jobs.insert(id, g);
    it.host.enqueue_job(JobId(id));
}

// ---------------------------------------------------------------------
// Abstract operations (§27.2.1).

/// CreateResolvingFunctions(`promise`) (§27.2.1.3), as two new
/// temporaries: resolve, then reject.
fn create_resolving_functions(
    it: &mut Interp<'_, '_>,
    promise: Value,
) -> Result<(u32, u32), Thrown> {
    let p = it.push_temp(promise)?;
    // Step 1. Let alreadyResolved be the Record { [[Value]]: false }.
    let already = new_internal(it, ALREADY, &[Value::FALSE])?;
    let a = it.push_temp(already)?;
    // Steps 2-6: resolve, length 1, name "".
    let captures = [it.temp(p), it.temp(a)];
    let resolve = new_function(it, Builtin::ResolveFunction, 1, RESOLVING, &captures)?;
    let resolve = it.push_temp(resolve)?;
    // Steps 7-11: reject.
    let captures = [it.temp(p), it.temp(a)];
    let reject = new_function(it, Builtin::RejectFunction, 1, RESOLVING, &captures)?;
    let reject = it.push_temp(reject)?;
    // Step 12.
    Ok((resolve, reject))
}

/// A promise resolve function (§27.2.1.3.2), `f` the active function.
fn resolve_function(it: &mut Interp<'_, '_>, f: Value, resolution: Value) -> Completion {
    // Steps 1-4.
    let promise = slot(it, f, RESOLVING, 0);
    let already = slot(it, f, RESOLVING, 1);
    // Step 5. If alreadyResolved.[[Value]] is true, return undefined.
    if slot(it, already, ALREADY, 0) == Value::TRUE {
        return Ok(Value::UNDEFINED);
    }
    // Steps 7-16 may not fail catchably once [[AlreadyResolved]] is set
    // (the promise would stay pending for good): room for their
    // temporaries first (review of 1.12g).
    it.reserve_temps(RESOLVE_TEMPS)?;
    // Step 6.
    set_slot(it, already, ALREADY, 0, Value::TRUE);
    resolve_promise(it, promise, resolution)?;
    Ok(Value::UNDEFINED)
}

/// Steps 7-15 of a promise resolve function: resolves `promise` (kept
/// reachable by the caller) with `resolution`.
fn resolve_promise(
    it: &mut Interp<'_, '_>,
    promise: Value,
    resolution: Value,
) -> Result<(), Thrown> {
    let mark = it.temps_mark();
    let r = resolve_promise_inner(it, promise, resolution);
    it.pop_temps(mark);
    r
}

fn resolve_promise_inner(
    it: &mut Interp<'_, '_>,
    promise: Value,
    resolution: Value,
) -> Result<(), Thrown> {
    let p = it.push_temp(promise)?;
    let r = it.push_temp(resolution)?;
    // Step 7. If SameValue(resolution, promise) is true, then
    if resolution == promise {
        // a. Let selfResolutionError be a newly created TypeError object.
        let proto = it.intrinsics.errors[ErrorType::Type as usize]
            .prototype
            .get(it.s.nogc())
            .offset();
        let units: Vec<u16> = "a promise can't be resolved with itself"
            .encode_utf16()
            .collect();
        let e = super::new_error_object(it, proto, Some(&units), None)
            .map_err(|()| it.out_of_memory())?;
        // b. Perform RejectPromise(promise, selfResolutionError).
        // c. Return undefined.
        return reject_promise(it, it.temp(p), e);
    }
    // Step 8. If resolution is not an Object, then FulfillPromise.
    if !is_object(it, resolution) {
        return fulfill_promise(it, promise, resolution);
    }
    // Step 9. Let then be Completion(Get(resolution, "then")).
    let then = get(it, resolution, "then");
    match completion(it, then)? {
        // Step 10. If then is an abrupt completion, RejectPromise.
        Err(e) => reject_promise(it, it.temp(p), e),
        // Step 12. If IsCallable(thenAction) is false, FulfillPromise.
        Ok(action) if !is_callable(it, action) => fulfill_promise(it, it.temp(p), it.temp(r)),
        Ok(action) => {
            // Steps 13-15. NewPromiseResolveThenableJob(promise,
            // resolution, thenJobCallback); HostEnqueuePromiseJob.
            it.push_temp(action)?;
            let values = [it.temp(p), it.temp(r), action];
            let job = new_internal(it, THENABLE_JOB, &values)?;
            enqueue(it, job);
            Ok(())
        }
    }
}

/// A promise reject function (§27.2.1.3.1), `f` the active function.
fn reject_function(it: &mut Interp<'_, '_>, f: Value, reason: Value) -> Completion {
    // Steps 1-4.
    let promise = slot(it, f, RESOLVING, 0);
    let already = slot(it, f, RESOLVING, 1);
    // Step 5.
    if slot(it, already, ALREADY, 0) == Value::TRUE {
        return Ok(Value::UNDEFINED);
    }
    // As in the resolve function: no catchable failure after step 6.
    it.reserve_temps(TRIGGER_TEMPS)?;
    // Step 6.
    set_slot(it, already, ALREADY, 0, Value::TRUE);
    // Step 7. Perform RejectPromise(promise, reason).
    reject_promise(it, promise, reason)?;
    Ok(Value::UNDEFINED)
}

/// FulfillPromise(`promise`, `value`) (§27.2.1.4).
fn fulfill_promise(it: &mut Interp<'_, '_>, promise: Value, value: Value) -> Result<(), Thrown> {
    settle(it, promise, value, FULFILLED)
}

/// RejectPromise(`promise`, `reason`) (§27.2.1.7). Step 7,
/// HostPromiseRejectionTracker, does nothing (D-114).
fn reject_promise(it: &mut Interp<'_, '_>, promise: Value, reason: Value) -> Result<(), Thrown> {
    settle(it, promise, reason, REJECTED)
}

/// The shared steps of FulfillPromise and RejectPromise.
fn settle(it: &mut Interp<'_, '_>, promise: Value, v: Value, state: i32) -> Result<(), Thrown> {
    // Step 1. Assert: promise.[[PromiseState]] is pending.
    debug_assert_eq!(slot(it, promise, PROMISE, STATE), Value::from_i32(PENDING));
    // Step 2. Let reactions be promise.[[PromiseFulfillReactions]] (or
    // [[PromiseRejectReactions]]).
    let list = if state == FULFILLED {
        FULFILL_REACTIONS
    } else {
        REJECT_REACTIONS
    };
    let reactions = slot(it, promise, PROMISE, list);
    // Once the state is written nothing may fail catchably (the reactions
    // would be lost): room for TriggerPromiseReactions' temporaries
    // first (review of 1.12g).
    it.reserve_temps(TRIGGER_TEMPS)?;
    // Steps 3-6.
    set_slot(it, promise, PROMISE, RESULT, v);
    set_slot(it, promise, PROMISE, FULFILL_REACTIONS, Value::UNDEFINED);
    set_slot(it, promise, PROMISE, REJECT_REACTIONS, Value::UNDEFINED);
    set_slot(it, promise, PROMISE, STATE, Value::from_i32(state));
    // Step 7 (8 for RejectPromise). TriggerPromiseReactions.
    trigger_reactions(it, reactions, v)
}

/// TriggerPromiseReactions(`reactions`, `argument`) (§27.2.1.8):
/// `reactions` is a list's newest reaction (or `undefined`); the jobs
/// are queued oldest first.
fn trigger_reactions(
    it: &mut Interp<'_, '_>,
    reactions: Value,
    argument: Value,
) -> Result<(), Thrown> {
    let mark = it.temps_mark();
    let r: Result<(), Thrown> = (|| {
        // The list stays reachable through its head while jobs are made.
        it.push_temp(reactions)?;
        let a = it.push_temp(argument)?;
        let mut list = Vec::new();
        let mut cur = reactions;
        while !cur.is_undefined() {
            list.push(cur);
            cur = slot(it, cur, REACTION, R_NEXT);
        }
        // Step 1. For each element reaction of reactions, in order:
        for &reaction in list.iter().rev() {
            // a. Let job be NewPromiseReactionJob(reaction, argument).
            let values = [reaction, it.temp(a)];
            let job = new_internal(it, REACTION_JOB, &values)?;
            // b. HostEnqueuePromiseJob(job.[[Job]], job.[[Realm]]).
            enqueue(it, job);
        }
        Ok(())
    })();
    it.pop_temps(mark);
    r
}

/// NewPromiseCapability(`c`) (§27.2.1.5): the capability's promise,
/// resolve and reject, as new temporaries.
fn new_promise_capability(it: &mut Interp<'_, '_>, c: Value) -> Result<Capability, Thrown> {
    // Step 1. If IsConstructor(C) is false, throw a TypeError.
    if !it.is_constructor(c) {
        return Err(type_error(it, "a promise capability needs a constructor"));
    }
    if c == promise_constructor(it) {
        // %Promise% runs no script code on the way, so this is the same
        // as constructing it with the executor below.
        let proto = promise_prototype(it);
        let promise = new_promise_object(it, proto)?;
        let promise = it.push_temp(promise)?;
        let (resolve, reject) = create_resolving_functions(it, it.temp(promise))?;
        return Ok(Capability {
            promise,
            resolve,
            reject,
        });
    }
    it.push_temp(c)?;
    // Steps 3-5. The executor, length 2, name "", with the resolving
    // functions' record in its internal slots.
    let executor = new_function(
        it,
        Builtin::CapabilityExecutor,
        2,
        EXECUTOR,
        &[Value::UNDEFINED, Value::UNDEFINED],
    )?;
    let e = it.push_temp(executor)?;
    // Step 6. Let promise be ? Construct(C, « executor »).
    let promise = construct_kept(it, c, &[executor])?;
    let promise = it.push_temp(promise)?;
    let resolve = slot(it, it.temp(e), EXECUTOR, 0);
    let reject = slot(it, it.temp(e), EXECUTOR, 1);
    // Step 7-8. If IsCallable(resolve) / IsCallable(reject) is false,
    // throw a TypeError.
    if !is_callable(it, resolve) || !is_callable(it, reject) {
        return Err(type_error(
            it,
            "a promise constructor didn't give its executor functions",
        ));
    }
    // Step 9.
    let resolve = it.push_temp(resolve)?;
    let reject = it.push_temp(reject)?;
    Ok(Capability {
        promise,
        resolve,
        reject,
    })
}

/// NewPromiseCapability's executor (§27.2.1.5 step 4), `f` the active
/// function.
fn capability_executor(
    it: &mut Interp<'_, '_>,
    f: Value,
    resolve: Value,
    reject: Value,
) -> Completion {
    // Step 4a. If resolvingFunctions.[[Resolve]] is not undefined, throw.
    if !slot(it, f, EXECUTOR, 0).is_undefined() {
        return Err(type_error(it, "the promise executor was already called"));
    }
    // Step 4b.
    if !slot(it, f, EXECUTOR, 1).is_undefined() {
        return Err(type_error(it, "the promise executor was already called"));
    }
    // Steps 4c-e.
    set_slot(it, f, EXECUTOR, 0, resolve);
    set_slot(it, f, EXECUTOR, 1, reject);
    Ok(Value::UNDEFINED)
}

/// PromiseResolve(`c`, `x`) (§27.2.4.7.1), `c` an object.
fn promise_resolve(it: &mut Interp<'_, '_>, c: Value, x: Value) -> Completion {
    let ci = it.push_temp(c)?;
    let xi = it.push_temp(x)?;
    // Step 1. If IsPromise(x) is true, then
    if is_promise(it, x) {
        // a. Let xConstructor be ? Get(x, "constructor").
        let xc = get(it, x, "constructor")?;
        // b. If SameValue(xConstructor, C) is true, return x.
        if object::same_value(it.s.nogc(), xc, it.temp(ci)) {
            return Ok(it.temp(xi));
        }
    }
    // Step 2. Let promiseCapability be ? NewPromiseCapability(C).
    let cap = new_promise_capability(it, it.temp(ci))?;
    // Step 3. Perform ? Call(promiseCapability.[[Resolve]], undefined, « x »).
    let resolve = it.temp(cap.resolve);
    call_kept(it, resolve, Value::UNDEFINED, &[it.temp(xi)])?;
    // Step 4.
    Ok(it.temp(cap.promise))
}

/// SpeciesConstructor(`o`, %Promise%) (§7.3.22).
fn species_constructor(it: &mut Interp<'_, '_>, o: Value) -> Completion {
    let default = promise_constructor(it);
    // Step 1. Let C be ? Get(O, "constructor").
    let c = get(it, o, "constructor")?;
    // Step 2. If C is undefined, return defaultConstructor.
    if c.is_undefined() {
        return Ok(default);
    }
    // Step 3. If C is not an Object, throw a TypeError.
    if !is_object(it, c) {
        return Err(type_error(it, "a promise's constructor is not an object"));
    }
    it.push_temp(c)?;
    // Step 4. Let S be ? Get(C, @@species).
    let key = well_known_key(it, WellKnown::Species);
    let species = props::get(it, c, key, c)?;
    // Step 5. If S is either undefined or null, return defaultConstructor.
    if species.is_nullish() {
        return Ok(default);
    }
    // Step 6. If IsConstructor(S) is true, return S.
    if it.is_constructor(species) {
        return Ok(species);
    }
    // Step 7.
    Err(type_error(it, "a promise's species is not a constructor"))
}

/// PerformPromiseThen(`promise`, `on_fulfilled`, `on_rejected`, `cap`)
/// (§27.2.5.4.1). All are kept reachable by the caller. Returns the
/// capability's promise, or `undefined` without one.
fn perform_then(
    it: &mut Interp<'_, '_>,
    promise: Value,
    on_fulfilled: Value,
    on_rejected: Value,
    cap: Option<Capability>,
) -> Completion {
    // Step 1. Assert: IsPromise(promise) is true.
    debug_assert!(is_promise(it, promise));
    // Step 2. If resultCapability is not present, set it to undefined.
    let (cp, cres, crej) = match cap {
        Some(c) => (it.temp(c.promise), it.temp(c.resolve), it.temp(c.reject)),
        None => (Value::UNDEFINED, Value::UNDEFINED, Value::UNDEFINED),
    };
    // Steps 3-6. A handler that isn't callable is empty.
    let on_fulfilled = if is_callable(it, on_fulfilled) {
        on_fulfilled
    } else {
        Value::UNDEFINED
    };
    let on_rejected = if is_callable(it, on_rejected) {
        on_rejected
    } else {
        Value::UNDEFINED
    };
    // Step 7. Let fulfillReaction be the PromiseReaction Record.
    let fulfill = [cp, cres, crej, Value::TRUE, on_fulfilled, Value::UNDEFINED];
    let fulfill = new_internal(it, REACTION, &fulfill)?;
    let fi = it.push_temp(fulfill)?;
    // Step 8. Let rejectReaction be the PromiseReaction Record.
    let reject = [cp, cres, crej, Value::FALSE, on_rejected, Value::UNDEFINED];
    let reject = new_internal(it, REACTION, &reject)?;
    let ri = it.push_temp(reject)?;
    let state = slot(it, promise, PROMISE, STATE);
    if state == Value::from_i32(PENDING) {
        // Step 9. Append the reactions (newest first here).
        let (f, r) = (it.temp(fi), it.temp(ri));
        let head = slot(it, promise, PROMISE, FULFILL_REACTIONS);
        set_slot(it, f, REACTION, R_NEXT, head);
        set_slot(it, promise, PROMISE, FULFILL_REACTIONS, f);
        let head = slot(it, promise, PROMISE, REJECT_REACTIONS);
        set_slot(it, r, REACTION, R_NEXT, head);
        set_slot(it, promise, PROMISE, REJECT_REACTIONS, r);
    } else {
        // Step 10. Fulfilled: a job for the fulfill reaction with the
        // value. Step 11. Rejected: (HostPromiseRejectionTracker "handle",
        // D-114) a job for the reject reaction with the reason.
        let reaction = if state == Value::from_i32(FULFILLED) {
            it.temp(fi)
        } else {
            it.temp(ri)
        };
        let result = slot(it, promise, PROMISE, RESULT);
        let job = new_internal(it, REACTION_JOB, &[reaction, result])?;
        enqueue(it, job);
    }
    // Step 12. Set promise.[[PromiseIsHandled]] to true.
    set_slot(it, promise, PROMISE, IS_HANDLED, Value::TRUE);
    // Steps 13-14.
    Ok(cp)
}

// ---------------------------------------------------------------------
// The constructor and the methods.

/// `Promise(executor)` (§27.2.3.1).
fn construct(it: &mut Interp<'_, '_>, executor: Value, new_target: Value) -> Completion {
    // Step 1. If NewTarget is undefined, throw a TypeError.
    if new_target.is_undefined() {
        return Err(type_error(it, "Promise must be called with 'new'"));
    }
    // Step 2. If IsCallable(executor) is false, throw a TypeError.
    if !is_callable(it, executor) {
        return Err(type_error(it, "the Promise executor is not a function"));
    }
    // Steps 3-7. OrdinaryCreateFromConstructor(NewTarget,
    // "%Promise.prototype%", ...), pending, empty lists, not handled.
    let default = promise_prototype(it);
    let proto = error::prototype_from_constructor(it, new_target, default)?;
    let promise = new_promise_object(it, proto)?;
    let p = it.push_temp(promise)?;
    // Step 8. Let resolvingFunctions be CreateResolvingFunctions(promise).
    let (resolve, reject) = create_resolving_functions(it, promise)?;
    // Step 9. Let completion be Completion(Call(executor, undefined,
    // « resolve, reject »)).
    let args = [it.temp(resolve), it.temp(reject)];
    let r = call_kept(it, executor, Value::UNDEFINED, &args);
    // Step 10. If completion is an abrupt completion, then
    // ? Call(resolvingFunctions.[[Reject]], undefined, « value »).
    if let Err(e) = completion(it, r)? {
        let reject = it.temp(reject);
        call_kept(it, reject, Value::UNDEFINED, &[e])?;
    }
    // Step 11. Return promise.
    Ok(it.temp(p))
}

/// `Promise.prototype.then(onFulfilled, onRejected)` (§27.2.5.4).
fn then(
    it: &mut Interp<'_, '_>,
    promise: Value,
    on_fulfilled: Value,
    on_rejected: Value,
) -> Completion {
    // Step 2. If IsPromise(promise) is false, throw a TypeError.
    if !is_promise(it, promise) {
        return Err(type_error(
            it,
            "Promise.prototype.then called on a non-promise",
        ));
    }
    // Step 3. Let C be ? SpeciesConstructor(promise, %Promise%).
    let c = species_constructor(it, promise)?;
    // Step 4. Let resultCapability be ? NewPromiseCapability(C).
    let cap = new_promise_capability(it, c)?;
    // Step 5.
    perform_then(it, promise, on_fulfilled, on_rejected, Some(cap))
}

/// `Promise.prototype.finally(onFinally)` (§27.2.5.3).
fn finally(it: &mut Interp<'_, '_>, promise: Value, on_finally: Value) -> Completion {
    // Step 2. If promise is not an Object, throw a TypeError.
    if !is_object(it, promise) {
        return Err(type_error(
            it,
            "Promise.prototype.finally called on a non-object",
        ));
    }
    // Step 3. Let C be ? SpeciesConstructor(promise, %Promise%).
    let c = species_constructor(it, promise)?;
    let ci = it.push_temp(c)?;
    // Step 5. If IsCallable(onFinally) is false, both are onFinally.
    let (then_finally, catch_finally) = if !is_callable(it, on_finally) {
        (on_finally, on_finally)
    } else {
        // Step 6a-b. thenFinally, length 1, name "".
        let caps = [on_finally, it.temp(ci)];
        let t = new_function(it, Builtin::ThenFinally, 1, FINALLY, &caps)?;
        let t = it.push_temp(t)?;
        // Step 6c-d. catchFinally.
        let caps = [on_finally, it.temp(ci)];
        let c = new_function(it, Builtin::CatchFinally, 1, FINALLY, &caps)?;
        it.push_temp(c)?;
        (it.temp(t), c)
    };
    // Step 7. Return ? Invoke(promise, "then", « thenFinally,
    // catchFinally »).
    invoke(it, promise, "then", &[then_finally, catch_finally])
}

/// Then Finally (`then` true) or Catch Finally (§27.2.5.3 steps 6a,
/// 6c), `f` the active function, `v` the value or the reason.
fn finally_function(it: &mut Interp<'_, '_>, f: Value, v: Value, then: bool) -> Completion {
    let on_finally = slot(it, f, FINALLY, 0);
    // i. Let result be ? Call(onFinally, undefined).
    let result = call_kept(it, on_finally, Value::UNDEFINED, &[])?;
    // ii. Let p be ? PromiseResolve(C, result).
    let c = slot(it, f, FINALLY, 1);
    let p = promise_resolve(it, c, result)?;
    let pi = it.push_temp(p)?;
    // iii-iv. A function that returns value (throws reason), length 0,
    // name "".
    let b = if then {
        Builtin::ValueThunk
    } else {
        Builtin::Thrower
    };
    let thunk = new_function(it, b, 0, THUNK, &[v])?;
    it.push_temp(thunk)?;
    // v. Return ? Invoke(p, "then", « valueThunk » / « thrower »).
    invoke(it, it.temp(pi), "then", &[thunk])
}

/// `Promise.withResolvers()` (§27.2.4.9).
fn with_resolvers(it: &mut Interp<'_, '_>, c: Value) -> Completion {
    // Step 1-2. Let promiseCapability be ? NewPromiseCapability(C).
    let cap = new_promise_capability(it, c)?;
    // Step 3. Let obj be OrdinaryObjectCreate(%Object.prototype%).
    let tables = &mut *it.tables;
    let intr = it.intrinsics;
    let made = it.s.scope(|n| {
        let p = n.root(intr.object_prototype.get(n.nogc()));
        object::new_object(n, tables, Some(p), object::DEFAULT_INLINE)
            .map(|o| o.bind(n.nogc()).offset())
    });
    let Ok(obj) = made else {
        return Err(it.out_of_memory());
    };
    let obj = Value::object(HeapRef(obj));
    let oi = it.push_temp(obj)?;
    // Steps 4-6. CreateDataPropertyOrThrow(obj, "promise" / "resolve" /
    // "reject", ...).
    for (key, t) in [
        ("promise", cap.promise),
        ("resolve", cap.resolve),
        ("reject", cap.reject),
    ] {
        let v = it.temp(t);
        define_data(it, it.temp(oi), key, v)?;
    }
    // Step 7.
    Ok(it.temp(oi))
}

/// CreateDataPropertyOrThrow on a new ordinary object `o` with an
/// interned `key`.
fn define_data(it: &mut Interp<'_, '_>, o: Value, key: &str, v: Value) -> Result<(), Thrown> {
    let units: Vec<u16> = key.encode_utf16().collect();
    let k = it
        .find_atom(&units)
        .expect("interned with the intrinsics")
        .offset();
    let done = it.s.scope(|n| -> Result<bool, ()> {
        let nogc = n.nogc();
        let o = n.root(cell_of::<Object>(nogc, o, CellKind::Object).ok_or(())?);
        let k = n.root(nogc.handle(k).ok_or(())?);
        let v = crate::interp::rooted(n, v).ok_or(())?;
        object::define(n, o, k, v, Attrs::DEFAULT).map_err(|_| ())
    });
    match done {
        Ok(true) => Ok(()),
        Ok(false) => Err(it.error(ErrorKind::PropertyRefused)),
        Err(()) => Err(it.out_of_memory()),
    }
}

/// `Promise.try(callbackfn, ...args)` (§27.2.4.8, ES2025).
fn promise_try(it: &mut Interp<'_, '_>, c: Value, args: &[Value]) -> Completion {
    // Step 2. If C is not an Object, throw a TypeError.
    if !is_object(it, c) {
        return Err(type_error(it, "Promise.try called on a non-object"));
    }
    // Step 3. Let promiseCapability be ? NewPromiseCapability(C).
    let cap = new_promise_capability(it, c)?;
    // Step 4. Let status be Completion(Call(callbackfn, undefined, args)).
    let callback = args.first().copied().unwrap_or(Value::UNDEFINED);
    let rest = args.get(1..).unwrap_or(&[]);
    let r = call_kept(it, callback, Value::UNDEFINED, rest);
    match completion(it, r)? {
        // Step 5. Abrupt: ? Call(promiseCapability.[[Reject]], ...).
        Err(e) => {
            let reject = it.temp(cap.reject);
            call_kept(it, reject, Value::UNDEFINED, &[e])?;
        }
        // Step 6. Else ? Call(promiseCapability.[[Resolve]], ...).
        Ok(v) => {
            let resolve = it.temp(cap.resolve);
            call_kept(it, resolve, Value::UNDEFINED, &[v])?;
        }
    }
    // Step 7.
    Ok(it.temp(cap.promise))
}

// ---------------------------------------------------------------------
// Jobs (§27.2.2).

/// Runs job record `job` (kept alive by the caller).
pub(crate) fn run_job(it: &mut Interp<'_, '_>, job: &Global<Object>) -> Outcome {
    let nogc = it.s.nogc();
    let o = job.get(nogc);
    let v = Value::object(HeapRef(o.offset()));
    let tag = object::internals(nogc, o).map(|(t, _, _)| t);
    let r = match tag {
        Some(REACTION_JOB) => reaction_job(it, v),
        Some(THENABLE_JOB) => thenable_job(it, v),
        _ => unreachable!("not a job record"),
    };
    match r {
        Ok(_) => Outcome::Returned(Value::UNDEFINED),
        Err(Thrown) => it.uncaught(),
    }
}

/// NewPromiseReactionJob's job (§27.2.2.1): `job` holds the reaction
/// and the argument.
fn reaction_job(it: &mut Interp<'_, '_>, job: Value) -> Completion {
    let reaction = slot(it, job, REACTION_JOB, 0);
    let argument = slot(it, job, REACTION_JOB, 1);
    // a-c. The capability, the type and the handler.
    let fulfill = slot(it, reaction, REACTION, R_FULFILL) == Value::TRUE;
    let handler = slot(it, reaction, REACTION, R_HANDLER);
    let handler_result = if handler.is_undefined() {
        // d. Handler empty: the argument, as a normal completion for a
        // fulfill reaction and a throw for a reject reaction.
        if fulfill {
            Ok(argument)
        } else {
            Err(argument)
        }
    } else {
        // e. Completion(HostCallJobCallback(handler, undefined,
        // « argument »)).
        let r = call_kept(it, handler, Value::UNDEFINED, &[argument]);
        completion(it, r)?
    };
    let resolve = slot(it, reaction, REACTION, R_RESOLVE);
    let reject = slot(it, reaction, REACTION, R_REJECT);
    // f. If promiseCapability is undefined: the handler result is
    // asserted normal (only the engine's own handlers run without one);
    // an abrupt one is reported.
    if resolve.is_undefined() {
        return match handler_result {
            Ok(_) => Ok(Value::UNDEFINED),
            Err(e) => Err(it.throw_value(e)),
        };
    }
    match handler_result {
        // h. Abrupt: Return ? Call(promiseCapability.[[Reject]], ...).
        Err(e) => call_kept(it, reject, Value::UNDEFINED, &[e]),
        // i. Else Return ? Call(promiseCapability.[[Resolve]], ...).
        Ok(v) => call_kept(it, resolve, Value::UNDEFINED, &[v]),
    }
}

/// NewPromiseResolveThenableJob's job (§27.2.2.2): `job` holds the
/// promise to resolve, the thenable and its `then`.
fn thenable_job(it: &mut Interp<'_, '_>, job: Value) -> Completion {
    let mark = it.temps_mark();
    let r: Completion = (|| {
        let promise = slot(it, job, THENABLE_JOB, 0);
        // a. Let resolvingFunctions be CreateResolvingFunctions(
        // promiseToResolve).
        let (resolve, reject) = create_resolving_functions(it, promise)?;
        // b. Let thenCallResult be Completion(HostCallJobCallback(then,
        // thenable, « resolve, reject »)).
        let thenable = slot(it, job, THENABLE_JOB, 1);
        let then = slot(it, job, THENABLE_JOB, 2);
        let args = [it.temp(resolve), it.temp(reject)];
        let r = call_kept(it, then, thenable, &args);
        match completion(it, r)? {
            // c. Abrupt: Return ? Call(resolvingFunctions.[[Reject]],
            // undefined, « thenCallResult.[[Value]] »).
            Err(e) => {
                let reject = it.temp(reject);
                call_kept(it, reject, Value::UNDEFINED, &[e])
            }
            // d. Return ? thenCallResult.
            Ok(v) => Ok(v),
        }
    })();
    it.pop_temps(mark);
    r
}

// ---------------------------------------------------------------------
// Async functions (task 1.12g, D-100).

/// A new pending promise from %Promise.prototype%: what
/// NewPromiseCapability(%Promise%) makes, since %Promise%'s executor and
/// resolving functions can't be observed.
pub(crate) fn new_intrinsic_promise(it: &mut Interp<'_, '_>) -> Completion {
    let proto = promise_prototype(it);
    new_promise_object(it, proto)
}

/// Await(`v`) (§27.7.5.3) steps 2-9 for async function `gen`: `promise =
/// ? PromiseResolve(%Promise%, v)`, then PerformPromiseThen(promise,
/// onFulfilled, onRejected) with functions that resume `gen`. Both
/// values must be reachable; temporaries are left to the caller.
pub(crate) fn await_then(it: &mut Interp<'_, '_>, gen: Value, v: Value) -> Result<(), Thrown> {
    let gi = it.push_temp(gen)?;
    // Step 2. Let promise be ? PromiseResolve(%Promise%, value).
    let c = promise_constructor(it);
    let promise = promise_resolve(it, c, v)?;
    let pi = it.push_temp(promise)?;
    // Steps 3-4. onFulfilled: CreateBuiltinFunction(fulfilledClosure, 1, "").
    let on_fulfilled = new_function(it, Builtin::AwaitFulfilled, 1, AWAIT, &[it.temp(gi)])?;
    let fi = it.push_temp(on_fulfilled)?;
    // Steps 5-6. onRejected.
    let on_rejected = new_function(it, Builtin::AwaitRejected, 1, AWAIT, &[it.temp(gi)])?;
    let ri = it.push_temp(on_rejected)?;
    // Step 7. Perform PerformPromiseThen(promise, onFulfilled, onRejected).
    perform_then(it, it.temp(pi), it.temp(fi), it.temp(ri), None)?;
    Ok(())
}

/// Call(promiseCapability.[[Resolve]] or [[Reject]], undefined, « v »)
/// for the capability of an async function's promise (made by
/// [`new_intrinsic_promise`], never resolved before): the promise
/// resolve function's steps 7-16, or RejectPromise. Temporaries are left
/// to the caller.
pub(crate) fn settle_capability(
    it: &mut Interp<'_, '_>,
    promise: Value,
    v: Value,
    reject: bool,
) -> Result<(), Thrown> {
    // Like the resolving functions' [[AlreadyResolved]]: a promise that is
    // no longer pending stays as it is. (Settling writes the state before
    // it triggers the reactions, and that can still fail catchably, e.g.
    // with a full frame stack; code catching it can reach AsyncReturn or
    // AsyncReject again.)
    if slot(it, promise, PROMISE, STATE) != Value::from_i32(PENDING) {
        return Ok(());
    }
    if reject {
        reject_promise(it, promise, v)
    } else {
        resolve_promise(it, promise, v)
    }
}
