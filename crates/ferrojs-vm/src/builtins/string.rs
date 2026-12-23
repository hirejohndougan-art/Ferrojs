//! The `String` constructor (ECMA-262 §22.1.1), called as a function.
//! The rest of `String` is task 1.13e; wrapper objects (`new String`) are
//! 1.13d.

use ferrojs_bytecode::Completion;
use ferrojs_value::Value;

use super::{checked_len, to_string_units};
use crate::interp::Interp;

/// `String(value)` (§22.1.1.1).
pub(super) fn call(it: &mut Interp<'_, '_>, args: &[Value], new_target: Value) -> Completion {
    if !new_target.is_undefined() {
        // Step 4 makes a String exotic object: wrapper objects come with
        // 1.13d.
        return it.fail();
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
