//! Generators (task 1.12f, D-097): %GeneratorFunction% (§27.3.1),
//! %GeneratorFunction.prototype% (§27.3.3) and %GeneratorPrototype%
//! (§27.5.1) with `next`, `return` and `throw`. Generator objects and
//! their frames are in `crate::interp::generator`.
//!
//! %GeneratorFunction% exists so that `constructor` answers the right
//! object, but calling it fails cleanly: it makes functions from source
//! text, which comes with `eval` and `Function` (Phase 2). Its
//! \[\[Prototype\]\] is `Function.prototype` until `%Function%` exists.

use ferrojs_bytecode::Completion;
use ferrojs_core::gc::{Global, Scope};
use ferrojs_value::Value;

use super::props::type_error;
use super::symbol::{define_symbol_or_name, Key};
use super::{define_value, new_builtin, value_of, Builtin, WellKnown, METHOD};
use crate::interp::{Interp, Intrinsics, Resume};
use crate::object::{self, Descriptor};
use crate::shape::Attrs;
use crate::{Object, RootedValue, Tables};

/// The objects generators need.
pub(crate) struct GeneratorIntrinsics {
    /// %GeneratorFunction.prototype%: the prototype of generator
    /// functions.
    pub(crate) function_prototype: Global<Object>,
    /// %GeneratorPrototype% (%GeneratorFunction.prototype.prototype%).
    pub(crate) prototype: Global<Object>,
    /// %AsyncFunction.prototype% (§27.7.3, task 1.12g): the prototype of
    /// async functions.
    pub(crate) async_function_prototype: Global<Object>,
    /// The `return` and `throw` atoms (`yield*`).
    pub(crate) return_atom: Global<crate::JsString>,
    pub(crate) throw_atom: Global<crate::JsString>,
}

/// Makes the generator intrinsics. Needs the symbols and the iterator
/// intrinsics.
pub(crate) fn make_intrinsics(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
) -> Result<GeneratorIntrinsics, ()> {
    let sym = intr.symbols.as_ref().ok_or(())?;
    let iters = intr.iterators.as_ref().ok_or(())?;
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
    // %IteratorPrototype%: %ArrayIteratorPrototype%'s prototype.
    let iterator_prototype = s.scope(|n| -> Result<Global<Object>, ()> {
        let aip = iters.array_iterator_prototype.get(n.nogc());
        let p = object::prototype(n.nogc(), aip).ok_or(())?;
        Ok(n.nogc().global(p))
    })?;
    // %GeneratorFunction.prototype% (§27.3.3): an ordinary object
    // inheriting Function.prototype.
    let function_prototype = ordinary(s, tables, &intr.function_prototype)?;
    // %GeneratorPrototype% (§27.5.1): an ordinary object inheriting
    // %IteratorPrototype%.
    let prototype = ordinary(s, tables, &iterator_prototype)?;
    // %GeneratorFunction% (§27.3.1-2): `length` 1, `prototype` neither
    // writable nor configurable.
    let constructor = new_builtin(
        s,
        tables,
        intr,
        Builtin::GeneratorFunction,
        "GeneratorFunction",
        1,
        None,
    )?;
    let (cv, fpv, pv) = (
        value_of(&constructor, s),
        value_of(&function_prototype, s),
        value_of(&prototype, s),
    );
    define_value(s, tables, &constructor, "prototype", fpv, Attrs(0))?;
    // %GeneratorFunction.prototype%.constructor and .prototype
    // (§27.3.3.1-2): configurable only.
    define_value(
        s,
        tables,
        &function_prototype,
        "constructor",
        cv,
        Attrs::CONFIGURABLE,
    )?;
    define_value(
        s,
        tables,
        &function_prototype,
        "prototype",
        pv,
        Attrs::CONFIGURABLE,
    )?;
    // %GeneratorPrototype%.constructor (§27.5.1.1): configurable only.
    define_value(
        s,
        tables,
        &prototype,
        "constructor",
        fpv,
        Attrs::CONFIGURABLE,
    )?;
    // next, return, throw (§27.5.1.2-4).
    for (b, name) in [
        (Builtin::GeneratorProtoNext, "next"),
        (Builtin::GeneratorProtoReturn, "return"),
        (Builtin::GeneratorProtoThrow, "throw"),
    ] {
        let f = new_builtin(s, tables, intr, b, name, 1, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, &prototype, name, fv, METHOD)?;
    }
    // @@toStringTag (§27.3.3.3, §27.5.1.5): configurable only.
    for (o, tag) in [
        (&function_prototype, "GeneratorFunction"),
        (&prototype, "Generator"),
    ] {
        define_symbol_or_name(s, tables, o, Key::Symbol(to_string_tag), |n| {
            match crate::string::alloc_str(n, tag) {
                Ok(t) => {
                    let t = t.bind(n.nogc());
                    Descriptor::data(RootedValue::String(n.root(t)), Attrs::CONFIGURABLE)
                }
                Err(_) => Descriptor::default(),
            }
        })?;
    }
    // %AsyncFunction% and %AsyncFunction.prototype% (§27.7.1-3, task
    // 1.12g): the same shape as the generator ones, without a
    // `prototype` on the prototype.
    let async_function_prototype = ordinary(s, tables, &intr.function_prototype)?;
    let async_constructor = new_builtin(
        s,
        tables,
        intr,
        Builtin::AsyncFunction,
        "AsyncFunction",
        1,
        None,
    )?;
    let (acv, afpv) = (
        value_of(&async_constructor, s),
        value_of(&async_function_prototype, s),
    );
    define_value(s, tables, &async_constructor, "prototype", afpv, Attrs(0))?;
    define_value(
        s,
        tables,
        &async_function_prototype,
        "constructor",
        acv,
        Attrs::CONFIGURABLE,
    )?;
    define_symbol_or_name(
        s,
        tables,
        &async_function_prototype,
        Key::Symbol(to_string_tag),
        |n| match crate::string::alloc_str(n, "AsyncFunction") {
            Ok(t) => {
                let t = t.bind(n.nogc());
                Descriptor::data(RootedValue::String(n.root(t)), Attrs::CONFIGURABLE)
            }
            Err(_) => Descriptor::default(),
        },
    )?;
    let mut atom = |s: &mut Scope<'_>, text: &str| -> Result<Global<crate::JsString>, ()> {
        let a = crate::string::atom(s, tables, text)
            .map_err(|_| ())?
            .bind(s.nogc());
        Ok(s.nogc().global(a))
    };
    let return_atom = atom(s, "return")?;
    let throw_atom = atom(s, "throw")?;
    Ok(GeneratorIntrinsics {
        function_prototype,
        prototype,
        async_function_prototype,
        return_atom,
        throw_atom,
    })
}

/// Runs one of this module's built-ins.
pub(super) fn call(it: &mut Interp<'_, '_>, b: Builtin, this: Value, args: &[Value]) -> Completion {
    let mode = match b {
        Builtin::GeneratorProtoNext => Resume::Next,
        Builtin::GeneratorProtoReturn => Resume::Return,
        Builtin::GeneratorProtoThrow => Resume::Throw,
        // %GeneratorFunction% and %AsyncFunction%: CreateDynamicFunction
        // needs `eval`'s parser entry points (Phase 2).
        _ => return it.fail(),
    };
    // GeneratorValidate step 1 (§27.5.3.2): RequireInternalSlot(generator,
    // [[GeneratorState]]); step 2 checks a [[GeneratorBrand]] that is
    // empty for every generator a generator function makes.
    if it.generator_cell(this).is_none() {
        return type_error(it, "not a generator object");
    }
    // next(value) / return(value) / throw(exception) (§27.5.1.2-4): the
    // generator object is `this`, rooted by the caller.
    let v = args.first().copied().unwrap_or(Value::UNDEFINED);
    it.generator_resume(this, mode, v)
}
