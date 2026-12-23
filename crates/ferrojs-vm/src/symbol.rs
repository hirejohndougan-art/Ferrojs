//! Symbol values (ECMA-262 §6.1.5.1), task 1.13c (D-073).
//!
//! A symbol is a `Symbol` cell (kind 13, 16 bytes):
//!
//! ```text
//!  0  header       kind
//!  8  description  a string value or `undefined`
//! ```
//!
//! A symbol value is `Value::other(OtherKind::Symbol, cell)`. Symbols are
//! property keys by identity: shapes compare and hash keys by their cell
//! offset (D-060), so a symbol cell is stored where an atom would be.
//! The object model's key parameters are typed `JsString`; a symbol key
//! is passed as its cell cast to that type ([`key_cell`]), and
//! [`is_symbol_cell`] tells the two apart when keys are listed.

use ferrojs_core::gc::Scope;
use ferrojs_core::{AllocError, Gc, NoGc, Unbound};
use ferrojs_value::{HeapRef, Kind, OtherKind, Value};

use crate::{CellKind, JsString, RootedValue};

/// Type marker for symbol cells.
pub struct Symbol;

pub(crate) const DESCRIPTION: u32 = 8;
pub(crate) const SIZE: u32 = 16;

/// A new symbol with `description` (a string or `undefined`, rooted).
pub fn new_symbol(
    s: &mut Scope<'_>,
    description: RootedValue<'_>,
) -> Result<Unbound<Symbol>, AllocError> {
    let cell = s.alloc::<Symbol>(SIZE)?;
    let nogc = s.nogc();
    let sym = cell.bind(nogc);
    nogc.write_u64(sym, 0, CellKind::Symbol as u64);
    let (bits, _) = description.resolve(nogc);
    // An initializing store into a cell allocated just now.
    nogc.write_value_bits(sym, DESCRIPTION, bits, None::<Gc<'_, ()>>);
    Ok(sym.unbind())
}

/// The symbol value of cell `sym`.
pub fn value(sym: Gc<'_, Symbol>) -> Value {
    Value::other(OtherKind::Symbol, HeapRef(sym.offset()))
}

/// The symbol cell of `v`, if it is a live symbol.
pub fn of_value<'a>(nogc: NoGc<'a>, v: Value) -> Option<Gc<'a, Symbol>> {
    let Kind::Other(OtherKind::Symbol, HeapRef(r)) = v.kind() else {
        return None;
    };
    let sym = nogc.handle::<Symbol>(r)?;
    (nogc.read_u8(sym, 0) == CellKind::Symbol as u8).then_some(sym)
}

/// The symbol's \[\[Description\]\]: a string value or `undefined`.
pub fn description(nogc: NoGc<'_>, sym: Gc<'_, Symbol>) -> Value {
    Value::from_bits_checked(nogc.read_u64(sym, DESCRIPTION)).unwrap_or(Value::UNDEFINED)
}

/// The cell to pass as a property key for symbol `sym`.
pub fn key_cell(sym: Gc<'_, Symbol>) -> Gc<'_, JsString> {
    sym.cast::<JsString>()
}

/// Whether property key cell `k` is a symbol (else it is an atom).
pub fn is_symbol_cell(nogc: NoGc<'_>, k: Gc<'_, JsString>) -> bool {
    nogc.read_u8(k, 0) == CellKind::Symbol as u8
}

/// Whether `k` is a valid property key cell: an atom or a symbol.
pub fn is_key(nogc: NoGc<'_>, k: Gc<'_, JsString>) -> bool {
    is_symbol_cell(nogc, k) || crate::string::is_atom(nogc, k)
}
