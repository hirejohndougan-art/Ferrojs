//! The `String` constructor (ECMA-262 §22.1.1), called as a function.
//! The rest of `String` is task 1.13e; `new String` makes a wrapper
//! object (1.13d).

use ferrojs_bytecode::Completion;
use ferrojs_value::Value;

use super::{checked_len, to_string_units};
use crate::interp::Interp;

/// `String(value)` (§22.1.1.1).
pub(super) fn call(it: &mut Interp<'_, '_>, args: &[Value], new_target: Value) -> Completion {
    if !new_target.is_undefined() {
        // Steps 1-2b. s: "" or ? ToString(value) (a symbol throws).
        let s = match args.first() {
            None => it.make_string(&[])?,
            Some(&v) if v.is_string() => v,
            Some(&v) => {
                let units = to_string_units(it, v)?;
                let units = checked_len(it, units)?;
                it.make_string(&units)?
            }
        };
        super::props::keep(it, s)?;
        // Steps 4-5. StringCreate(s, GetPrototypeFromConstructor(
        // NewTarget, %String.prototype%)).
        return super::primitives::new_string_object(it, s, new_target);
    }
    match args.first() {
        // Step 1. If value is not present, let s be the empty String.
        None => it.make_string(&[]),
        // Step 3: NewTarget is undefined, return s (a string argument is
        // already its own result).
        Some(&v) if v.is_string() => Ok(v),
        // Step 2a. If NewTarget is undefined and value is a Symbol,
        // return SymbolDescriptiveString(value).
        Some(&v) if crate::symbol::of_value(it.s.nogc(), v).is_some() => {
            let units = super::symbol::descriptive_string(it, v);
            it.make_string(&units)
        }
        Some(&v) => {
            // Step 2b. Let s be ? ToString(value).
            let units = to_string_units(it, v)?;
            let units = checked_len(it, units)?;
            // Step 3. If NewTarget is undefined, return s.
            it.make_string(&units)
        }
    }
}
