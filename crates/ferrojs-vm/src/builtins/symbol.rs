//! The `Symbol` constructor, its functions and well-known symbols, and
//! `Symbol.prototype` (ECMA-262 §20.4), task 1.13c (D-073).
//!
//! Symbol wrapper objects come with 1.13d: `thisSymbolValue` of an
//! object fails cleanly until then.

use ferrojs_bytecode::Completion;
use ferrojs_core::gc::{Global, Scope};
use ferrojs_value::Value;

use super::props::{self, type_error};
use super::{define_value, new_builtin, value_of, Builtin, METHOD};
use crate::interp::{rooted, Interp, Intrinsics};
use crate::object::{self, Descriptor};
use crate::shape::Attrs;
use crate::symbol::{self, Symbol};
use crate::{Object, RootedValue, Tables};

/// The well-known symbols (§6.1.5.1, Table 1), in this order in
/// [`SymbolIntrinsics::well_known`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub(crate) enum WellKnown {
    AsyncIterator,
    HasInstance,
    IsConcatSpreadable,
    Iterator,
    Match,
    MatchAll,
    Replace,
    Search,
    Species,
    Split,
    ToPrimitive,
    ToStringTag,
    Unscopables,
}

/// Each well-known symbol's property name on `Symbol` (its description
/// is "Symbol." and this).
const WELL_KNOWN: [(WellKnown, &str); 13] = [
    (WellKnown::AsyncIterator, "asyncIterator"),
    (WellKnown::HasInstance, "hasInstance"),
    (WellKnown::IsConcatSpreadable, "isConcatSpreadable"),
    (WellKnown::Iterator, "iterator"),
    (WellKnown::Match, "match"),
    (WellKnown::MatchAll, "matchAll"),
    (WellKnown::Replace, "replace"),
    (WellKnown::Search, "search"),
    (WellKnown::Species, "species"),
    (WellKnown::Split, "split"),
    (WellKnown::ToPrimitive, "toPrimitive"),
    (WellKnown::ToStringTag, "toStringTag"),
    (WellKnown::Unscopables, "unscopables"),
];

/// `%Symbol%`, `%Symbol.prototype%` and the well-known symbols.
pub(crate) struct SymbolIntrinsics {
    pub(crate) constructor: Global<Object>,
    pub(crate) prototype: Global<Object>,
    pub(crate) well_known: Vec<Global<Symbol>>,
}

impl SymbolIntrinsics {
    /// Well-known symbol `w` as a value.
    pub(crate) fn get(&self, s: &Scope<'_>, w: WellKnown) -> Value {
        symbol::value(self.well_known[w as usize].get(s.nogc()))
    }
}

/// Makes `Symbol`, `Symbol.prototype` and the well-known symbols.
pub(crate) fn make_intrinsics(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
) -> Result<SymbolIntrinsics, ()> {
    let mut well_known = Vec::with_capacity(WELL_KNOWN.len());
    for (_, name) in WELL_KNOWN {
        let g = s.scope(|n| -> Result<Global<Symbol>, ()> {
            let d = crate::string::alloc_str(n, &format!("Symbol.{name}"))
                .map_err(|_| ())?
                .bind(n.nogc());
            let d = n.root(d);
            let sym = symbol::new_symbol(n, RootedValue::String(d))
                .map_err(|_| ())?
                .bind(n.nogc());
            Ok(n.nogc().global(sym))
        })?;
        well_known.push(g);
    }
    // %Symbol.prototype% is an ordinary object (§20.4.3).
    let prototype = s.scope(|n| -> Result<Global<Object>, ()> {
        let p = n.root(intr.object_prototype.get(n.nogc()));
        let o = object::new_object(n, tables, Some(p), object::DEFAULT_INLINE)
            .map_err(|_| ())?
            .bind(n.nogc());
        Ok(n.nogc().global(o))
    })?;
    let constructor = new_builtin(s, tables, intr, Builtin::Symbol, "Symbol", 0, None)?;
    let (cv, pv) = (value_of(&constructor, s), value_of(&prototype, s));
    define_value(s, tables, &constructor, "prototype", pv, Attrs(0))?;
    define_value(s, tables, &prototype, "constructor", cv, METHOD)?;
    for (b, name, length) in [
        (Builtin::SymbolFor, "for", 1),
        (Builtin::SymbolKeyFor, "keyFor", 1),
    ] {
        let f = new_builtin(s, tables, intr, b, name, length, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, &constructor, name, fv, METHOD)?;
    }
    // The well-known symbols: not writable, enumerable or configurable
    // (§20.4.2).
    for (i, (_, name)) in WELL_KNOWN.iter().enumerate() {
        let v = symbol::value(well_known[i].get(s.nogc()));
        define_value(s, tables, &constructor, name, v, Attrs(0))?;
    }
    for (b, name) in [
        (Builtin::SymbolProtoToString, "toString"),
        (Builtin::SymbolProtoValueOf, "valueOf"),
    ] {
        let f = new_builtin(s, tables, intr, b, name, 0, None)?;
        let fv = value_of(&f, s);
        define_value(s, tables, &prototype, name, fv, METHOD)?;
    }
    let to_primitive = symbol::value(well_known[WellKnown::ToPrimitive as usize].get(s.nogc()));
    let to_string_tag = symbol::value(well_known[WellKnown::ToStringTag as usize].get(s.nogc()));
    // Symbol.prototype.description: an accessor with a getter only,
    // configurable (§20.4.3.2).
    let getter = new_builtin(
        s,
        tables,
        intr,
        Builtin::SymbolProtoDescription,
        "get description",
        0,
        None,
    )?;
    define_symbol_or_name(s, tables, &prototype, Key::Name("description"), |n| {
        let g = n.root(getter.get(n.nogc()));
        Descriptor::accessor(
            RootedValue::Object(g),
            RootedValue::Primitive(Value::UNDEFINED),
            Attrs::CONFIGURABLE,
        )
    })?;
    // Symbol.prototype[@@toPrimitive]: not writable or enumerable,
    // configurable, named "[Symbol.toPrimitive]" (§20.4.3.5).
    let f = new_builtin(
        s,
        tables,
        intr,
        Builtin::SymbolProtoToPrimitive,
        "[Symbol.toPrimitive]",
        1,
        None,
    )?;
    define_symbol_or_name(s, tables, &prototype, Key::Symbol(to_primitive), |n| {
        let f = n.root(f.get(n.nogc()));
        Descriptor::data(RootedValue::Object(f), Attrs::CONFIGURABLE)
    })?;
    // Symbol.prototype[@@toStringTag] = "Symbol", configurable (§20.4.3.6).
    define_symbol_or_name(s, tables, &prototype, Key::Symbol(to_string_tag), |n| {
        let t = crate::string::alloc_str(n, "Symbol")
            .map(|t| t.bind(n.nogc()))
            .map(|t| n.root(t));
        match t {
            Ok(t) => Descriptor::data(RootedValue::String(t), Attrs::CONFIGURABLE),
            Err(_) => Descriptor::default(),
        }
    })?;
    Ok(SymbolIntrinsics {
        constructor,
        prototype,
        well_known,
    })
}

/// A property key while the intrinsics are made.
pub(super) enum Key<'k> {
    Name(&'k str),
    Symbol(Value),
}

/// Defines property `key` of `o` with the descriptor `desc` makes.
pub(super) fn define_symbol_or_name(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    o: &Global<Object>,
    key: Key<'_>,
    desc: impl for<'n> FnOnce(&mut Scope<'n>) -> Descriptor<'n>,
) -> Result<(), ()> {
    s.scope(|n| {
        let k = match key {
            Key::Name(text) => {
                let a = crate::string::atom(n, tables, text)
                    .map_err(|_| ())?
                    .bind(n.nogc());
                n.root(a)
            }
            Key::Symbol(v) => {
                let sym = symbol::of_value(n.nogc(), v).ok_or(())?;
                n.root(symbol::key_cell(sym))
            }
        };
        let o = n.root(o.get(n.nogc()));
        let d = desc(n);
        if d.value.is_none() && d.get.is_none() {
            return Err(());
        }
        match object::define_property(n, o, k, d) {
            Ok(true) => Ok(()),
            _ => Err(()),
        }
    })
}

/// Defines `o[@@toStringTag]` as `tag`, configurable only: what every
/// built-in object with a tag has.
pub(super) fn define_to_string_tag(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
    o: &Global<Object>,
    tag: &str,
) -> Result<(), ()> {
    let sym = intr.symbols.as_ref().ok_or(())?;
    let key = symbol::value(sym.well_known[WellKnown::ToStringTag as usize].get(s.nogc()));
    define_symbol_or_name(s, tables, o, Key::Symbol(key), |n| {
        let t = crate::string::alloc_str(n, tag)
            .map(|t| t.bind(n.nogc()))
            .map(|t| n.root(t));
        match t {
            Ok(t) => Descriptor::data(RootedValue::String(t), Attrs::CONFIGURABLE),
            Err(_) => Descriptor::default(),
        }
    })
}

/// Defines the `@@species` getter of constructor `o` (§23.1.2.5,
/// §27.2.4.9): an accessor without a setter, configurable, that returns
/// its `this`.
pub(super) fn define_species(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
    o: &Global<Object>,
) -> Result<(), ()> {
    let sym = intr.symbols.as_ref().ok_or(())?;
    let key = symbol::value(sym.well_known[WellKnown::Species as usize].get(s.nogc()));
    let b = Builtin::SpeciesGetter;
    let getter = new_builtin(s, tables, intr, b, b.name(), 0, None)?;
    define_symbol_or_name(s, tables, o, Key::Symbol(key), |n| {
        let g = n.root(getter.get(n.nogc()));
        Descriptor::accessor(
            RootedValue::Object(g),
            RootedValue::Primitive(Value::UNDEFINED),
            Attrs::CONFIGURABLE,
        )
    })
}

/// Well-known symbol `w` as a property key.
pub(super) fn well_known_key(it: &Interp<'_, '_>, w: WellKnown) -> props::PropKey {
    let sym = symbol::of_value(it.s.nogc(), well_known(it, w)).expect("a symbol");
    props::PropKey::Symbol(sym.offset())
}

/// Runs `Symbol` or one of its functions.
pub(super) fn call(
    it: &mut Interp<'_, '_>,
    b: Builtin,
    this: Value,
    args: &[Value],
    new_target: Value,
) -> Completion {
    let arg = |i: usize| args.get(i).copied().unwrap_or(Value::UNDEFINED);
    match b {
        Builtin::Symbol => construct(it, arg(0), new_target),
        Builtin::SymbolFor => symbol_for(it, arg(0)),
        Builtin::SymbolKeyFor => key_for(it, arg(0)),
        Builtin::SymbolProtoToString => {
            // Step 1. Let sym be ? ThisSymbolValue(this value).
            let sym = this_symbol_value(it, this)?;
            // Step 2. Return SymbolDescriptiveString(sym).
            let units = descriptive_string(it, sym);
            it.make_string(&units)
        }
        // §20.4.3.4 and §20.4.3.5: ? ThisSymbolValue(this value).
        Builtin::SymbolProtoValueOf | Builtin::SymbolProtoToPrimitive => {
            this_symbol_value(it, this)
        }
        Builtin::SymbolProtoDescription => {
            // Step 1-2. Let sym be ? ThisSymbolValue(s).
            let sym = this_symbol_value(it, this)?;
            // Step 3. Return sym.[[Description]].
            let cell = symbol::of_value(it.s.nogc(), sym).expect("a symbol");
            Ok(symbol::description(it.s.nogc(), cell))
        }
        _ => unreachable!("not a Symbol built-in"),
    }
}

/// `Symbol([description])` (§20.4.1.1).
fn construct(it: &mut Interp<'_, '_>, description: Value, new_target: Value) -> Completion {
    // Step 1. If NewTarget is not undefined, throw a TypeError.
    if !new_target.is_undefined() {
        return type_error(it, "Symbol is not a constructor");
    }
    // Step 2-3. descString: undefined, or ? ToString(description).
    let desc = if description.is_undefined() {
        Value::UNDEFINED
    } else {
        let units = props::to_string(it, description)?;
        let v = it.make_string(&units)?;
        props::keep(it, v)?;
        v
    };
    // Step 4. A new Symbol whose [[Description]] is descString.
    new_symbol_value(it, desc)
}

/// A new symbol with description `desc` (reachable, or a primitive).
fn new_symbol_value(it: &mut Interp<'_, '_>, desc: Value) -> Completion {
    let made = it.s.scope(|n| {
        let Some(d) = rooted(n, desc) else {
            return Ok(None);
        };
        symbol::new_symbol(n, d).map(|sym| Some(symbol::value(sym.bind(n.nogc()))))
    });
    match made {
        Ok(Some(v)) => Ok(v),
        Ok(None) => it.fail(),
        Err(_) => Err(it.out_of_memory()),
    }
}

/// `Symbol.for(key)` (§20.4.2.2).
fn symbol_for(it: &mut Interp<'_, '_>, key: Value) -> Completion {
    // Step 1. Let stringKey be ? ToString(key).
    let units = props::to_string(it, key)?;
    // Step 2. A registry entry with that key: its symbol.
    if let Some(g) = it.tables.symbol_registry.get(&units) {
        return Ok(symbol::value(g.get(it.s.nogc())));
    }
    // Steps 3-5. A new symbol, described by stringKey, recorded.
    let desc = it.make_string(&units)?;
    props::keep(it, desc)?;
    let v = new_symbol_value(it, desc)?;
    let cell = symbol::of_value(it.s.nogc(), v).expect("a new symbol");
    let g = it.s.nogc().global(cell);
    it.tables.registered_symbols.insert(cell.offset());
    it.tables.symbol_registry.insert(units, g);
    // Step 6. Return newSymbol.
    Ok(v)
}

/// `Symbol.keyFor(sym)` (§20.4.2.6).
fn key_for(it: &mut Interp<'_, '_>, sym: Value) -> Completion {
    // Step 1. If sym is not a Symbol, throw a TypeError.
    let nogc = it.s.nogc();
    let Some(cell) = symbol::of_value(nogc, sym) else {
        return type_error(it, "Symbol.keyFor needs a symbol");
    };
    // Step 2. KeyForSymbol(sym) (§20.4.5.1): the registry's key, or
    // undefined. A registered symbol's description is its key.
    let registered = it.tables.registered_symbols.contains(&cell.offset());
    if registered {
        Ok(symbol::description(nogc, cell))
    } else {
        Ok(Value::UNDEFINED)
    }
}

/// ThisSymbolValue(`v`) (§20.4.3.4.1): a symbol is itself, a Symbol
/// object (task 1.13d) its \[\[SymbolData\]\]; anything else is a
/// TypeError.
fn this_symbol_value(it: &mut Interp<'_, '_>, v: Value) -> Completion {
    if symbol::of_value(it.s.nogc(), v).is_some() {
        return Ok(v);
    }
    match super::primitives::wrapped(it, v) {
        Some(w) if symbol::of_value(it.s.nogc(), w).is_some() => Ok(w),
        _ => type_error(it, "not a symbol"),
    }
}

/// SymbolDescriptiveString(`sym`) (§20.4.3.3.1): "Symbol(" description
/// ")".
pub(crate) fn descriptive_string(it: &Interp<'_, '_>, sym: Value) -> Vec<u16> {
    let nogc = it.s.nogc();
    let cell = symbol::of_value(nogc, sym).expect("a symbol");
    let desc = symbol::description(nogc, cell);
    let mut out: Vec<u16> = "Symbol(".encode_utf16().collect();
    if !desc.is_undefined() {
        out.extend(it.text(desc).unwrap_or_default());
    }
    out.push(u16::from(b')'));
    out
}

/// The value of well-known symbol `w`.
pub(crate) fn well_known(it: &Interp<'_, '_>, w: WellKnown) -> Value {
    let sym = it
        .intrinsics
        .symbols
        .as_ref()
        .expect("made with the intrinsics");
    sym.get(it.s, w)
}
