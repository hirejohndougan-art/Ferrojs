//! The operators' slow paths for objects and symbols (task 1.13d,
//! D-074): ToPrimitive, ToNumber and ToString through the built-ins,
//! which can call script code. The operands are in registers (reachable);
//! a converted left operand is kept as a temporary while the right one
//! converts.

use ferrojs_bytecode::number::{self, CompareOp, UnaryOp};
use ferrojs_bytecode::{Completion, Thrown};
use ferrojs_value::{Kind, Value};

use super::Interp;
use crate::builtins::convert::{self, Hint};
use crate::builtins::ErrorType;

/// Whether `v` needs a slow path: an object or a symbol (BigInts don't
/// exist yet).
#[inline]
pub(super) fn slow(v: Value) -> bool {
    matches!(v.kind(), Kind::Object(_) | Kind::Other(..))
}

impl Interp<'_, '_> {
    /// ToPrimitive of `a` then `b` with `hint`.
    fn primitives(&mut self, a: Value, b: Value, hint: Hint) -> Result<(Value, Value), Thrown> {
        let pa = convert::to_primitive(self, a, hint)?;
        let mark = self.temps_mark();
        self.push_temp(pa)?;
        let pb = convert::to_primitive(self, b, hint);
        self.pop_temps(mark);
        Ok((pa, pb?))
    }

    /// `a + b` with an object or symbol operand (§13.15.3
    /// ApplyStringOrNumericBinaryOperator steps 1-2).
    pub(super) fn add_slow(&mut self, a: Value, b: Value) -> Completion {
        let (pa, pb) = self.primitives(a, b, Hint::Default)?;
        if pa.is_string() || pb.is_string() {
            let mark = self.temps_mark();
            self.push_temp(pa)?;
            self.push_temp(pb)?;
            let r = self.concat_values(pa, pb);
            self.pop_temps(mark);
            return r;
        }
        self.numbers_slow(pa, pb, |x, y| x + y)
    }

    /// A numeric operator: ToNumeric of `a` then `b`, then `f`.
    pub(super) fn numbers_slow(
        &mut self,
        a: Value,
        b: Value,
        f: impl FnOnce(f64, f64) -> f64,
    ) -> Completion {
        let x = convert::to_number(self, a)?;
        let y = convert::to_number(self, b)?;
        Ok(Value::number(f(x, y)))
    }

    /// A relational operator (IsLessThan, §7.2.13): ToPrimitive (number)
    /// of `a` then `b`, then strings by code units or numbers.
    pub(super) fn compare_slow(&mut self, op: Option<CompareOp>, a: Value, b: Value) -> Completion {
        let (pa, pb) = self.primitives(a, b, Hint::Number)?;
        if let Some(o) = self.string_order(pa, pb) {
            return Ok(Value::from_bool(match op {
                None => o.is_lt(),
                Some(CompareOp::Greater) => o.is_gt(),
                Some(CompareOp::LessEq) => o.is_le(),
                Some(CompareOp::GreaterEq) => o.is_ge(),
            }));
        }
        let x = convert::to_number(self, pa)?;
        let y = convert::to_number(self, pb)?;
        Ok(Value::from_bool(match op {
            None => x < y,
            Some(op) => number::compare(op, x, y),
        }))
    }

    /// A unary numeric operator on an object or symbol.
    pub(super) fn unary_slow(&mut self, op: UnaryOp, a: Value) -> Completion {
        let x = convert::to_number(self, a)?;
        Ok(Value::number(number::unary(op, x)))
    }

    /// IsLooselyEqual (§7.2.14) with an object or symbol operand (neither
    /// is null or undefined).
    pub(super) fn loose_equal_slow(&mut self, a: Value, b: Value) -> Completion {
        let object = |v: Value| matches!(v.kind(), Kind::Object(_));
        // Step 1. Same type: strict equality (two objects, two symbols).
        if (object(a) && object(b)) || (!object(a) && !object(b) && slow(a) && slow(b)) {
            return Ok(Value::from_bool(a == b));
        }
        // Steps 10-11. A boolean: compare its number.
        if let Kind::Bool(x) = a.kind() {
            return self.loose_equal_slow(Value::from_i32(i32::from(x)), b);
        }
        if let Kind::Bool(y) = b.kind() {
            return self.loose_equal_slow(a, Value::from_i32(i32::from(y)));
        }
        // Steps 12-13. An object against a string, number or symbol: its
        // ToPrimitive (no hint), then again.
        if object(a) && !object(b) {
            let pa = convert::to_primitive(self, a, Hint::Default)?;
            return self.loose_equal_again(pa, b);
        }
        if object(b) && !object(a) {
            let pb = convert::to_primitive(self, b, Hint::Default)?;
            return self.loose_equal_again(a, pb);
        }
        // Step 15. A symbol against a string or number: false.
        Ok(Value::FALSE)
    }

    /// IsLooselyEqual of two values after a conversion: the operator's
    /// own path for primitives, keeping `a` and `b` reachable.
    fn loose_equal_again(&mut self, a: Value, b: Value) -> Completion {
        if slow(a) || slow(b) {
            return self.loose_equal_slow(a, b);
        }
        let mark = self.temps_mark();
        self.push_temp(a)?;
        self.push_temp(b)?;
        let r = <Self as ferrojs_bytecode::OpCtx>::rt_loose_equal(self, a, b);
        self.pop_temps(mark);
        r
    }

    /// ToString of an object for a template literal.
    pub(super) fn to_string_slow(&mut self, v: Value) -> Completion {
        let units = convert::to_string(self, v)?;
        self.make_string(&units)
    }

    /// ToObject of the sloppy `this` primitive.
    pub(super) fn box_this(&mut self, v: Value) -> Completion {
        convert::to_object(self, v)
    }

    /// A TypeError for a symbol where a string or number is needed.
    #[allow(dead_code)]
    pub(super) fn symbol_error(&mut self) -> Thrown {
        self.throw_error(ErrorType::Type, "cannot convert a symbol")
    }
}
