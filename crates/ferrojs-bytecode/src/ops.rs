//! Every bytecode op, defined once (D-020). See `define.rs` for the
//! syntax and what is generated from this list.
//!
//! Opcode bytes follow definition order, and cached bytecode (later)
//! depends on them: add new ops at the end of a group only when no cache
//! format exists yet, and once one does, bump its version.
//!
//! Phase 1 starts with loads, moves, arithmetic, comparisons, jumps and
//! captured variables; task 1.6 adds what the compiler needs.

use ferrojs_value::Value;

use crate::number::{self, CompareOp, NumericOp, UnaryOp};
#[allow(unused_imports)]
use crate::{
    Completion, Const, Count, EnvSlot, ErrorKind, Feedback, Flow, Func, GlobalKind, Ic, Imm, Label,
    OpCtx, Reg, Thrown,
};

/// `int32 op int32` without overflow, else `number op number`, else `None`.
/// Records the feedback for the fast cases.
#[inline]
fn numeric<C: OpCtx + ?Sized>(
    cx: &mut C,
    ic: Ic,
    a: Value,
    b: Value,
    int: impl FnOnce(i32, i32) -> Option<i32>,
    float: impl FnOnce(f64, f64) -> f64,
) -> Option<Value> {
    if let (Some(x), Some(y)) = (a.as_int32(), b.as_int32()) {
        if let Some(r) = int(x, y) {
            cx.note(ic, Feedback::INT32);
            return Some(Value::from_i32(r));
        }
    }
    if let (Some(x), Some(y)) = (a.as_number(), b.as_number()) {
        cx.note(ic, Feedback::NUMBER);
        return Some(Value::number(float(x, y)));
    }
    None
}

/// Integer multiply that leaves results JS would make `-0` to the double
/// path (`0 * -5` is `-0`, which int32 can't hold).
#[inline]
fn int_mul(x: i32, y: i32) -> Option<i32> {
    match x.checked_mul(y) {
        Some(0) if x < 0 || y < 0 => None,
        r => r,
    }
}

/// The handler body shared by every [`NumericOp`] op: int32 fast path,
/// then number, then the runtime.
#[inline]
fn numeric_op<C: OpCtx + ?Sized>(
    cx: &mut C,
    op: NumericOp,
    dst: Reg,
    lhs: Reg,
    rhs: Reg,
    ic: Ic,
) -> Flow {
    let (a, b) = (cx.reg(lhs), cx.reg(rhs));
    if let Some(r) = numeric(
        cx,
        ic,
        a,
        b,
        |x, y| number::numeric_int(op, x, y),
        |x, y| number::numeric(op, x, y),
    ) {
        cx.set(dst, r);
        return Flow::Next;
    }
    cx.note(ic, Feedback::OTHER);
    let c = cx.rt_numeric(op, a, b);
    cx.complete(dst, c)
}

/// The handler body shared by every [`CompareOp`] op.
#[inline]
fn compare_op<C: OpCtx + ?Sized>(
    cx: &mut C,
    op: CompareOp,
    dst: Reg,
    lhs: Reg,
    rhs: Reg,
    ic: Ic,
) -> Flow {
    let (a, b) = (cx.reg(lhs), cx.reg(rhs));
    if let (Some(x), Some(y)) = (a.as_number(), b.as_number()) {
        let fb = if a.is_int32() && b.is_int32() {
            Feedback::INT32
        } else {
            Feedback::NUMBER
        };
        cx.note(ic, fb);
        cx.set(dst, Value::from_bool(number::compare(op, x, y)));
        return Flow::Next;
    }
    cx.note(ic, Feedback::OTHER);
    let c = cx.rt_compare(op, a, b);
    cx.complete(dst, c)
}

/// The handler body shared by every [`UnaryOp`] op.
#[inline]
fn unary_op<C: OpCtx + ?Sized>(cx: &mut C, op: UnaryOp, dst: Reg, src: Reg, ic: Ic) -> Flow {
    let a = cx.reg(src);
    if let Some(r) = a.as_int32().and_then(|x| number::unary_int(op, x)) {
        cx.note(ic, Feedback::INT32);
        cx.set(dst, Value::from_i32(r));
        return Flow::Next;
    }
    if let Some(x) = a.as_number() {
        cx.note(ic, Feedback::NUMBER);
        cx.set(dst, Value::number(number::unary(op, x)));
        return Flow::Next;
    }
    cx.note(ic, Feedback::OTHER);
    let c = cx.rt_unary(op, a);
    cx.complete(dst, c)
}

/// The op list, with room for extra ops at the end (the `padding-ops`
/// feature adds unused ones to measure dispatch against the op count,
/// D-052).
macro_rules! all_ops {
    ($($extra:tt)*) => {
define_ops! {
    /// `dst = src`.
    Mov(mov) { dst: Reg, src: Reg }
        flags()
        handler(cx) {
            let v = cx.reg(src);
            cx.set(dst, v);
            Flow::Next
        }

    /// `dst = undefined`.
    LoadUndefined(load_undefined) { dst: Reg }
        flags()
        handler(cx) {
            cx.set(dst, Value::UNDEFINED);
            Flow::Next
        }

    /// `dst = null`.
    LoadNull(load_null) { dst: Reg }
        flags()
        handler(cx) {
            cx.set(dst, Value::NULL);
            Flow::Next
        }

    /// `dst = true`.
    LoadTrue(load_true) { dst: Reg }
        flags()
        handler(cx) {
            cx.set(dst, Value::TRUE);
            Flow::Next
        }

    /// `dst = false`.
    LoadFalse(load_false) { dst: Reg }
        flags()
        handler(cx) {
            cx.set(dst, Value::FALSE);
            Flow::Next
        }

    /// `dst = value` (an int32 immediate).
    LoadInt(load_int) { dst: Reg, value: Imm }
        flags()
        handler(cx) {
            cx.set(dst, Value::from_i32(value.0));
            Flow::Next
        }

    /// `dst = constants[index]`.
    LoadConst(load_const) { dst: Reg, index: Const }
        flags()
        handler(cx) {
            let v = cx.constant(index);
            cx.set(dst, v);
            Flow::Next
        }

    /// `dst = lhs + rhs` (ApplyStringOrNumericBinaryOperator, `+`).
    Add(add) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            let (a, b) = (cx.reg(lhs), cx.reg(rhs));
            if let Some(r) = numeric(cx, ic, a, b, i32::checked_add, |x, y| x + y) {
                cx.set(dst, r);
                return Flow::Next;
            }
            cx.note(ic, Feedback::OTHER);
            let c = cx.rt_add(a, b);
            cx.complete(dst, c)
        }

    /// `dst = lhs - rhs`.
    Sub(sub) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            let (a, b) = (cx.reg(lhs), cx.reg(rhs));
            if let Some(r) = numeric(cx, ic, a, b, i32::checked_sub, |x, y| x - y) {
                cx.set(dst, r);
                return Flow::Next;
            }
            cx.note(ic, Feedback::OTHER);
            let c = cx.rt_sub(a, b);
            cx.complete(dst, c)
        }

    /// `dst = lhs * rhs`.
    Mul(mul) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            let (a, b) = (cx.reg(lhs), cx.reg(rhs));
            if let Some(r) = numeric(cx, ic, a, b, int_mul, |x, y| x * y) {
                cx.set(dst, r);
                return Flow::Next;
            }
            cx.note(ic, Feedback::OTHER);
            let c = cx.rt_mul(a, b);
            cx.complete(dst, c)
        }

    /// `dst = lhs < rhs`.
    LessThan(less_than) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            let (a, b) = (cx.reg(lhs), cx.reg(rhs));
            if let (Some(x), Some(y)) = (a.as_int32(), b.as_int32()) {
                cx.note(ic, Feedback::INT32);
                cx.set(dst, Value::from_bool(x < y));
                return Flow::Next;
            }
            if let (Some(x), Some(y)) = (a.as_number(), b.as_number()) {
                cx.note(ic, Feedback::NUMBER);
                cx.set(dst, Value::from_bool(x < y));
                return Flow::Next;
            }
            cx.note(ic, Feedback::OTHER);
            let c = cx.rt_less_than(a, b);
            cx.complete(dst, c)
        }

    /// `dst = lhs === rhs` (IsStrictlyEqual).
    StrictEqual(strict_equal) { dst: Reg, lhs: Reg, rhs: Reg }
        flags()
        handler(cx) {
            let (a, b) = (cx.reg(lhs), cx.reg(rhs));
            let eq = match (a.as_number(), b.as_number()) {
                (Some(x), Some(y)) => x == y,
                _ => cx.rt_strict_equal(a, b),
            };
            cx.set(dst, Value::from_bool(eq));
            Flow::Next
        }

    /// `dst = !src`.
    Not(not) { dst: Reg, src: Reg }
        flags()
        handler(cx) {
            let v = cx.reg(src);
            let b = cx.to_boolean(v);
            cx.set(dst, Value::from_bool(!b));
            Flow::Next
        }

    /// Jumps forward to `target`.
    Jump(jump) { target: Label }
        flags(jump)
        handler(cx) {
            Flow::Jump(target)
        }

    /// Jumps forward to `target` if ToBoolean(`cond`) is true.
    JumpIfTrue(jump_if_true) { cond: Reg, target: Label }
        flags(branch)
        handler(cx) {
            let v = cx.reg(cond);
            if cx.to_boolean(v) { Flow::Jump(target) } else { Flow::Next }
        }

    /// Jumps forward to `target` if ToBoolean(`cond`) is false.
    JumpIfFalse(jump_if_false) { cond: Reg, target: Label }
        flags(branch)
        handler(cx) {
            let v = cx.reg(cond);
            if cx.to_boolean(v) { Flow::Next } else { Flow::Jump(target) }
        }

    /// Loop back-edge: checks for interrupts (D-007), then jumps backward
    /// to `target`. The only op allowed to jump backward.
    JumpLoop(jump_loop) { target: Label }
        flags(jump, loop_edge, may_throw, may_gc)
        handler(cx) {
            match cx.check_interrupt() {
                Flow::Next => Flow::Jump(target),
                other => other,
            }
        }

    /// `dst = ` the captured variable at `slot`.
    LoadEnv(load_env) { dst: Reg, slot: EnvSlot }
        flags(may_throw)
        handler(cx) {
            let c = cx.env_get(slot);
            cx.complete(dst, c)
        }

    /// The captured variable at `slot` ` = src`.
    StoreEnv(store_env) { slot: EnvSlot, src: Reg }
        flags(may_throw)
        handler(cx) {
            let v = cx.reg(src);
            match cx.env_set(slot, v) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Returns `value` from the function.
    Return(ret) { value: Reg }
        flags(terminator)
        handler(cx) {
            Flow::Return(cx.reg(value))
        }

    /// Throws `value`.
    Throw(throw) { value: Reg }
        flags(terminator, may_throw)
        handler(cx) {
            let v = cx.reg(value);
            cx.throw(v)
        }

    /// `dst = lhs / rhs`.
    Div(div) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            numeric_op(cx, NumericOp::Div, dst, lhs, rhs, ic)
        }

    /// `dst = lhs % rhs`.
    Rem(rem) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            numeric_op(cx, NumericOp::Rem, dst, lhs, rhs, ic)
        }

    /// `dst = lhs ** rhs`.
    Exp(exp) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            numeric_op(cx, NumericOp::Exp, dst, lhs, rhs, ic)
        }

    /// `dst = lhs & rhs`.
    BitAnd(bit_and) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            numeric_op(cx, NumericOp::BitAnd, dst, lhs, rhs, ic)
        }

    /// `dst = lhs | rhs`.
    BitOr(bit_or) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            numeric_op(cx, NumericOp::BitOr, dst, lhs, rhs, ic)
        }

    /// `dst = lhs ^ rhs`.
    BitXor(bit_xor) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            numeric_op(cx, NumericOp::BitXor, dst, lhs, rhs, ic)
        }

    /// `dst = lhs << rhs`.
    Shl(shl) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            numeric_op(cx, NumericOp::Shl, dst, lhs, rhs, ic)
        }

    /// `dst = lhs >> rhs`.
    Shr(shr) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            numeric_op(cx, NumericOp::Shr, dst, lhs, rhs, ic)
        }

    /// `dst = lhs >>> rhs`.
    UShr(ushr) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            numeric_op(cx, NumericOp::UShr, dst, lhs, rhs, ic)
        }

    /// `dst = lhs > rhs`.
    GreaterThan(greater_than) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            compare_op(cx, CompareOp::Greater, dst, lhs, rhs, ic)
        }

    /// `dst = lhs <= rhs`.
    LessEqual(less_equal) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            compare_op(cx, CompareOp::LessEq, dst, lhs, rhs, ic)
        }

    /// `dst = lhs >= rhs`.
    GreaterEqual(greater_equal) { dst: Reg, lhs: Reg, rhs: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            compare_op(cx, CompareOp::GreaterEq, dst, lhs, rhs, ic)
        }

    /// `dst = +src` (ToNumber).
    ToNumber(to_number) { dst: Reg, src: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            unary_op(cx, UnaryOp::ToNumber, dst, src, ic)
        }

    /// `dst = ToNumeric(src)` (the old value of `x++`).
    ToNumeric(to_numeric) { dst: Reg, src: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            unary_op(cx, UnaryOp::ToNumeric, dst, src, ic)
        }

    /// `dst = -src`.
    Negate(negate) { dst: Reg, src: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            unary_op(cx, UnaryOp::Negate, dst, src, ic)
        }

    /// `dst = ~src`.
    BitNot(bit_not) { dst: Reg, src: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            unary_op(cx, UnaryOp::BitNot, dst, src, ic)
        }

    /// `dst = ToNumeric(src) + 1`.
    Inc(inc) { dst: Reg, src: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            unary_op(cx, UnaryOp::Inc, dst, src, ic)
        }

    /// `dst = ToNumeric(src) - 1`.
    Dec(dec) { dst: Reg, src: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            unary_op(cx, UnaryOp::Dec, dst, src, ic)
        }

    /// `dst = lhs == rhs` (IsLooselyEqual).
    Equal(equal) { dst: Reg, lhs: Reg, rhs: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (a, b) = (cx.reg(lhs), cx.reg(rhs));
            if let (Some(x), Some(y)) = (a.as_number(), b.as_number()) {
                cx.set(dst, Value::from_bool(x == y));
                return Flow::Next;
            }
            let c = cx.rt_loose_equal(a, b);
            cx.complete(dst, c)
        }

    /// Jumps forward to `target` unless `cond` is `undefined` or `null`
    /// (for `??` and `??=`).
    JumpIfNotNullish(jump_if_not_nullish) { cond: Reg, target: Label }
        flags(branch)
        handler(cx) {
            if cx.reg(cond).is_nullish() { Flow::Next } else { Flow::Jump(target) }
        }

    /// `dst = ` the TDZ marker (D-034): the binding in `dst` is not
    /// initialized yet.
    LoadUninitialized(load_uninitialized) { dst: Reg }
        flags()
        handler(cx) {
            cx.set(dst, Value::UNINITIALIZED);
            Flow::Next
        }

    /// Throws a `ReferenceError` if `src` holds the TDZ marker.
    CheckInitialized(check_initialized) { src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            if cx.reg(src).is_uninitialized() {
                cx.rt_throw_error(ErrorKind::UninitializedBinding)
            } else {
                Flow::Next
            }
        }

    /// Throws the `TypeError` for an assignment to a `const` binding.
    ThrowConstAssign(throw_const_assign) {}
        flags(terminator, may_throw, may_gc)
        handler(cx) {
            cx.rt_throw_error(ErrorKind::ConstAssignment)
        }

    /// Throws the `ReferenceError` for an assignment to a call in sloppy
    /// code (`f() = 1`, D-045).
    ThrowInvalidAssignment(throw_invalid_assignment) {}
        flags(terminator, may_throw, may_gc)
        handler(cx) {
            cx.rt_throw_error(ErrorKind::InvalidAssignmentTarget)
        }

    /// `dst = ` a new closure of nested function `func` over the current
    /// environment.
    CreateClosure(create_closure) { dst: Reg, func: Func }
        flags(may_throw, may_gc)
        handler(cx) {
            let c = cx.rt_create_closure(func);
            cx.complete(dst, c)
        }

    /// `dst = ` the function being run (for a named function expression's
    /// own name).
    LoadClosure(load_closure) { dst: Reg }
        flags()
        handler(cx) {
            let v = cx.current_closure();
            cx.set(dst, v);
            Flow::Next
        }

    /// `dst = callee(args .. args + argc)` with `this`; the dispatch loop
    /// does the call.
    Call(call) { dst: Reg, callee: Reg, this: Reg, args: Reg, argc: Count }
        flags(may_throw, may_gc)
        handler(cx) {
            let _ = (dst, callee, this, args, argc);
            Flow::Call
        }

    /// `return callee(args .. args + argc)` as a proper tail call (D-021):
    /// the callee replaces this frame.
    TailCall(tail_call) { callee: Reg, this: Reg, args: Reg, argc: Count }
        flags(terminator, may_throw, may_gc)
        handler(cx) {
            let _ = (callee, this, args, argc);
            Flow::Call
        }

    /// `dst = new callee(args .. args + argc)`: \[\[Construct\]\] with
    /// `new.target` = `callee` (task 1.10b, D-061); the dispatch loop does
    /// the call. `dst` is a temporary only this instruction writes: it
    /// holds the new object while the constructor runs.
    Construct(construct) { dst: Reg, callee: Reg, args: Reg, argc: Count }
        flags(may_throw, may_gc)
        handler(cx) {
            let _ = (dst, callee, args, argc);
            Flow::Call
        }

    /// `dst = callee(...args)` with `this`: `args` holds an array the
    /// compiler built from an argument list with spread elements (task
    /// 1.12b, D-080); its elements are the arguments.
    CallSpread(call_spread) { dst: Reg, callee: Reg, this: Reg, args: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let _ = (dst, callee, this, args);
            Flow::Call
        }

    /// `return callee(...args)` as a proper tail call; see `CallSpread`.
    TailCallSpread(tail_call_spread) { callee: Reg, this: Reg, args: Reg }
        flags(terminator, may_throw, may_gc)
        handler(cx) {
            let _ = (callee, this, args);
            Flow::Call
        }

    /// `dst = new callee(...args)`; see `Construct` and `CallSpread`.
    ConstructSpread(construct_spread) { dst: Reg, callee: Reg, args: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let _ = (dst, callee, args);
            Flow::Call
        }

    /// `dst = ` a new array of the arguments past the declared parameters
    /// (a rest parameter's value).
    CreateRest(create_rest) { dst: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let c = cx.rt_create_rest();
            cx.complete(dst, c)
        }

    /// `dst = new.target` of the running function.
    LoadNewTarget(load_new_target) { dst: Reg }
        flags()
        handler(cx) {
            let v = cx.new_target();
            cx.set(dst, v);
            Flow::Next
        }

    /// `dst = lhs instanceof rhs` (InstanceofOperator; task 1.10b).
    InstanceOf(instance_of) { dst: Reg, lhs: Reg, rhs: Reg }
        flags(may_throw)
        handler(cx) {
            let (l, r) = (cx.reg(lhs), cx.reg(rhs));
            let c = cx.rt_instance_of(l, r);
            cx.complete(dst, c)
        }

    /// Enters a new environment with `slots` slots.
    PushEnv(push_env) { slots: Count }
        flags(may_throw, may_gc)
        handler(cx) {
            match cx.push_env(slots) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Leaves the current environment.
    PopEnv(pop_env) {}
        flags(may_throw)
        handler(cx) {
            match cx.pop_env() {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Replaces the current environment with a copy (per-iteration
    /// `let` bindings).
    CopyEnv(copy_env) {}
        flags(may_throw, may_gc)
        handler(cx) {
            match cx.copy_env() {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// `dst = ` the current environment.
    GetEnv(get_env) { dst: Reg }
        flags()
        handler(cx) {
            let v = cx.env_value();
            cx.set(dst, v);
            Flow::Next
        }

    /// Makes the environment saved in `src` current again (after a
    /// throw lands in a handler).
    SetEnv(set_env) { src: Reg }
        flags(may_throw)
        handler(cx) {
            let v = cx.reg(src);
            match cx.set_env(v) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// `dst = this`.
    LoadThis(load_this) { dst: Reg }
        flags()
        handler(cx) {
            let v = cx.this_value();
            cx.set(dst, v);
            Flow::Next
        }

    /// `dst = this` in a sloppy function (OrdinaryCallBindThis): the
    /// global object for `undefined` or `null`; primitives refuse cleanly
    /// until their wrapper objects exist (1.13). Task 1.10b.
    LoadThisSloppy(load_this_sloppy) { dst: Reg }
        flags(may_throw)
        handler(cx) {
            let c = cx.rt_sloppy_this();
            cx.complete(dst, c)
        }

    // The arguments object and top-level `this` (task 1.12d, D-095).

    /// `dst = ` the global object: `this` at a script's top level and in
    /// arrow functions outside every other function.
    LoadGlobalThis(load_global_this) { dst: Reg }
        flags()
        handler(cx) {
            let v = cx.global_this();
            cx.set(dst, v);
            Flow::Next
        }

    /// `dst = ` a new unmapped arguments object of the running function
    /// (CreateUnmappedArgumentsObject): strict functions and functions
    /// with non-simple parameter lists.
    CreateUnmappedArguments(create_unmapped_arguments) { dst: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let c = cx.rt_create_arguments(false);
            cx.complete(dst, c)
        }

    /// `dst = ` a new mapped arguments object of the running function
    /// (CreateMappedArgumentsObject): sloppy functions with simple,
    /// distinct parameters. Its first min(argc, parameter count) elements
    /// alias the parameters, which the function then reads and writes
    /// with `LoadMappedParam` and `StoreMappedParam`.
    CreateMappedArguments(create_mapped_arguments) { dst: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let c = cx.rt_create_arguments(true);
            cx.complete(dst, c)
        }

    /// `dst = ` parameter `index` of a function whose mapped arguments
    /// object is in `args`.
    LoadMappedParam(load_mapped_param) { dst: Reg, args: Reg, index: Count }
        flags(may_throw)
        handler(cx) {
            let a = cx.reg(args);
            let c = cx.rt_load_mapped_param(a, index);
            cx.complete(dst, c)
        }

    /// Parameter `index` ` = src`, for a function whose mapped arguments
    /// object is in `args`.
    StoreMappedParam(store_mapped_param) { args: Reg, index: Count, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (a, v) = (cx.reg(args), cx.reg(src));
            match cx.rt_store_mapped_param(a, index, v) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// `dst = ` the global name `constants[name]`.
    LoadName(load_name) { dst: Reg, name: Const }
        flags(may_throw, may_gc)
        handler(cx) {
            let n = cx.constant(name);
            match cx.rt_load_name(n) {
                Ok(v) => {
                    cx.set(dst, v);
                    Flow::Next
                }
                Err(d) => d.flow(),
            }
        }

    /// The global name `constants[name]` ` = src` (sloppy code).
    StoreName(store_name) { name: Const, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (n, v) = (cx.constant(name), cx.reg(src));
            match cx.rt_store_name(n, v, false) {
                Ok(()) => Flow::Next,
                Err(d) => d.flow(),
            }
        }

    /// The global name `constants[name]` ` = src` (strict code).
    StoreNameStrict(store_name_strict) { name: Const, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (n, v) = (cx.constant(name), cx.reg(src));
            match cx.rt_store_name(n, v, true) {
                Ok(()) => Flow::Next,
                Err(d) => d.flow(),
            }
        }

    /// Declares the global `constants[name]` as a `GlobalKind` (`kind`).
    DeclareGlobal(declare_global) { name: Const, kind: Imm }
        flags(may_throw, may_gc)
        handler(cx) {
            let n = cx.constant(name);
            let Some(k) = GlobalKind::from_imm(kind.0) else {
                return cx.rt_throw_error(ErrorKind::GlobalRedeclaration);
            };
            match cx.rt_declare_global(n, k) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Initializes the global lexical binding `constants[name]` to `src`.
    InitGlobal(init_global) { name: Const, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (n, v) = (cx.constant(name), cx.reg(src));
            match cx.rt_init_global(n, v) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// `dst = typeof src`.
    Typeof(type_of) { dst: Reg, src: Reg }
        flags()
        handler(cx) {
            let v = cx.reg(src);
            let t = cx.rt_typeof(v);
            cx.set(dst, t);
            Flow::Next
        }

    /// `dst = typeof ` the global name `constants[name]`: `"undefined"`
    /// for an undeclared name instead of a `ReferenceError`.
    TypeofName(type_of_name) { dst: Reg, name: Const }
        flags(may_throw, may_gc)
        handler(cx) {
            let n = cx.constant(name);
            let c = cx.rt_typeof_name(n);
            cx.complete(dst, c)
        }

    /// `dst = ToString(src)` (template literal substitutions).
    ToString(to_string) { dst: Reg, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let v = cx.reg(src);
            if v.is_string() {
                cx.set(dst, v);
                return Flow::Next;
            }
            let c = cx.rt_to_string(v);
            cx.complete(dst, c)
        }

    // Properties (task 1.7e). The `ic` operands reserve feedback slots for
    // the inline caches (ARCHITECTURE.md §7.3); nothing records into them
    // yet.

    /// `dst = {}`: a new ordinary object.
    NewObject(new_object) { dst: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let c = cx.rt_new_object();
            cx.complete(dst, c)
        }

    /// `dst = obj.name`; `name` is a string constant.
    GetNamed(get_named) { dst: Reg, obj: Reg, name: Const, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            let _ = ic;
            let (o, k) = (cx.reg(obj), cx.constant(name));
            match cx.rt_get_property(o, k) {
                Ok(v) => {
                    cx.set(dst, v);
                    Flow::Next
                }
                Err(d) => d.flow(),
            }
        }

    /// `dst = obj[key]`.
    GetKeyed(get_keyed) { dst: Reg, obj: Reg, key: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            let _ = ic;
            let (o, k) = (cx.reg(obj), cx.reg(key));
            match cx.rt_get_property(o, k) {
                Ok(v) => {
                    cx.set(dst, v);
                    Flow::Next
                }
                Err(d) => d.flow(),
            }
        }

    /// `obj.name = src` (sloppy code); `name` is a string constant.
    SetNamed(set_named) { obj: Reg, name: Const, src: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            let _ = ic;
            let (o, k, v) = (cx.reg(obj), cx.constant(name), cx.reg(src));
            match cx.rt_set_property(o, k, v, false) {
                Ok(()) => Flow::Next,
                Err(d) => d.flow(),
            }
        }

    /// `obj.name = src` (strict code); `name` is a string constant.
    SetNamedStrict(set_named_strict) { obj: Reg, name: Const, src: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            let _ = ic;
            let (o, k, v) = (cx.reg(obj), cx.constant(name), cx.reg(src));
            match cx.rt_set_property(o, k, v, true) {
                Ok(()) => Flow::Next,
                Err(d) => d.flow(),
            }
        }

    /// `obj[key] = src` (sloppy code).
    SetKeyed(set_keyed) { obj: Reg, key: Reg, src: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            let _ = ic;
            let (o, k, v) = (cx.reg(obj), cx.reg(key), cx.reg(src));
            match cx.rt_set_property(o, k, v, false) {
                Ok(()) => Flow::Next,
                Err(d) => d.flow(),
            }
        }

    /// `obj[key] = src` (strict code).
    SetKeyedStrict(set_keyed_strict) { obj: Reg, key: Reg, src: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            let _ = ic;
            let (o, k, v) = (cx.reg(obj), cx.reg(key), cx.reg(src));
            match cx.rt_set_property(o, k, v, true) {
                Ok(()) => Flow::Next,
                Err(d) => d.flow(),
            }
        }

    /// Defines own data property `obj.name = src` (an object literal
    /// member; `name` is a string constant).
    DefineNamed(define_named) { obj: Reg, name: Const, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (o, k, v) = (cx.reg(obj), cx.constant(name), cx.reg(src));
            match cx.rt_define_property(o, k, v) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Defines own data property `obj[key] = src` (a computed object
    /// literal member).
    DefineKeyed(define_keyed) { obj: Reg, key: Reg, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (o, k, v) = (cx.reg(obj), cx.reg(key), cx.reg(src));
            match cx.rt_define_property(o, k, v) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Defines the getter of accessor property `obj[key]` as `func`,
    /// enumerable and configurable (an object literal's `get` member).
    DefineGetter(define_getter) { obj: Reg, key: Reg, func: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (o, k, f) = (cx.reg(obj), cx.reg(key), cx.reg(func));
            match cx.rt_define_accessor(o, k, f, false) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Defines the setter of accessor property `obj[key]` as `func`,
    /// enumerable and configurable (an object literal's `set` member).
    DefineSetter(define_setter) { obj: Reg, key: Reg, func: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (o, k, f) = (cx.reg(obj), cx.reg(key), cx.reg(func));
            match cx.rt_define_accessor(o, k, f, true) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// `dst = delete obj[key]` (sloppy code).
    Delete(delete) { dst: Reg, obj: Reg, key: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (o, k) = (cx.reg(obj), cx.reg(key));
            let c = cx.rt_delete_property(o, k, false);
            cx.complete(dst, c)
        }

    /// `dst = delete obj[key]` (strict code: a refusal throws).
    DeleteStrict(delete_strict) { dst: Reg, obj: Reg, key: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (o, k) = (cx.reg(obj), cx.reg(key));
            let c = cx.rt_delete_property(o, k, true);
            cx.complete(dst, c)
        }

    /// `dst = key in obj`.
    In(has_property) { dst: Reg, key: Reg, obj: Reg, ic: Ic }
        flags(may_throw, may_gc, has_ic)
        handler(cx) {
            let _ = ic;
            let (k, o) = (cx.reg(key), cx.reg(obj));
            let c = cx.rt_has_property(k, o);
            cx.complete(dst, c)
        }

    // Array literals and spread (task 1.12b, D-080).

    /// `dst = []`: a new empty array with room for `count` elements (a
    /// hint).
    NewArray(new_array) { dst: Reg, count: Count }
        flags(may_throw, may_gc)
        handler(cx) {
            let c = cx.rt_new_array(count);
            cx.complete(dst, c)
        }

    /// Appends `src` to array `arr`: CreateDataProperty at its length.
    ArrayPush(array_push) { arr: Reg, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (a, v) = (cx.reg(arr), cx.reg(src));
            match cx.rt_array_push(a, v) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Appends `count` holes to array `arr` (elisions in a literal).
    ArrayElide(array_elide) { arr: Reg, count: Count }
        flags(may_throw, may_gc)
        handler(cx) {
            let a = cx.reg(arr);
            match cx.rt_array_elide(a, count) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Appends every value iterating `src` gives to array `arr` (a spread
    /// element or argument): a `TypeError` if `src` is not iterable.
    ArraySpread(array_spread) { arr: Reg, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (a, v) = (cx.reg(arr), cx.reg(src));
            match cx.rt_array_spread(a, v) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    // Classes (task 1.12e, D-105 to D-108).

    /// ClassDefinitionEvaluation's constructor and prototype: `ctor` = a
    /// class constructor closure of nested function `func`, `proto` = its
    /// new prototype object. With `heritage` 1, `parent` holds the
    /// `extends` value (a constructor or `null`; anything else is a
    /// `TypeError`), else it is ignored.
    CreateClass(create_class) { ctor: Reg, proto: Reg, func: Func, parent: Reg, heritage: Imm }
        flags(may_throw, may_gc)
        handler(cx) {
            let p = cx.reg(parent);
            match cx.rt_create_class(func, p, heritage.0 != 0) {
                Ok((c, pr)) => {
                    cx.set(ctor, c);
                    cx.set(proto, pr);
                    Flow::Next
                }
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Defines class element `func` under `key` on `obj`, not enumerable:
    /// a method (`kind & 3` 0), getter (1) or setter (2); `kind & 3` 3 is
    /// an enumerable data property (a field, or an object literal member
    /// under a computed key); `kind & 4` names the function after the key
    /// (a computed key); `kind & 8` makes a getter or setter enumerable
    /// (an object literal's).
    DefineMethod(define_method) { obj: Reg, key: Reg, func: Reg, kind: Imm }
        flags(may_throw, may_gc)
        handler(cx) {
            let (o, k, f) = (cx.reg(obj), cx.reg(key), cx.reg(func));
            match cx.rt_define_method(o, k, f, kind.0) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// `dst = ` \[\[GetPrototypeOf\]\] of object `src` (the super
    /// constructor of the running class constructor).
    GetPrototypeOf(get_prototype_of) { dst: Reg, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let v = cx.reg(src);
            let c = cx.rt_get_prototype_of(v);
            cx.complete(dst, c)
        }

    /// `dst = super[key]` on super base `base` (the home object's
    /// prototype, read by `GetPrototypeOf` when the reference is made; a
    /// `TypeError` if it is `null`), receiver
    /// `this`.
    GetSuper(get_super) { dst: Reg, base: Reg, key: Reg, this: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (h, k, t) = (cx.reg(base), cx.reg(key), cx.reg(this));
            match cx.rt_get_super(h, k, t) {
                Ok(v) => {
                    cx.set(dst, v);
                    Flow::Next
                }
                Err(d) => d.flow(),
            }
        }

    /// `super[key] = src` on super base `base` (see `GetSuper`), receiver
    /// `this` (strict: a refusal throws).
    SetSuper(set_super) { base: Reg, key: Reg, src: Reg, this: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (h, k, v, t) = (cx.reg(base), cx.reg(key), cx.reg(src), cx.reg(this));
            match cx.rt_set_super(h, k, v, t) {
                Ok(()) => Flow::Next,
                Err(d) => d.flow(),
            }
        }

    /// `dst = super(args .. args + argc)`: \[\[Construct\]\] of `callee`
    /// (the super constructor) with the running function's `new.target`;
    /// the dispatch loop does the call. Like `Construct`, `dst` is a
    /// temporary only this instruction writes.
    SuperConstruct(super_construct) { dst: Reg, callee: Reg, args: Reg, argc: Count }
        flags(may_throw, may_gc)
        handler(cx) {
            let _ = (dst, callee, args, argc);
            Flow::Call
        }

    /// `SuperConstruct` with the running frame's own arguments (a derived
    /// class's default constructor, `constructor(...args) { super(...args) }`).
    SuperConstructForward(super_construct_forward) { dst: Reg, callee: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let _ = (dst, callee);
            Flow::Call
        }

    /// `dst = ToPropertyKey(src)`: a computed key converted once, to a
    /// string or symbol, for use later (a class field's key, a computed key
    /// of an object pattern).
    ToPropertyKey(to_property_key) { dst: Reg, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let v = cx.reg(src);
            let c = cx.rt_to_property_key(v);
            cx.complete(dst, c)
        }

    /// Binds the running frame's `this` to `src` after `super()`
    /// (BindThisValue): a `ReferenceError` if it is already bound.
    BindThis(bind_this) { src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let v = cx.reg(src);
            match cx.rt_bind_this(v) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    // Destructuring and iteration (task 1.12c, D-126).

    /// GetIterator(`src`, sync): the iterator in `iter` and its `next`
    /// method in `next` (the Iterator Record).
    GetIterator(get_iterator) { iter: Reg, next: Reg, src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let v = cx.reg(src);
            match cx.rt_get_iterator(v) {
                Ok((i, n)) => {
                    cx.set(iter, i);
                    cx.set(next, n);
                    Flow::Next
                }
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Unless `done` is true, IteratorStepValue of the record (`iter`,
    /// `next`): its value in `dst`, `undefined` once it is done. `done`
    /// becomes true when the iterator is done or the step throws (then no
    /// IteratorClose may follow).
    IteratorStep(iterator_step) { dst: Reg, iter: Reg, next: Reg, done: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            if cx.reg(done) == Value::TRUE {
                cx.set(dst, Value::UNDEFINED);
                return Flow::Next;
            }
            let (i, n) = (cx.reg(iter), cx.reg(next));
            cx.set(done, Value::TRUE);
            match cx.rt_iterator_step(i, n, true) {
                Ok(Some(v)) => {
                    cx.set(done, Value::FALSE);
                    cx.set(dst, v);
                    Flow::Next
                }
                Ok(None) => {
                    cx.set(dst, Value::UNDEFINED);
                    Flow::Next
                }
                Err(Thrown) => Flow::Throw,
            }
        }

    /// An elision: unless `done` is true, IteratorStep of the record
    /// (`iter`, `next`), whose result's `value` is not read; `done`
    /// becomes true when the iterator is done or the step throws.
    IteratorSkip(iterator_skip) { iter: Reg, next: Reg, done: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            if cx.reg(done) == Value::TRUE {
                return Flow::Next;
            }
            let (i, n) = (cx.reg(iter), cx.reg(next));
            cx.set(done, Value::TRUE);
            match cx.rt_iterator_step(i, n, false) {
                Ok(Some(_)) => {
                    cx.set(done, Value::FALSE);
                    Flow::Next
                }
                Ok(None) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// A rest element: a new array of the values the record (`iter`,
    /// `next`) still gives (none if `done` is true) in `dst`; `done`
    /// becomes true.
    IteratorRest(iterator_rest) { dst: Reg, iter: Reg, next: Reg, done: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (i, n) = (cx.reg(iter), cx.reg(next));
            let finished = cx.reg(done) == Value::TRUE;
            cx.set(done, Value::TRUE);
            let c = cx.rt_iterator_rest(i, n, finished);
            cx.complete(dst, c)
        }

    /// IteratorClose of iterator `iter` with a normal completion, unless
    /// `done` is true.
    IteratorClose(iterator_close) { iter: Reg, done: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            if cx.reg(done) == Value::TRUE {
                return Flow::Next;
            }
            let i = cx.reg(iter);
            match cx.rt_iterator_close(i, false) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// IteratorClose of iterator `iter` with a throw completion, unless
    /// `done` is true: whatever `return` does is ignored (the code after
    /// it rethrows).
    IteratorCloseOnThrow(iterator_close_on_throw) { iter: Reg, done: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            if cx.reg(done) == Value::TRUE {
                return Flow::Next;
            }
            let i = cx.reg(iter);
            match cx.rt_iterator_close(i, true) {
                Ok(()) => Flow::Next,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// RequireObjectCoercible(`src`): a `TypeError` for `undefined` and
    /// `null` (an object pattern's value).
    RequireObjectCoercible(require_object_coercible) { src: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            if cx.reg(src).is_nullish() {
                return cx.rt_throw_error(ErrorKind::NullishBase);
            }
            Flow::Next
        }

    /// An object pattern's rest property: a new object with the own
    /// enumerable properties of `src` whose keys are not among the
    /// elements of array `excluded` (CopyDataProperties).
    CopyDataProperties(copy_data_properties) { dst: Reg, src: Reg, excluded: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (v, x) = (cx.reg(src), cx.reg(excluded));
            let c = cx.rt_copy_data_properties(v, x);
            cx.complete(dst, c)
        }

    // Generators (task 1.12f, D-097).

    /// The end of a generator function's FunctionDeclarationInstantiation
    /// (EvaluateGeneratorBody steps 2-4): `gen = ` a new generator object
    /// (its prototype from the function's `prototype`), the frame is
    /// saved into it and the generator object returned. The first `next`
    /// resumes after this instruction.
    GeneratorStart(generator_start) { gen: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            match cx.rt_generator_start() {
                Ok(g) => {
                    cx.set(gen, g);
                    Flow::Suspend
                }
                Err(Thrown) => Flow::Throw,
            }
        }

    /// GeneratorYield: suspends generator `gen` (this frame's), whose
    /// `next`, `return` or `throw` call returns `value` (an iterator
    /// result object) as it is. When resumed, `received` holds the value
    /// passed in and `mode` how: 0 `next`, 1 `return`, 2 `throw`.
    Yield(yield_) { gen: Reg, value: Reg, received: Reg, mode: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let _ = (gen, value, received, mode);
            Flow::Suspend
        }

    /// `dst = ` CreateIterResultObject(`value`, false).
    CreateIterResult(create_iter_result) { dst: Reg, value: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let v = cx.reg(value);
            let c = cx.rt_create_iter_result(v);
            cx.complete(dst, c)
        }

    /// One turn of the `yield*` loop on the record (`iter`, `next`) with
    /// `received` and resume mode `mode` (0 `next`, 1 `return`, 2
    /// `throw`): `dst` gets the inner result to yield (`mode` 0), the
    /// expression's value (`mode` 1) or the value to return (`mode` 2).
    YieldStarStep(yield_star_step) { dst: Reg, mode: Reg, iter: Reg, next: Reg, received: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (i, n, r) = (cx.reg(iter), cx.reg(next), cx.reg(received));
            let m = cx.reg(mode).as_int32().unwrap_or(0);
            match cx.rt_yield_star_step(i, n, r, m) {
                Ok((v, out)) => {
                    cx.set(dst, v);
                    cx.set(mode, Value::from_i32(out));
                    Flow::Next
                }
                Err(Thrown) => Flow::Throw,
            }
        }

    // Async functions (task 1.12g, D-100).

    /// The start of an async function (EvaluateAsyncFunctionBody step 1):
    /// `promise = ` a new promise (NewPromiseCapability(%Promise%)) and
    /// `gen = ` an object to save the frame in at each `await`. The
    /// function returns `promise` from its first `await` or its end.
    AsyncStart(async_start) { gen: Reg, promise: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            match cx.rt_async_start() {
                Ok((g, p)) => {
                    cx.set(gen, g);
                    cx.set(promise, p);
                    Flow::Next
                }
                Err(Thrown) => Flow::Throw,
            }
        }

    /// Await(`value`) (§27.7.5.3) in the async function whose frame
    /// object is `gen`: PromiseResolve(%Promise%, value), reactions that
    /// resume it, then the frame is saved and returns `promise`. When
    /// resumed, `received` holds the value and `mode` how: 0 fulfilled,
    /// 2 rejected (then `received` is the reason, to throw).
    Await(await_) { gen: Reg, promise: Reg, value: Reg, received: Reg, mode: Reg }
        flags(may_throw, may_gc)
        handler(cx) {
            let (g, v) = (cx.reg(gen), cx.reg(value));
            let _ = (promise, received, mode);
            match cx.rt_await(g, v) {
                Ok(()) => Flow::Suspend,
                Err(Thrown) => Flow::Throw,
            }
        }

    /// The async function whose frame object is `gen` finishes: resolves
    /// `promise` with `value` (or rejects it, `AsyncReject`) and returns
    /// `promise`.
    AsyncReturn(async_return) { gen: Reg, promise: Reg, value: Reg }
        flags(terminator, may_throw, may_gc)
        handler(cx) {
            let (g, p, v) = (cx.reg(gen), cx.reg(promise), cx.reg(value));
            match cx.rt_async_finish(g, p, v, false) {
                Ok(()) => Flow::Return(p),
                Err(Thrown) => Flow::Throw,
            }
        }

    /// See `AsyncReturn`: rejects `promise` with `value`.
    AsyncReject(async_reject) { gen: Reg, promise: Reg, value: Reg }
        flags(terminator, may_throw, may_gc)
        handler(cx) {
            let (g, p, v) = (cx.reg(gen), cx.reg(promise), cx.reg(value));
            match cx.rt_async_finish(g, p, v, true) {
                Ok(()) => Flow::Return(p),
                Err(Thrown) => Flow::Throw,
            }
        }
    $($extra)*
}
    };
}

#[cfg(not(feature = "padding-ops"))]
all_ops! {}

// 150 ops that are never emitted: only for measuring that dispatch cost
// doesn't depend on the number of ops (D-052).
#[cfg(feature = "padding-ops")]
include!("padding_ops.rs");
