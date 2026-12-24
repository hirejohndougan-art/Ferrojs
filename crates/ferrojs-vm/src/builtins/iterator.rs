//! Iteration (task 1.12c, D-126): %IteratorPrototype% (ECMA-262
//! §27.1.2), array iterators and %ArrayIteratorPrototype% (§23.1.5),
//! `Array.prototype` `keys`, `values`, `entries` and `[@@iterator]`
//! (§23.1.3), and the iterator operations of §7.4 that destructuring and
//! spread use (GetIterator, IteratorStepValue, IteratorClose).
//!
//! An array iterator is an ordinary object with the
//! [`object::ARRAY_ITER`] flag and an internal word: the iterated object
//! in its low half (0 once the iterator is done) and the next index in
//! its high half; the kind is in the header. The spec defines it with
//! CreateIteratorFromClosure; what that makes observable is kept: `next`
//! on anything else is a `TypeError`, and once the closure has returned
//! or thrown every later `next` answers `{ value: undefined, done: true }`.
//!
//! String iterators come with 1.13e: GetIterator of a string whose
//! `String.prototype[@@iterator]` is missing fails cleanly.

use ferrojs_bytecode::{Completion, ErrorKind, Thrown};
use ferrojs_core::gc::{Global, Scope};
use ferrojs_value::{HeapRef, Kind, Value};

use super::props::{self, type_error, PropKey};
use super::symbol::{define_symbol_or_name, well_known, Key};
use super::{define_value, new_builtin, value_of, Builtin, WellKnown, METHOD};
use crate::interp::{cell_of, Interp, Intrinsics};
use crate::object::{self, Descriptor};
use crate::shape::Attrs;
use crate::{elements, CellKind, Object, RootedValue, Tables};

/// The objects iteration needs.
pub(crate) struct IteratorIntrinsics {
    /// %ArrayIteratorPrototype%.
    pub(crate) array_iterator_prototype: Global<Object>,
    /// %Array.prototype.values%, also `Array.prototype[@@iterator]`.
    pub(crate) array_values: Global<Object>,
    /// %ArrayIteratorPrototype%.next.
    pub(crate) array_iterator_next: Global<Object>,
    /// The `next`, `done` and `value` atoms.
    pub(crate) next_atom: Global<crate::JsString>,
    pub(crate) done_atom: Global<crate::JsString>,
    pub(crate) value_atom: Global<crate::JsString>,
}

/// The kinds of array iterator (the header's kind bits).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum IterKind {
    Keys = 0,
    Values = 1,
    Entries = 2,
}

/// Makes %IteratorPrototype%, %ArrayIteratorPrototype% and
/// `Array.prototype`'s iterator methods. Needs the symbols.
pub(crate) fn make_intrinsics(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
) -> Result<IteratorIntrinsics, ()> {
    let sym = intr.symbols.as_ref().ok_or(())?;
    let iterator = sym.get(s, WellKnown::Iterator);
    let to_string_tag = sym.get(s, WellKnown::ToStringTag);
    let ordinary = |s: &mut Scope<'_>, tables: &mut Tables, proto: &Global<Object>| {
        s.scope(|n| -> Result<Global<Object>, ()> {
            let p = n.root(proto.get(n.nogc()));
            let o = object::new_object(n, tables, Some(p), object::DEFAULT_INLINE)
                .map_err(|_| ())?
                .bind(n.nogc());
            Ok(n.nogc().global(o))
        })
    };
    // %IteratorPrototype% (§27.1.2): an ordinary object whose
    // [@@iterator] returns `this` (§27.1.2.1).
    let iterator_prototype = ordinary(s, tables, &intr.object_prototype)?;
    let f = new_builtin(
        s,
        tables,
        intr,
        Builtin::IteratorProtoIterator,
        "[Symbol.iterator]",
        0,
        None,
    )?;
    define_symbol_or_name(s, tables, &iterator_prototype, Key::Symbol(iterator), |n| {
        method(n, &f)
    })?;
    // %ArrayIteratorPrototype% (§23.1.5.2): `next`, and @@toStringTag
    // "Array Iterator" (configurable only).
    let array_iterator_prototype = ordinary(s, tables, &iterator_prototype)?;
    let next = new_builtin(
        s,
        tables,
        intr,
        Builtin::ArrayIteratorProtoNext,
        "next",
        0,
        None,
    )?;
    let nv = value_of(&next, s);
    define_value(s, tables, &array_iterator_prototype, "next", nv, METHOD)?;
    define_symbol_or_name(
        s,
        tables,
        &array_iterator_prototype,
        Key::Symbol(to_string_tag),
        |n| match crate::string::alloc_str(n, "Array Iterator") {
            Ok(t) => {
                let t = t.bind(n.nogc());
                Descriptor::data(RootedValue::String(n.root(t)), Attrs::CONFIGURABLE)
            }
            Err(_) => Descriptor::default(),
        },
    )?;
    // Array.prototype.keys, values, entries (§23.1.3.19, .38, .7);
    // Array.prototype[@@iterator] is the same function object as `values`
    // (§23.1.3.40).
    let mut values = None;
    for (b, name) in [
        (Builtin::ArrayProtoEntries, "entries"),
        (Builtin::ArrayProtoKeys, "keys"),
        (Builtin::ArrayProtoValues, "values"),
    ] {
        let f = new_builtin(s, tables, intr, b, name, 0, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, &intr.array_prototype, name, fv, METHOD)?;
        if b == Builtin::ArrayProtoValues {
            values = Some(f);
        }
    }
    let values = values.ok_or(())?;
    define_symbol_or_name(
        s,
        tables,
        &intr.array_prototype,
        Key::Symbol(iterator),
        |n| method(n, &values),
    )?;
    let mut atom = |s: &mut Scope<'_>, text: &str| -> Result<Global<crate::JsString>, ()> {
        let a = crate::string::atom(s, tables, text)
            .map_err(|_| ())?
            .bind(s.nogc());
        Ok(s.nogc().global(a))
    };
    let next_atom = atom(s, "next")?;
    let done_atom = atom(s, "done")?;
    let value_atom = atom(s, "value")?;
    Ok(IteratorIntrinsics {
        array_iterator_prototype,
        array_values: values,
        array_iterator_next: next,
        next_atom,
        done_atom,
        value_atom,
    })
}

/// A built-in method's descriptor: function `f`, writable and
/// configurable.
fn method<'n>(n: &mut Scope<'n>, f: &Global<Object>) -> Descriptor<'n> {
    let f = n.root(f.get(n.nogc()));
    Descriptor::data(RootedValue::Object(f), METHOD)
}

/// Runs one of this module's built-ins.
pub(super) fn call(it: &mut Interp<'_, '_>, b: Builtin, this: Value) -> Completion {
    match b {
        // %IteratorPrototype%[@@iterator] (§27.1.2.1): Step 1. Return the
        // this value.
        Builtin::IteratorProtoIterator => Ok(this),
        Builtin::ArrayIteratorProtoNext => array_iterator_next(it, this),
        Builtin::ArrayProtoKeys | Builtin::ArrayProtoValues | Builtin::ArrayProtoEntries => {
            // Step 1. Let O be ? ToObject(this value).
            let o = props::to_object(it, this)?;
            // Step 2. Return CreateArrayIterator(O, kind).
            let kind = match b {
                Builtin::ArrayProtoKeys => IterKind::Keys,
                Builtin::ArrayProtoValues => IterKind::Values,
                _ => IterKind::Entries,
            };
            create_array_iterator(it, o, kind)
        }
        _ => unreachable!("not an iterator built-in"),
    }
}

/// CreateArrayIterator(`array`, `kind`) (§23.1.5.1): a new array
/// iterator over object `array` (which must be reachable).
pub(crate) fn create_array_iterator(
    it: &mut Interp<'_, '_>,
    array: Value,
    kind: IterKind,
) -> Completion {
    let tables = &mut *it.tables;
    let iters = it
        .intrinsics
        .iterators
        .as_ref()
        .expect("made with the intrinsics");
    let made =
        it.s.scope(|n| -> Result<Option<u32>, ferrojs_core::AllocError> {
            let Some(target) = cell_of::<Object>(n.nogc(), array, CellKind::Object) else {
                return Ok(None);
            };
            let target = n.root(target);
            let proto = n.root(iters.array_iterator_prototype.get(n.nogc()));
            let class = object::ARRAY_ITER | (kind as u64) << object::ITER_KIND_SHIFT;
            let o = object::new_function_object(n, tables, proto, 0, class)?.bind(n.nogc());
            let nogc = n.nogc();
            let word = object::internal_word(nogc, o);
            nogc.write_ref(o, word, Some(target.get(nogc)));
            nogc.write_u32(o, word + 4, 0);
            Ok(Some(o.offset()))
        });
    match made {
        Ok(Some(o)) => Ok(Value::object(HeapRef(o))),
        Ok(None) => it.fail(),
        Err(_) => Err(it.out_of_memory()),
    }
}

/// Whether `v` is an array iterator.
fn is_array_iterator(it: &Interp<'_, '_>, v: Value) -> bool {
    let nogc = it.s.nogc();
    cell_of::<Object>(nogc, v, CellKind::Object)
        .is_some_and(|o| nogc.read_u64(o, 0) & object::ARRAY_ITER != 0)
}

/// Ends array iterator `iter`: every later `next` is done.
fn finish(it: &Interp<'_, '_>, iter: Value) {
    let nogc = it.s.nogc();
    let o = cell_of::<Object>(nogc, iter, CellKind::Object).expect("an array iterator");
    let word = object::internal_word(nogc, o);
    nogc.write_ref::<Object, Object>(o, word, None);
}

/// %ArrayIteratorPrototype%.next() (§23.1.5.2.1): GeneratorResume of
/// the closure CreateArrayIterator makes (§23.1.5.1 step 2).
fn array_iterator_next(it: &mut Interp<'_, '_>, this: Value) -> Completion {
    // GeneratorValidate: a TypeError for anything but an array iterator.
    if !is_array_iterator(it, this) {
        return type_error(it, "next called on something that is not an array iterator");
    }
    let (array, index, kind) = {
        let nogc = it.s.nogc();
        let o = cell_of::<Object>(nogc, this, CellKind::Object).expect("an array iterator");
        let word = object::internal_word(nogc, o);
        let array: Option<ferrojs_core::Gc<'_, Object>> = nogc.read_ref(o, word);
        let index = nogc.read_u32(o, word + 4);
        let kind = match (nogc.read_u64(o, 0) & object::ITER_KIND_MASK) >> object::ITER_KIND_SHIFT {
            0 => IterKind::Keys,
            1 => IterKind::Values,
            _ => IterKind::Entries,
        };
        (
            array.map(|a| Value::object(HeapRef(a.offset()))),
            index,
            kind,
        )
    };
    // A completed generator: { value: undefined, done: true }.
    let Some(array) = array else {
        return create_iter_result(it, Value::UNDEFINED, true);
    };
    // GeneratorValidate: a generator that is running (a getter the
    // closure called calls `next` again) is a TypeError.
    if index == RUNNING {
        return type_error(it, "the array iterator is already running");
    }
    // The array is kept here: a re-entrant call can't clear the
    // iterator's word while running, but script code could otherwise
    // still leave the array reachable from nowhere else.
    props::keep(it, array)?;
    set_index(it, this, RUNNING);
    let step = array_iterator_step(it, array, index, kind);
    match step {
        Ok(Some(result)) => {
            // The index can't pass the largest array length (2^32 - 1),
            // which an array-like may exceed: then the closure fails.
            match index.checked_add(1).filter(|&n| n != RUNNING) {
                Some(next) => set_index(it, this, next),
                None => {
                    finish(it, this);
                    return it.fail();
                }
            }
            props::keep(it, result)?;
            create_iter_result(it, result, false)
        }
        Ok(None) => {
            finish(it, this);
            create_iter_result(it, Value::UNDEFINED, true)
        }
        Err(t) => {
            finish(it, this);
            Err(t)
        }
    }
}

/// The next-index value of an array iterator whose closure is running.
const RUNNING: u32 = u32::MAX;

/// Sets array iterator `iter`'s next index.
fn set_index(it: &Interp<'_, '_>, iter: Value, index: u32) {
    let nogc = it.s.nogc();
    let o = cell_of::<Object>(nogc, iter, CellKind::Object).expect("an array iterator");
    let word = object::internal_word(nogc, o);
    nogc.write_u32(o, word + 4, index);
}

/// One turn of the closure of CreateArrayIterator (§23.1.5.1 step 2.b):
/// the value to yield for `index`, or `None` past the end.
fn array_iterator_step(
    it: &mut Interp<'_, '_>,
    array: Value,
    index: u32,
    kind: IterKind,
) -> Result<Option<Value>, Thrown> {
    // Step 2.b.ii-iii. Let len be ? LengthOfArrayLike(array) (typed
    // arrays come later).
    let len = length_of_array_like(it, array)?;
    // Step 2.b.iv. If index ≥ len, return NormalCompletion(undefined).
    if f64::from(index) >= len {
        return Ok(None);
    }
    // Step 2.b.v. Let indexNumber be 𝔽(index).
    let index_number = Value::number(f64::from(index));
    // Step 2.b.vi. If kind is key, the result is indexNumber.
    if kind == IterKind::Keys {
        return Ok(Some(index_number));
    }
    // Step 2.b.vii.1-2. Let elementValue be ? Get(array, ! ToString(indexNumber)).
    let element = props::get(it, array, PropKey::Index(index), array)?;
    if kind == IterKind::Values {
        return Ok(Some(element));
    }
    // Step 2.b.vii.4. CreateArrayFromList(« indexNumber, elementValue »).
    props::keep(it, element)?;
    props::create_array(it, &[index_number, element]).map(Some)
}

/// LengthOfArrayLike(`o`) (§7.3.19): ToLength(? Get(o, "length")).
pub(crate) fn length_of_array_like(it: &mut Interp<'_, '_>, o: Value) -> Result<f64, Thrown> {
    let nogc = it.s.nogc();
    if let Some(a) = cell_of::<Object>(nogc, o, CellKind::Object) {
        if elements::is_array(nogc, a) {
            return Ok(f64::from(elements::length(nogc, a)));
        }
    }
    let k = PropKey::Name(props::atom(it, "length")?);
    let v = props::get(it, o, k, o)?;
    let n = to_number(it, v)?;
    // ToLength (§7.1.20).
    Ok(if n.is_nan() || n <= 0.0 {
        0.0
    } else {
        n.trunc().min(9_007_199_254_740_991.0)
    })
}

/// ToNumber (§7.1.4): objects through ToPrimitive with hint number;
/// symbols are a `TypeError`.
fn to_number(it: &mut Interp<'_, '_>, v: Value) -> Result<f64, Thrown> {
    let p = if matches!(v.kind(), Kind::Object(_)) {
        let p = props::to_primitive(it, v, props::Hint::Number)?;
        props::keep(it, p)?;
        p
    } else {
        v
    };
    if crate::symbol::of_value(it.s.nogc(), p).is_some() {
        return type_error(it, "can't convert a symbol to a number");
    }
    match it.num(p) {
        Some(n) => Ok(n),
        None => it.fail(),
    }
}

/// The atoms iteration reads on every step.
#[derive(Clone, Copy)]
pub(crate) enum Cached {
    Next,
    Done,
    Value,
}

/// The cached atom `c`, as a key's offset.
pub(crate) fn cached_atom(it: &Interp<'_, '_>, c: Cached) -> u32 {
    let iters = it
        .intrinsics
        .iterators
        .as_ref()
        .expect("made with the intrinsics");
    let g = match c {
        Cached::Next => &iters.next_atom,
        Cached::Done => &iters.done_atom,
        Cached::Value => &iters.value_atom,
    };
    g.get(it.s.nogc()).offset()
}

/// CreateIterResultObject(`value`, `done`) (§7.4.14). `value` must be
/// reachable.
pub(crate) fn create_iter_result(
    it: &mut Interp<'_, '_>,
    value: Value,
    done: bool,
) -> Completion {
    let proto = Value::object(HeapRef(
        it.intrinsics.object_prototype.get(it.s.nogc()).offset(),
    ));
    // Step 1. Let obj be OrdinaryObjectCreate(%Object.prototype%).
    let obj = props::new_object(it, proto)?;
    props::keep(it, obj)?;
    // Step 2. ! CreateDataPropertyOrThrow(obj, "value", value).
    let k = PropKey::Name(cached_atom(it, Cached::Value));
    props::create_data_property_or_throw(it, obj, k, value)?;
    // Step 3. ! CreateDataPropertyOrThrow(obj, "done", done).
    let k = PropKey::Name(cached_atom(it, Cached::Done));
    props::create_data_property_or_throw(it, obj, k, Value::from_bool(done))?;
    // Step 4. Return obj.
    Ok(obj)
}

impl Interp<'_, '_> {
    /// Get(`o`, `index`) (§7.3.2) of object `o`.
    pub(crate) fn get_index(&mut self, o: Value, index: u32) -> Completion {
        let mark = self.temps_mark();
        let r = props::get(self, o, PropKey::Index(index), o);
        self.pop_temps(mark);
        r
    }

    /// GetIterator(`v`, sync) (§7.4.3): the iterator and its `next`
    /// method. Values stay reachable only through where the caller
    /// stores them.
    pub(crate) fn get_iterator(&mut self, v: Value) -> Result<(Value, Value), Thrown> {
        let mark = self.temps_mark();
        let r = self.get_iterator_inner(v);
        self.pop_temps(mark);
        r
    }

    fn get_iterator_inner(&mut self, v: Value) -> Result<(Value, Value), Thrown> {
        // Step 1.b (GetIteratorFromMethod via GetMethod(obj, @@iterator)):
        // GetV looks the method up on ToObject(v).
        let iterator_sym = well_known(self, WellKnown::Iterator);
        let key = PropKey::Symbol(
            crate::symbol::of_value(self.s.nogc(), iterator_sym)
                .expect("a symbol")
                .offset(),
        );
        let base = match v.kind() {
            Kind::Undefined | Kind::Null => return Err(self.error(ErrorKind::NotIterable)),
            Kind::Object(_) => v,
            _ => match crate::symbol::of_value(self.s.nogc(), v) {
                Some(_) => {
                    let sym = self.intrinsics.symbols.as_ref().expect("made");
                    Value::object(HeapRef(sym.prototype.get(self.s.nogc()).offset()))
                }
                // String iterators (1.13e) don't exist yet.
                None if v.is_string() => return self.fail(),
                // Number.prototype and Boolean.prototype (1.13d) have no
                // own @@iterator: the lookup goes on to Object.prototype.
                None => {
                    let op = self.intrinsics.object_prototype.get(self.s.nogc());
                    Value::object(HeapRef(op.offset()))
                }
            },
        };
        let method = props::get(self, base, key, v)?;
        // GetMethod step 2-3: undefined or null is no method; a
        // non-callable value is a TypeError.
        if method.is_nullish() {
            return Err(self.error(ErrorKind::NotIterable));
        }
        if !props::is_callable(self, method) {
            return type_error(self, "Symbol.iterator is not a function");
        }
        // GetIteratorFromMethod (§7.4.2) step 1. Let iterator be
        // ? Call(method, obj).
        let iterator = self.call_value(method, v, &[])?;
        // Step 2. If iterator is not an Object, throw a TypeError.
        if !matches!(iterator.kind(), Kind::Object(_)) {
            return type_error(self, "the iterator is not an object");
        }
        props::keep(self, iterator)?;
        // Step 3. Let nextMethod be ? Get(iterator, "next").
        let next = PropKey::Name(cached_atom(self, Cached::Next));
        let next = props::get(self, iterator, next, iterator)?;
        // Steps 4-5. The Iterator Record.
        Ok((iterator, next))
    }

    /// IteratorStepValue (§7.4.10) of the record (`iterator`, `next`):
    /// the next value, or `None` when the iterator is done. Both must be
    /// reachable.
    pub(crate) fn iterator_step_value(
        &mut self,
        iterator: Value,
        next: Value,
    ) -> Result<Option<Value>, Thrown> {
        self.iterator_step(iterator, next, true)
    }

    /// IteratorStep (§7.4.9) of the record (`iterator`, `next`), reading
    /// the result's `value` (IteratorStepValue) only if `read_value`:
    /// `None` when the iterator is done, else the value (`undefined`
    /// when not read). Both must be reachable.
    pub(crate) fn iterator_step(
        &mut self,
        iterator: Value,
        next: Value,
        read_value: bool,
    ) -> Result<Option<Value>, Thrown> {
        let mark = self.temps_mark();
        let r = self.iterator_step_value_inner(iterator, next, read_value);
        self.pop_temps(mark);
        r
    }

    fn iterator_step_value_inner(
        &mut self,
        iterator: Value,
        next: Value,
        read_value: bool,
    ) -> Result<Option<Value>, Thrown> {
        // IteratorStep step 1 / IteratorNext step 1-2. Let result be
        // ? Call(iteratorRecord.[[NextMethod]], iteratorRecord.[[Iterator]]).
        if !props::is_callable(self, next) {
            return type_error(self, "the iterator's next is not a function");
        }
        let result = self.call_value(next, iterator, &[])?;
        // IteratorNext step 3. If result is not an Object, throw a TypeError.
        if !matches!(result.kind(), Kind::Object(_)) {
            return type_error(self, "the iterator result is not an object");
        }
        props::keep(self, result)?;
        // IteratorComplete: ToBoolean(? Get(iterResult, "done")).
        let k = PropKey::Name(cached_atom(self, Cached::Done));
        let done = props::get(self, result, k, result)?;
        if props::to_boolean(self, done) {
            return Ok(None);
        }
        if !read_value {
            return Ok(Some(Value::UNDEFINED));
        }
        // IteratorValue: ? Get(iterResult, "value").
        let k = PropKey::Name(cached_atom(self, Cached::Value));
        props::get(self, result, k, result).map(Some)
    }

    /// IteratorClose (§7.4.11) of `iterator` with a normal completion:
    /// calls its `return` method if it has one; its result must be an
    /// object.
    pub(crate) fn iterator_close(&mut self, iterator: Value) -> Result<(), Thrown> {
        let mark = self.temps_mark();
        let r = self.iterator_close_inner(iterator);
        self.pop_temps(mark);
        r
    }

    fn iterator_close_inner(&mut self, iterator: Value) -> Result<(), Thrown> {
        // Step 3. Let innerResult be Completion(GetMethod(iterator, "return")).
        let k = PropKey::Name(props::atom(self, "return")?);
        let ret = props::get(self, iterator, k, iterator)?;
        // Step 4.b. If return is undefined, return completion.
        if ret.is_nullish() {
            return Ok(());
        }
        if !props::is_callable(self, ret) {
            return type_error(self, "the iterator's return is not a function");
        }
        // Step 4.c. Set innerResult to Completion(Call(return, iterator)).
        let inner = self.call_value(ret, iterator, &[])?;
        // Step 7. If innerResult.[[Value]] is not an Object, throw a
        // TypeError.
        if !matches!(inner.kind(), Kind::Object(_)) {
            return type_error(self, "the iterator's return result is not an object");
        }
        Ok(())
    }

    /// IteratorClose (§7.4.11) of `iterator` with a throw completion:
    /// what `return` does is ignored (step 5), except that the engine
    /// stopping (out of memory, an interrupt) still stops it.
    pub(crate) fn iterator_close_on_throw(&mut self, iterator: Value) -> Result<(), Thrown> {
        let mark = self.temps_mark();
        let r = self.iterator_close_inner(iterator);
        self.pop_temps(mark);
        if r.is_err() && self.is_terminating() {
            return r;
        }
        Ok(())
    }

    /// The values iterating `src` gives, by GetIterator and
    /// IteratorStepValue until done, appended to array `arr` (both
    /// reachable).
    pub(crate) fn append_iterated(&mut self, arr: Value, src: Value) -> Result<(), Thrown> {
        let (iterator, next) = self.get_iterator(src)?;
        let mark = self.temps_mark();
        let r = (|| {
            self.push_temp(iterator)?;
            self.push_temp(next)?;
            let mut step = 0u32;
            while let Some(v) = self.iterator_step_value(iterator, next)? {
                self.poll(step)?;
                step = step.wrapping_add(1);
                self.array_push(arr, v)?;
            }
            Ok(())
        })();
        self.pop_temps(mark);
        r
    }

    /// Whether iterating `v` is iterating array `v` element by element
    /// with nothing script code changed: an array whose prototype is
    /// `Array.prototype`, with no own @@iterator, while
    /// `Array.prototype[@@iterator]` and %ArrayIteratorPrototype%.next
    /// are the original functions. Then the values can be read directly.
    pub(crate) fn iterates_as_array(&self, v: Value) -> bool {
        let nogc = self.s.nogc();
        let Some(a) = cell_of::<Object>(nogc, v, CellKind::Object) else {
            return false;
        };
        let intr = self.intrinsics;
        let (Some(iters), Some(sym)) = (&intr.iterators, &intr.symbols) else {
            return false;
        };
        let ap = intr.array_prototype.get(nogc);
        if !elements::is_array(nogc, a)
            || object::prototype(nogc, a).map(|p| p.offset()) != Some(ap.offset())
        {
            return false;
        }
        let iterator = sym.well_known[WellKnown::Iterator as usize].get(nogc);
        let Some(key) = nogc.handle::<crate::JsString>(iterator.offset()) else {
            return false;
        };
        if object::get_own(nogc, a, key).is_some() {
            return false;
        }
        let data = |o: ferrojs_core::Gc<'_, Object>, k| match object::get_own(nogc, o, k) {
            Some((crate::PropertyValue::Data(v), _)) => Some(v),
            _ => None,
        };
        let values = Value::object(HeapRef(iters.array_values.get(nogc).offset()));
        if data(ap, key) != Some(values) {
            return false;
        }
        let aip = iters.array_iterator_prototype.get(nogc);
        let next = Value::object(HeapRef(iters.array_iterator_next.get(nogc).offset()));
        data(aip, iters.next_atom.get(nogc)) == Some(next)
    }
}
