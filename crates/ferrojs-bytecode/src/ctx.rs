//! What op handlers run against (D-020, D-031).
//!
//! Handlers see the machine only through [`OpCtx`]: register reads and
//! writes, constants, feedback, environments, and the named runtime
//! functions (`rt_*`) that hold every slow path. The interpreter
//! (`ferrojs-vm`, task 1.7) implements it over real frames; Phase 3's
//! stencil context implements it with patchable holes; tests use
//! [`testing::ToyCtx`](crate::testing::ToyCtx).

use core::fmt;

use ferrojs_value::Value;

use crate::number::{CompareOp, NumericOp, UnaryOp};
use crate::operand::{Const, Count, EnvSlot, Func, Ic, Label, Reg};

/// What the dispatch loop does after a handler.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flow {
    /// Continue with the next instruction.
    Next,
    /// Continue at this offset from the start of the current instruction.
    Jump(Label),
    /// Return this value from the function.
    Return(Value),
    /// An exception is pending in the context; unwind.
    Throw,
    /// Call a function: the dispatch loop reads the instruction's
    /// operands ([`CallSite::of`]), pushes (or, for a tail call, replaces)
    /// the frame and continues in the callee (ARCHITECTURE.md §3.3–3.4).
    /// Handlers never recurse into the callee themselves. It carries no
    /// data so `Flow` stays small on the hot path.
    Call,
    /// A property read or write met an accessor (task 1.8e, D-059): the
    /// runtime function left the getter or setter call in the context,
    /// and the dispatch loop makes it as an ordinary call from this
    /// instruction. A getter's result goes to the instruction's `dst`
    /// ([`accessor_dst`]); a setter's is dropped. Either way execution
    /// continues after the instruction, and a throw unwinds from it.
    Accessor,
    /// A generator suspends (task 1.12f, D-097): `GeneratorStart` or
    /// `Yield` (or an async function at an `Await`, task 1.12g). The dispatch loop reads the instruction's operands again,
    /// saves the frame into the generator object and returns from the
    /// frame (the generator object for `GeneratorStart`, the yielded
    /// result object for `Yield`). Resuming continues after the
    /// instruction. Like [`Flow::Call`] it carries no data.
    Suspend,
}

/// Where the result of an accessor call made for `insn` goes: the `dst`
/// of a property read, nothing for a write.
pub fn accessor_dst(insn: &crate::Instruction) -> Option<Reg> {
    use crate::Instruction as I;
    match *insn {
        I::GetNamed(o) => Some(o.dst),
        I::GetKeyed(o) => Some(o.dst),
        I::GetSuper(o) => Some(o.dst),
        // A global name that is an accessor of the global object.
        I::LoadName(o) => Some(o.dst),
        I::StoreName(_) | I::StoreNameStrict(_) => None,
        I::SetNamed(_)
        | I::SetNamedStrict(_)
        | I::SetKeyed(_)
        | I::SetKeyedStrict(_)
        | I::SetSuper(_) => None,
        // A new op that can return `Flow::Accessor` must say where the
        // result goes.
        _ => unreachable!("only property ops call accessors"),
    }
}

/// Why a property read or write didn't finish in the runtime function.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Detour {
    /// An exception is pending in the context.
    Thrown,
    /// A getter or setter call is pending in the context
    /// ([`Flow::Accessor`]).
    Call,
}

impl From<Thrown> for Detour {
    fn from(_: Thrown) -> Detour {
        Detour::Thrown
    }
}

impl Detour {
    /// The flow for a handler that met this.
    #[inline]
    pub fn flow(self) -> Flow {
        match self {
            Detour::Thrown => Flow::Throw,
            Detour::Call => Flow::Accessor,
        }
    }
}

/// The result of a property read: the value, or a detour.
pub type Access = Result<Value, Detour>;

/// The operands of a `Call` or `TailCall`, for the dispatch loop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CallSite {
    /// Where the result goes (unused for tail calls).
    pub dst: Reg,
    pub callee: Reg,
    pub this: Reg,
    /// First of `argc` consecutive argument registers.
    pub args: Reg,
    pub argc: Count,
    /// `args` is one register holding an array whose elements are the
    /// arguments (`argc` is 0): a `CallSpread`, `TailCallSpread` or
    /// `ConstructSpread` (task 1.12b).
    pub spread: bool,
    /// A proper tail call: the callee replaces the current frame.
    pub tail: bool,
    /// `new`: \[\[Construct\]\] (`this` is unused).
    pub construct: bool,
    /// `super(...)` (task 1.12e, D-106): a construct whose `new.target`
    /// is the running function's, not the callee.
    pub super_call: bool,
    /// The arguments are the running frame's own (a derived class's
    /// default constructor); `args` and `argc` are unused.
    pub forward: bool,
}

impl CallSite {
    /// The call operands of `insn`, if it is a call.
    pub fn of(insn: &crate::Instruction) -> Option<CallSite> {
        match *insn {
            crate::Instruction::Call(o) => Some(CallSite {
                dst: o.dst,
                callee: o.callee,
                this: o.this,
                args: o.args,
                argc: o.argc,
                spread: false,
                tail: false,
                construct: false,
                super_call: false,
                forward: false,
            }),
            crate::Instruction::TailCall(o) => Some(CallSite {
                dst: Reg(0),
                callee: o.callee,
                this: o.this,
                args: o.args,
                argc: o.argc,
                spread: false,
                tail: true,
                construct: false,
                super_call: false,
                forward: false,
            }),
            crate::Instruction::Construct(o) => Some(CallSite {
                dst: o.dst,
                callee: o.callee,
                // Unused: a construct's `this` is the new object.
                this: o.callee,
                args: o.args,
                argc: o.argc,
                spread: false,
                tail: false,
                construct: true,
                super_call: false,
                forward: false,
            }),
            crate::Instruction::CallSpread(o) => Some(CallSite {
                dst: o.dst,
                callee: o.callee,
                this: o.this,
                args: o.args,
                argc: Count(0),
                spread: true,
                tail: false,
                construct: false,
                super_call: false,
                forward: false,
            }),
            crate::Instruction::TailCallSpread(o) => Some(CallSite {
                dst: Reg(0),
                callee: o.callee,
                this: o.this,
                args: o.args,
                argc: Count(0),
                spread: true,
                tail: true,
                construct: false,
                super_call: false,
                forward: false,
            }),
            crate::Instruction::ConstructSpread(o) => Some(CallSite {
                dst: o.dst,
                callee: o.callee,
                this: o.callee,
                args: o.args,
                argc: Count(0),
                spread: true,
                tail: false,
                construct: true,
                super_call: false,
                forward: false,
            }),
            crate::Instruction::SuperConstruct(o) => Some(CallSite {
                dst: o.dst,
                callee: o.callee,
                this: o.callee,
                args: o.args,
                argc: o.argc,
                spread: false,
                tail: false,
                construct: true,
                super_call: true,
                forward: false,
            }),
            crate::Instruction::SuperConstructForward(o) => Some(CallSite {
                dst: o.dst,
                callee: o.callee,
                this: o.callee,
                args: o.callee,
                argc: Count(0),
                spread: false,
                tail: false,
                construct: true,
                super_call: true,
                forward: true,
            }),
            _ => None,
        }
    }
}

/// Marker: an exception was thrown and is pending in the context.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Thrown;

/// Errors op handlers ask the runtime to throw.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum ErrorKind {
    /// `ReferenceError`: a binding was used in its temporal dead zone.
    UninitializedBinding,
    /// `TypeError`: assignment to a `const` binding.
    ConstAssignment,
    /// `TypeError`: the callee is not a function.
    NotCallable,
    /// `RangeError`: too much recursion.
    StackOverflow,
    /// `ReferenceError`: a name that isn't declared anywhere.
    UnresolvableReference,
    /// `SyntaxError`: a global declaration clashes with an existing one
    /// (GlobalDeclarationInstantiation).
    GlobalRedeclaration,
    /// `ReferenceError`: sloppy code assigned to a call, like `f() = 1`
    /// (assignment target type *web-compat*, D-045).
    InvalidAssignmentTarget,
    /// `TypeError`: a property of `undefined` or `null` was read,
    /// written or deleted (task 1.7e).
    NullishBase,
    /// `TypeError`: the right side of `in` is not an object.
    NotAnObject,
    /// `TypeError`: strict code assigned or deleted a property and the
    /// object refused (a non-writable or non-configurable property, a
    /// primitive base).
    PropertyRefused,
    /// `TypeError`: a host function returned or threw an object or a
    /// function, which can't be made from the host side yet (D-054).
    HostResult,
    /// `TypeError`: `new` on something that isn't a constructor.
    NotAConstructor,
    /// `TypeError`: the right side of `instanceof` isn't callable, or its
    /// `prototype` isn't an object.
    BadInstanceOf,
    /// `TypeError`: %ThrowTypeError% ran: a strict or unmapped arguments
    /// object's `callee` was read or written (task 1.12d).
    RestrictedProperty,
    /// `TypeError`: a spread value is not iterable.
    NotIterable,
    /// `TypeError`: a class constructor was called without `new` (task
    /// 1.12e).
    ClassConstructorCall,
    /// `TypeError`: a class heritage that isn't a constructor or `null`,
    /// or whose `prototype` isn't an object or `null`.
    BadHeritage,
    /// `ReferenceError`: `super()` ran when `this` was already bound.
    ThisAlreadyBound,
    /// `TypeError`: a derived class's constructor returned something that
    /// is neither an object nor `undefined`.
    DerivedReturn,
}

/// What a global declaration creates (GlobalDeclarationInstantiation).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum GlobalKind {
    /// `var` and function declarations: a property of the global object.
    Var,
    /// `let`: a binding of the global lexical environment, in its TDZ
    /// until initialized.
    Let,
    /// `const`: like `let`, immutable once initialized.
    Const,
    /// A function declaration: like `var`, but an existing
    /// non-configurable property that isn't a writable, enumerable data
    /// property refuses it (CanDeclareGlobalFunction; task 1.13d).
    Function,
}

impl GlobalKind {
    /// Decodes the `Imm` operand of `DeclareGlobal` (unknown values are
    /// `None`; the handler throws for them).
    pub fn from_imm(i: i32) -> Option<GlobalKind> {
        match i {
            0 => Some(GlobalKind::Var),
            1 => Some(GlobalKind::Let),
            2 => Some(GlobalKind::Const),
            3 => Some(GlobalKind::Function),
            _ => None,
        }
    }

    pub fn imm(self) -> i32 {
        match self {
            GlobalKind::Var => 0,
            GlobalKind::Let => 1,
            GlobalKind::Const => 2,
            GlobalKind::Function => 3,
        }
    }
}

/// The result of a runtime function that may throw.
pub type Completion = Result<Value, Thrown>;

/// Type feedback recorded into an IC slot. Bits only accumulate.
#[derive(Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct Feedback(pub u8);

impl Feedback {
    pub const NONE: Feedback = Feedback(0);
    /// Both operands and the result were int32.
    pub const INT32: Feedback = Feedback(1 << 0);
    /// Numbers (some double, or an int32 result overflowed).
    pub const NUMBER: Feedback = Feedback(1 << 1);
    /// Anything that needed the runtime slow path.
    pub const OTHER: Feedback = Feedback(1 << 2);

    #[inline]
    pub const fn union(self, other: Feedback) -> Feedback {
        Feedback(self.0 | other.0)
    }

    #[inline]
    pub const fn contains(self, other: Feedback) -> bool {
        self.0 & other.0 == other.0
    }
}

impl fmt::Debug for Feedback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Feedback({:#05b})", self.0)
    }
}

/// The machine as op handlers see it.
///
/// Register, constant and IC indices are in range for verified bytecode
/// (see [`verify`](crate::verify)); implementations may still check them.
pub trait OpCtx {
    /// Reads a register.
    fn reg(&self, r: Reg) -> Value;
    /// Writes a register.
    fn set(&mut self, r: Reg, v: Value);
    /// Reads the constant pool.
    fn constant(&self, c: Const) -> Value;
    /// Records type feedback into an IC slot.
    fn note(&mut self, ic: Ic, fb: Feedback);
    /// Makes `v` the pending exception and returns [`Flow::Throw`].
    fn throw(&mut self, v: Value) -> Flow;
    /// Checks the interrupt flag (D-007): [`Flow::Next`] to go on, or
    /// [`Flow::Throw`] with a termination pending.
    fn check_interrupt(&mut self) -> Flow;

    /// Creates a closure of nested function `f` over the current
    /// environment.
    fn rt_create_closure(&mut self, f: Func) -> Completion;
    /// The function object being run (the frame's callee).
    fn current_closure(&self) -> Value;
    /// Makes a new environment with `slots` slots (each holding
    /// `undefined`) whose parent is the current one, and enters it.
    fn push_env(&mut self, slots: Count) -> Result<(), Thrown>;
    /// Leaves the current environment for its parent.
    fn pop_env(&mut self) -> Result<(), Thrown>;
    /// Replaces the current environment with a copy of it (same parent,
    /// same slot values): CreatePerIterationEnvironment.
    fn copy_env(&mut self) -> Result<(), Thrown>;
    /// The current environment as a value (to save in a register).
    fn env_value(&self) -> Value;
    /// Makes `v`, a value from [`env_value`](Self::env_value), the current
    /// environment again.
    fn set_env(&mut self, v: Value) -> Result<(), Thrown>;

    /// Reads a captured variable (may throw: TDZ, or a bad slot).
    fn env_get(&mut self, slot: EnvSlot) -> Completion;
    /// Writes a captured variable (may throw: TDZ, const assignment).
    fn env_set(&mut self, slot: EnvSlot, v: Value) -> Result<(), Thrown>;

    // Named runtime functions: the slow paths every tier calls.

    /// Creates and throws the error `e` describes; returns [`Flow::Throw`].
    fn rt_throw_error(&mut self, e: ErrorKind) -> Flow;

    /// The frame's `this`.
    fn this_value(&self) -> Value;
    /// The running function's `new.target` (`undefined` unless it was
    /// constructed).
    fn new_target(&self) -> Value;
    /// `this` in a sloppy function (see `LoadThisSloppy`).
    fn rt_sloppy_this(&mut self) -> Completion;
    /// The global object (see `LoadGlobalThis`).
    fn global_this(&self) -> Value;
    /// A new arguments object for the running function, mapped or not
    /// (see `CreateMappedArguments`).
    fn rt_create_arguments(&mut self, mapped: bool) -> Completion;
    /// Reads parameter `index` through mapped arguments object `args`.
    fn rt_load_mapped_param(&mut self, args: Value, index: Count) -> Completion;
    /// Writes parameter `index` through mapped arguments object `args`.
    fn rt_store_mapped_param(&mut self, args: Value, index: Count, v: Value) -> Result<(), Thrown>;
    /// `a instanceof b`.
    fn rt_instance_of(&mut self, a: Value, b: Value) -> Completion;
    /// Reads the global name `name` (a string constant): a global lexical
    /// binding, else a property of the global object; `ReferenceError` if
    /// neither exists or the binding is in its TDZ. A getter of the
    /// global object is left pending ([`Detour::Call`], D-059).
    fn rt_load_name(&mut self, name: Value) -> Access;
    /// Assigns the global name `name`. An undeclared name becomes a
    /// global property in sloppy code and is a `ReferenceError` in strict
    /// code; a TDZ binding is a `ReferenceError`; a `const` a `TypeError`.
    /// A setter of the global object is left pending ([`Detour::Call`]).
    fn rt_store_name(&mut self, name: Value, v: Value, strict: bool) -> Result<(), Detour>;
    /// Declares a global (GlobalDeclarationInstantiation for one name):
    /// `SyntaxError` on a clash between lexical and other declarations.
    fn rt_declare_global(&mut self, name: Value, kind: GlobalKind) -> Result<(), Thrown>;
    /// Initializes a global lexical binding (ends its TDZ).
    fn rt_init_global(&mut self, name: Value, v: Value) -> Result<(), Thrown>;

    /// `a + b` for operands the fast path didn't handle.
    fn rt_add(&mut self, a: Value, b: Value) -> Completion;
    /// `a - b` for operands the fast path didn't handle.
    fn rt_sub(&mut self, a: Value, b: Value) -> Completion;
    /// `a * b` for operands the fast path didn't handle.
    fn rt_mul(&mut self, a: Value, b: Value) -> Completion;
    /// `a < b` (IsLessThan with LeftFirst) for non-number operands.
    fn rt_less_than(&mut self, a: Value, b: Value) -> Completion;
    /// `a === b` (IsStrictlyEqual) for operands that aren't both numbers.
    /// Must not allocate or run user code.
    fn rt_strict_equal(&mut self, a: Value, b: Value) -> bool;
    /// A [`NumericOp`] (`/ % ** & | ^ << >> >>>`) for operands the fast
    /// path didn't handle: ToNumeric on both (left first), then the op.
    fn rt_numeric(&mut self, op: NumericOp, a: Value, b: Value) -> Completion;
    /// A [`CompareOp`] (`> <= >=`) for operands that aren't both numbers.
    fn rt_compare(&mut self, op: CompareOp, a: Value, b: Value) -> Completion;
    /// A [`UnaryOp`] for an operand that isn't a number.
    fn rt_unary(&mut self, op: UnaryOp, a: Value) -> Completion;
    /// `a == b` (IsLooselyEqual) for operands that aren't both numbers.
    fn rt_loose_equal(&mut self, a: Value, b: Value) -> Completion;
    /// ToBoolean for values that aren't booleans. Must not allocate or run
    /// user code.
    fn rt_to_boolean(&mut self, v: Value) -> bool;
    /// `typeof v`: one of the eight type-name strings. Must not allocate
    /// (the names are pre-made atoms) or run user code.
    fn rt_typeof(&mut self, v: Value) -> Value;
    /// `typeof name` for a global name `name` (a string constant): like
    /// [`rt_load_name`](Self::rt_load_name), except that an unresolvable
    /// name gives `"undefined"` instead of throwing. A binding in its TDZ
    /// still throws.
    fn rt_typeof_name(&mut self, name: Value) -> Completion;
    /// ToString for a value that isn't a string (template substitutions).
    fn rt_to_string(&mut self, v: Value) -> Completion;

    // Properties (task 1.7e). Keys are any primitive (ToPropertyKey runs
    // inside); named ops pass their string constant.

    /// A new ordinary object (an object literal).
    fn rt_new_object(&mut self) -> Completion;
    /// `obj[key]` (GetValue of a property reference): a `TypeError` for an
    /// `undefined` or `null` base. A getter is left in the context to be
    /// called with `obj` as `this` ([`Detour::Call`]).
    fn rt_get_property(&mut self, obj: Value, key: Value) -> Access;
    /// `obj[key] = v` (PutValue): a `TypeError` for an `undefined` or
    /// `null` base; in strict code also when the assignment is refused. A
    /// setter is left in the context to be called with `obj` as `this` and
    /// `v` as its argument ([`Detour::Call`]).
    fn rt_set_property(
        &mut self,
        obj: Value,
        key: Value,
        v: Value,
        strict: bool,
    ) -> Result<(), Detour>;
    /// CreateDataPropertyOrThrow on `obj` (object literal members).
    fn rt_define_property(&mut self, obj: Value, key: Value, v: Value) -> Result<(), Thrown>;
    /// Defines the getter (`setter` false) or setter half of accessor
    /// property `key` of `obj` as function `f`, enumerable and
    /// configurable (an object literal's `get` or `set` member:
    /// DefinePropertyOrThrow with only that half present).
    fn rt_define_accessor(
        &mut self,
        obj: Value,
        key: Value,
        f: Value,
        setter: bool,
    ) -> Result<(), Thrown>;
    /// `delete obj[key]`: whether the property is gone; in strict code a
    /// refusal is a `TypeError`.
    fn rt_delete_property(&mut self, obj: Value, key: Value, strict: bool) -> Completion;
    /// `key in obj` (HasProperty): a `TypeError` unless `obj` is an
    /// object.
    fn rt_has_property(&mut self, key: Value, obj: Value) -> Completion;

    // Arrays (task 1.12b).

    /// A new empty array with room for about `count` elements.
    fn rt_new_array(&mut self, count: Count) -> Completion;
    /// Appends `v` to array `arr`.
    fn rt_array_push(&mut self, arr: Value, v: Value) -> Result<(), Thrown>;
    /// Grows array `arr` by `count` holes.
    fn rt_array_elide(&mut self, arr: Value, count: Count) -> Result<(), Thrown>;
    /// Appends the values of iterating `src` to array `arr`.
    fn rt_array_spread(&mut self, arr: Value, src: Value) -> Result<(), Thrown>;
    /// A new array of the frame's arguments past its declared parameters.
    fn rt_create_rest(&mut self) -> Completion;
    // Classes (task 1.12e, D-105 to D-108). The defaults refuse cleanly:
    // the toy context has no classes.

    /// ClassDefinitionEvaluation's prototype and constructor (steps 5–8
    /// and 14–17): with `heritage`, `parent` is the evaluated
    /// `extends` value. Returns the constructor (a closure of nested
    /// function `f`) and the prototype object.
    fn rt_create_class(
        &mut self,
        f: Func,
        parent: Value,
        heritage: bool,
    ) -> Result<(Value, Value), Thrown> {
        let _ = (f, parent, heritage);
        self.throw(Value::UNDEFINED);
        Err(Thrown)
    }
    /// Defines a class element on `obj` (a prototype or a constructor):
    /// method `f` (`kind & 3` 0), getter (1) or setter (2) under `key`,
    /// not enumerable, or an enumerable data property (`kind & 3` 3);
    /// with `kind & 4` the function is named after the key first (a
    /// computed key); `kind & 8` makes a getter or setter enumerable. A
    /// refusal is a `TypeError`.
    fn rt_define_method(
        &mut self,
        obj: Value,
        key: Value,
        f: Value,
        kind: i32,
    ) -> Result<(), Thrown> {
        let _ = (obj, key, f, kind);
        self.throw(Value::UNDEFINED);
        Err(Thrown)
    }
    /// \[\[GetPrototypeOf\]\] of object `v` (`null` or an object).
    fn rt_get_prototype_of(&mut self, v: Value) -> Completion {
        let _ = v;
        self.throw(Value::UNDEFINED);
        Err(Thrown)
    }
    /// `super[key]` with super base `base` (the home object's prototype;
    /// a `TypeError` for `null`): the property of `base`, with `this` as the receiver (a
    /// getter is left in the context like for `rt_get_property`).
    fn rt_get_super(&mut self, base: Value, key: Value, this: Value) -> Access {
        let _ = (base, key, this);
        self.throw(Value::UNDEFINED);
        Err(Detour::Thrown)
    }
    /// `super[key] = v` (always strict code): OrdinarySet on `base`
    /// with `this` as the receiver.
    fn rt_set_super(
        &mut self,
        base: Value,
        key: Value,
        v: Value,
        this: Value,
    ) -> Result<(), Detour> {
        let _ = (base, key, v, this);
        self.throw(Value::UNDEFINED);
        Err(Detour::Thrown)
    }
    /// BindThisValue after `super()`: a `ReferenceError` if `this` is
    /// already bound.
    fn rt_bind_this(&mut self, v: Value) -> Result<(), Thrown> {
        let _ = v;
        self.throw(Value::UNDEFINED);
        Err(Thrown)
    }

    // Destructuring and iteration (task 1.12c).

    /// GetIterator(`v`, sync): the iterator and its `next` method.
    fn rt_get_iterator(&mut self, v: Value) -> Result<(Value, Value), Thrown>;
    /// IteratorStep of (`iter`, `next`): `None` when it is done, else
    /// the result's value if `read_value` (IteratorStepValue).
    fn rt_iterator_step(
        &mut self,
        iter: Value,
        next: Value,
        read_value: bool,
    ) -> Result<Option<Value>, Thrown>;
    /// A new array of what (`iter`, `next`) still gives; empty if
    /// `finished`.
    fn rt_iterator_rest(&mut self, iter: Value, next: Value, finished: bool) -> Completion;
    /// IteratorClose of `iter`, with a throw completion if `on_throw`
    /// (then what `return` does is ignored).
    fn rt_iterator_close(&mut self, iter: Value, on_throw: bool) -> Result<(), Thrown>;
    /// ToPropertyKey(`v`), as a string, a symbol or an index (a
    /// non-negative int32).
    fn rt_to_property_key(&mut self, v: Value) -> Completion;
    /// CopyDataProperties onto a new object: `src`'s own enumerable
    /// properties except the keys in array `excluded`.
    fn rt_copy_data_properties(&mut self, src: Value, excluded: Value) -> Completion;

    // Generators (task 1.12f, D-097).

    /// A new generator object for the running generator function, with
    /// room to save its frame (see `GeneratorStart`).
    fn rt_generator_start(&mut self) -> Completion;
    /// CreateIterResultObject(`v`, false).
    fn rt_create_iter_result(&mut self, v: Value) -> Completion;
    /// One turn of the `yield*` loop (ECMA-262 §15.5.5) on the record
    /// (`iter`, `next`) with the value `received` and how the generator
    /// was resumed (`mode`: 0 `next`, 1 `return`, 2 `throw`): the inner
    /// result to yield as it is (0), the `yield*` expression's value (1),
    /// or the value to return from the generator (2).
    fn rt_yield_star_step(
        &mut self,
        iter: Value,
        next: Value,
        received: Value,
        mode: i32,
    ) -> Result<(Value, i32), Thrown>;

    // Async functions (task 1.12g, D-100).

    /// The frame object and the promise of a new async function call
    /// (see `AsyncStart`).
    fn rt_async_start(&mut self) -> Result<(Value, Value), Thrown>;
    /// The part of Await(`v`) before the suspension, for the async
    /// function whose frame object is `gen` (see `Await`).
    fn rt_await(&mut self, gen: Value, v: Value) -> Result<(), Thrown>;
    /// Resolves (or, if `reject`, rejects) `promise` with `v`; the async
    /// function whose frame object is `gen` is done.
    fn rt_async_finish(
        &mut self,
        gen: Value,
        promise: Value,
        v: Value,
        reject: bool,
    ) -> Result<(), Thrown>;

    /// Stores a completion's value in `dst`, or reports the throw.
    #[inline]
    fn complete(&mut self, dst: Reg, c: Completion) -> Flow {
        match c {
            Ok(v) => {
                self.set(dst, v);
                Flow::Next
            }
            Err(Thrown) => Flow::Throw,
        }
    }

    /// ToBoolean with the boolean fast path inline.
    #[inline]
    fn to_boolean(&mut self, v: Value) -> bool {
        match v.as_bool() {
            Some(b) => b,
            None => self.rt_to_boolean(v),
        }
    }
}
