//! The interpreter (task 1.7b, D-047): runs verified bytecode on the frame
//! stack of ARCHITECTURE.md §3, with closures and environments as heap
//! cells.
//!
//! - **Frame stack.** One array of 64-bit slots per [`Vm`], outside the
//!   cage ([`FrameStack`]). Frames link by slot index. Slot 0 holds the
//!   pending exception; frames start at slot 1. The heap reaches the stack
//!   through a small anchor cell held in a [`Global`]: tracing the anchor
//!   reports every reference in the live part of the stack (`0..top`).
//!   Raw header slots hold integers below 2^48, which decode as doubles,
//!   so they never look like references.
//! - **Functions** are `Function` cells: a template index (into the
//!   [`Vm`]'s Rust-side template table, D-009) and the captured
//!   environment. They become ordinary objects with the built-ins (1.13).
//! - **Environments** are `Env` cells: parent and slots. The current one
//!   is the frame's environment slot, so it is rooted with the frame.
//! - Every value the interpreter holds across an allocation lives in a
//!   stack slot or is rooted in a short nested scope; nothing else needs
//!   rooting.
//! - **Strings** (task 1.7c, D-050): constants are atoms; ToString makes
//!   flat, non-interned string cells and concatenation makes ropes for
//!   long results (task 1.17, D-067), so strings compare by contents
//!   (code units), not by reference.
//! - **Globals** (task 1.7c, D-050): the global object is an ordinary
//!   object (prototype `Object.prototype` since 1.10a); `var` and
//!   function declarations are its non-configurable properties, implicit
//!   sloppy globals its configurable ones. The global lexical environment
//!   (`let`, `const`) is an `Env` cell, grown by copying, with the names
//!   and `const` flags in a Rust table ([`Globals`]).
//!
//! - **Properties** (task 1.7e, D-053): objects made by literals are
//!   ordinary objects with prototype `Object.prototype` (empty until the
//!   built-ins, 1.13; reading one of its future names fails cleanly). Keys go through ToPropertyKey: array indices to
//!   the elements store, other keys to named properties as atoms (a key
//!   computed at run time is interned when it is written; reads of a key
//!   no atom exists for find nothing without allocating). Strings have
//!   `length` and their indices; other primitive bases throw until their
//!   prototypes exist.
//!
//! - **Functions** (task 1.10a, D-057): closures and host functions are
//!   ordinary objects with a closure or host flag and an internal word
//!   after the inline slots (template and environment, or host function
//!   index); prototype `Function.prototype`; `length`, `name` and, for
//!   constructors, `prototype`.
//!
//! - **Host functions** (task 1.9, D-054): function objects holding an index into
//!   the [`Vm`]'s table of Rust closures ([`crate::native`]). Calling one
//!   copies `this` and the arguments out of the heap, runs the closure
//!   and stores its result; no frame is pushed.
//!
//! - **Built-in functions** (task 1.10c, D-064): host function objects
//!   whose internal word carries [`builtins::BUILTIN_TAG`] and an index
//!   into the static table in [`crate::builtins`]. Unlike host functions
//!   they work on the heap directly, through the interpreter.
//!
//! - **Errors** (task 1.10c, D-064): every error the engine throws is a
//!   real error object (`TypeError`, `ReferenceError`, ...) with a
//!   `message`, made from the intrinsics; its [`ErrorKind`] is recorded
//!   too, for embedders.

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use ferrojs_bytecode::number::{self, CompareOp, NumericOp, UnaryOp};
use ferrojs_bytecode::{
    accessor_dst, decode, step, verify, verify_handlers, Access, CallSite, Completion, Const,
    Count, Detour, EnvSlot, ErrorKind, Feedback, Flow, Func, GlobalKind, Handler, Ic, Limits,
    OpCtx, Reg, Thrown, VerifyError,
};
use ferrojs_compiler::{ClassKind, CompiledFunction, Constant};
use ferrojs_core::gc::{Global, Scope};
use ferrojs_core::{Gc, NoGc};
use ferrojs_value::{HeapRef, Kind, Value};

use crate::builtins::{self, Builtin, ErrorType};

mod coerce;
use crate::native::{DefineError, HostValue, NativeFn};
use crate::shape::Attrs;
use crate::{
    elements, object, string, value_ref, CellKind, Descriptor, JsString, Object, PropertyValue,
    RootedValue, SetResult, Tables, Vm,
};

mod class;

/// Frame stack slots by default: 8 MB (ARCHITECTURE.md §3.1).
pub const DEFAULT_STACK_SLOTS: u32 = 1 << 20;
/// Header slots per frame.
pub const HEADER: u32 = 8;
/// Slots kept free above the deepest frame.
const RESERVE: u32 = 64;

/// How many built-in calls into script code may run one inside the
/// other (each nests the interpreter on the Rust stack); deeper is a
/// `RangeError`, like a full frame stack.
const MAX_NATIVE_DEPTH: u32 = 300;

/// Calls with up to this many arguments (and no spread) copy them to the
/// Rust stack rather than a `Vec`.
const INLINE_ARGS: usize = 8;

/// The largest environment one `PushEnv` may make (verified bytecode can
/// ask for 2^32 slots).
pub const MAX_ENV_SLOTS: u32 = 1 << 16;
/// `caller fp` of the entry frame.
const NO_CALLER: u64 = u32::MAX as u64;
/// The longest string concatenation or ToString may make, in UTF-16 code
/// units; longer throws a `RangeError` (as other engines do: the spec's
/// limit of 2^53 - 1 units can't be reached).
pub const MAX_STRING_UNITS: usize = 1 << 28;
/// Slots of the first global lexical environment cell.
const FIRST_LEXICAL_SLOTS: u32 = 8;

// Frame header slots (fp + n).
const CALLEE: u32 = 0;
const THIS: u32 = 1;
const NEW_TARGET: u32 = 2;
const ENV: u32 = 3;
const CALLER_FP: u32 = 4;
/// The caller's pc of the call instruction (the resume point is the
/// instruction after it; unwinding looks up handlers at the call).
const CALL_PC: u32 = 5;
/// The caller's register for the result, or [`DISCARD`].
const RETURN_INFO: u32 = 6;
const ARGC: u32 = 7;
/// `RETURN_INFO` of a call whose result is dropped (a setter's, task
/// 1.8e). Above every register number; as value bits it is a number, so
/// the tracer ignores it like the other header words.
const DISCARD: u64 = 1 << 32;
/// `RETURN_INFO` flag of a \[\[Construct\]\] (task 1.10b, D-061): a
/// returned value that isn't an object is replaced by the new object,
/// which the caller's destination register holds while the constructor
/// runs (it survives tail calls, which keep `RETURN_INFO`).
const CONSTRUCT: u64 = 1 << 33;

// Functions are objects (D-057): see `object::CLOSURE` and `object::HOST`.
/// Inline slots of a function object: `length`, `name`, `prototype`.
pub(crate) const FUNCTION_INLINE: u32 = 3;
// Env cell: header (kind | slot count << 32), parent reference, slots.
/// Offset of an environment's parent reference.
pub const ENV_PARENT: u32 = 8;
/// Offset of an environment's first slot.
pub const ENV_SLOTS: u32 = 16;

mod generator;
pub(crate) use generator::Resume;

/// Cell type markers.
pub struct EnvCell;
pub struct StackAnchor;

/// The frame stack: slots outside the cage, shared with the tracer.
pub struct FrameStack {
    slots: Box<[Cell<u64>]>,
    /// Slots in use; everything below is scanned by the collector.
    top: Cell<u32>,
}

impl Default for FrameStack {
    fn default() -> FrameStack {
        FrameStack::new(0)
    }
}

impl fmt::Debug for FrameStack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FrameStack({} of {})", self.top.get(), self.slots.len())
    }
}

impl FrameStack {
    /// A stack of `slots` slots (at least one: slot 0 holds the pending
    /// exception).
    pub fn new(slots: u32) -> FrameStack {
        let stack = FrameStack {
            slots: vec![Cell::new(0); slots.max(1) as usize].into_boxed_slice(),
            top: Cell::new(1),
        };
        stack.put(0, Value::UNDEFINED.to_bits());
        stack
    }

    fn capacity(&self) -> u32 {
        self.slots.len() as u32
    }

    #[inline]
    fn get(&self, i: u32) -> u64 {
        self.slots[i as usize].get()
    }

    #[inline]
    fn put(&self, i: u32, bits: u64) {
        self.slots[i as usize].set(bits)
    }

    /// Reports every reference in the live slots (for the anchor cell).
    pub(crate) fn trace(&self, edges: &mut Vec<u32>) {
        for slot in &self.slots[..self.top.get() as usize] {
            if let Some(r) = value_ref(slot.get()) {
                edges.push(r);
            }
        }
    }
}

/// A loaded function: what a closure runs.
#[derive(Debug)]
pub struct Template {
    pub name: String,
    /// Shared so the dispatch loop can hold it while handlers borrow the
    /// interpreter.
    pub code: Rc<[u8]>,
    pub handlers: Vec<Handler>,
    /// Constants as values; strings are atoms (kept alive by the atom
    /// table).
    pub constants: Vec<Value>,
    pub limits: Limits,
    pub params: u32,
    /// The closures' `length` property.
    pub length: u32,
    /// Whether closures are constructors with a `prototype` object.
    pub constructor: bool,
    /// Whether closures are class constructors, base or derived (task
    /// 1.12e, D-105).
    pub class_kind: ClassKind,
    /// Whether closures are generator functions (task 1.12f).
    pub generator: bool,
    /// Whether closures are async functions (task 1.12g).
    pub is_async: bool,
    /// The closures' `name` property: an atom.
    name_atom: Value,
    /// Template index of each nested function (`Func` operands).
    pub functions: Vec<u32>,
    feedback: Vec<Feedback>,
}

/// Interpreter state kept in the [`Vm`].
pub(crate) struct State {
    stack: Rc<FrameStack>,
    anchor: Option<Global<StackAnchor>>,
    templates: Vec<Template>,
    /// Atoms for the `typeof` results, by [`TypeName`].
    type_names: Vec<Value>,
    globals: Option<Globals>,
    intrinsics: Option<Intrinsics>,
    /// Host functions, by the index in their function objects.
    natives: Vec<NativeFn>,
}

/// The intrinsic objects functions and objects need (D-057), and the
/// atoms of the function properties.
pub(crate) struct Intrinsics {
    /// `Object.prototype`: an ordinary object, prototype `null`.
    pub(crate) object_prototype: Global<Object>,
    /// `Function.prototype`: a host function that returns `undefined`,
    /// prototype `Object.prototype`.
    pub(crate) function_prototype: Global<Object>,
    /// `Array.prototype`: an array, prototype `Object.prototype` (task
    /// 1.12b; its methods come with 1.13f).
    pub(crate) array_prototype: Global<Object>,
    pub(crate) length: Global<JsString>,
    pub(crate) name: Global<JsString>,
    pub(crate) prototype: Global<JsString>,
    pub(crate) constructor: Global<JsString>,
    pub(crate) message: Global<JsString>,
    pub(crate) cause: Global<JsString>,
    pub(crate) to_string: Global<JsString>,
    /// The constructor and prototype of each error type, by
    /// [`ErrorType`] (task 1.10c).
    pub(crate) errors: Vec<ErrorIntrinsics>,
    /// %ThrowTypeError% (task 1.12d); made with the error intrinsics.
    pub(crate) throw_type_error: Option<Global<Object>>,
    /// The `callee` atom (arguments objects, task 1.12d).
    pub(crate) callee: Global<JsString>,
    /// `%Symbol%`, its prototype and the well-known symbols (task 1.13c).
    pub(crate) symbols: Option<builtins::SymbolIntrinsics>,
    /// The Boolean, Number and String constructors and prototypes (task
    /// 1.13d).
    pub(crate) primitives: Option<builtins::PrimitiveIntrinsics>,
    /// `%Promise%` and `%Promise.prototype%` (task 1.14).
    pub(crate) promise: Option<builtins::PromiseIntrinsics>,
    /// %ArrayIteratorPrototype% and the array iterator functions (task
    /// 1.12c).
    pub(crate) iterators: Option<builtins::IteratorIntrinsics>,
    /// %GeneratorFunction.prototype% and %GeneratorPrototype% (task
    /// 1.12f).
    pub(crate) generators: Option<builtins::GeneratorIntrinsics>,
}

/// One error type's intrinsics: `%NativeError%` and
/// `%NativeError.prototype%`.
pub(crate) struct ErrorIntrinsics {
    pub(crate) constructor: Global<Object>,
    pub(crate) prototype: Global<Object>,
}

impl State {
    pub(crate) fn new(stack: Rc<FrameStack>) -> State {
        State {
            stack,
            anchor: None,
            templates: Vec::new(),
            type_names: Vec::new(),
            globals: None,
            intrinsics: None,
            natives: Vec::new(),
        }
    }
}

/// The global environment (ECMA-262 §9.1.1.4): the global object for
/// `var`s, functions and implicit globals, and the global lexical
/// environment for `let` and `const`.
pub(crate) struct Globals {
    object: Global<Object>,
    /// An `Env` cell (no parent) whose first `names.len()` slots are the
    /// lexical bindings; the TDZ marker until initialized.
    lexical: Global<EnvCell>,
    names: HashMap<Vec<u16>, Binding>,
}

#[derive(Clone, Copy)]
struct Binding {
    slot: u32,
    constant: bool,
}

/// Why a function couldn't be loaded.
#[derive(Clone, Debug, PartialEq)]
pub enum LoadError {
    /// The bytecode fails the verifier.
    Verify {
        function: String,
        error: VerifyError,
    },
    /// The heap is full.
    OutOfMemory,
}

/// How a run ended.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outcome {
    /// The value returned. A heap reference in it is only valid until the
    /// next allocation.
    Returned(Value),
    /// An uncaught exception, and the kind of error the engine threw, if
    /// it was one of its own (the value is then `undefined` until error
    /// objects exist).
    Threw(Value, Option<ErrorKind>),
    /// The interrupt flag stopped execution (D-007).
    Terminated,
    /// An allocation failed.
    OutOfMemory,
}

#[derive(Clone, Copy)]
enum TypeName {
    Undefined,
    Object,
    Boolean,
    Number,
    String,
    Function,
    Symbol,
    Bigint,
}

const TYPE_NAMES: [&str; 8] = [
    "undefined",
    "object",
    "boolean",
    "number",
    "string",
    "function",
    "symbol",
    "bigint",
];

impl Vm {
    /// Verifies `f` and the functions nested in it and adds them to the
    /// template table; returns the index of `f`'s template.
    pub fn load(&mut self, f: &CompiledFunction) -> Result<u32, LoadError> {
        let Vm {
            cx, tables, interp, ..
        } = self;
        let before = interp.templates.len();
        let loaded = cx.scope(|s| load_tree(s, tables, &mut interp.templates, f));
        if loaded.is_err() {
            // No half-loaded tree stays behind.
            interp.templates.truncate(before);
        }
        loaded
    }

    /// Loads `f` and calls it with `this` undefined and `args`
    /// (primitives only: a reference in `args` isn't rooted while the call
    /// is set up).
    pub fn run_function(
        &mut self,
        f: &CompiledFunction,
        args: &[Value],
    ) -> Result<Outcome, LoadError> {
        let t = self.load(f)?;
        Ok(self.call_template(t, Value::UNDEFINED, args))
    }

    /// Calls a closure of template `t` (no captured environment) with
    /// `this` and `args` as the entry frame. `this` and `args` must be
    /// primitives or atoms: other references aren't rooted while the call
    /// is set up (the embedding API, 1.9, takes rooted values).
    ///
    /// # Panics
    /// If `t` isn't a template index [`Vm::load`] returned.
    pub fn call_template(&mut self, t: u32, this: Value, args: &[Value]) -> Outcome {
        self.enter(|it| {
            let callee = match new_function(it.s, it.tables, it.intrinsics, it.templates, t, None) {
                Ok(c) => c,
                Err(()) => return Outcome::OutOfMemory,
            };
            it.tmpl = t;
            it.run(callee, this, args)
        })
    }

    /// Runs queued jobs (promise reactions, task 1.14) until the queue is
    /// empty, in the order the host's [`next_job`](host::Host::next_job)
    /// gives: ECMA-262 runs a job only when no other code is running, so
    /// an embedder calls this after a script. `Returned(undefined)` once
    /// the queue is empty; a job's uncaught exception, termination or
    /// running out of memory stops early (the remaining jobs stay
    /// queued). A job id the engine doesn't know is skipped.
    pub fn run_jobs(&mut self) -> Outcome {
        loop {
            let Some(id) = self.host.next_job() else {
                return Outcome::Returned(Value::UNDEFINED);
            };
            let Some(job) = self.tables.jobs.remove(&id.0) else {
                continue;
            };
            let out = self.enter(|it| builtins::run_job(it, &job));
            drop(job);
            if !matches!(out, Outcome::Returned(_)) {
                return out;
            }
        }
    }

    /// Jobs queued and not yet run.
    pub fn pending_jobs(&self) -> usize {
        self.tables.jobs.len()
    }

    /// Runs `f` with an interpreter over a fresh root scope (the
    /// intrinsics and globals made first); the frame stack is back to
    /// where it was afterwards.
    fn enter(&mut self, f: impl for<'r, 's> FnOnce(&mut Interp<'r, 's>) -> Outcome) -> Outcome {
        let Vm {
            cx,
            tables,
            interp,
            interrupt,
            host,
        } = self;
        cx.scope(|s| {
            if prepare(s, tables, interp).is_err() {
                return Outcome::OutOfMemory;
            }
            let stack = interp.stack.clone();
            let base_top = stack.top.get();
            let mut it = Interp {
                s,
                stack: &stack,
                templates: &mut interp.templates,
                type_names: &interp.type_names,
                globals: interp.globals.as_mut().expect("made by prepare"),
                intrinsics: interp.intrinsics.as_ref().expect("made by prepare"),
                tables,
                natives: &mut interp.natives,
                host: &mut **host,
                interrupt: interrupt.as_ref(),
                fp: 0,
                tmpl: 0,
                depth: 0,
                json_depth: 0,
                last_error: None,
                terminating: false,
                oom: false,
                pending: None,
            };
            let out = f(&mut it);
            stack.top.set(base_top);
            out
        })
    }

    /// Makes the intrinsics, the built-in globals and the global
    /// environment now instead of on the first run (they are made once
    /// per engine either way).
    pub fn init(&mut self) -> Result<(), LoadError> {
        let Vm {
            cx, tables, interp, ..
        } = self;
        cx.scope(|s| prepare(s, tables, interp))
            .map_err(|()| LoadError::OutOfMemory)
    }

    /// Loads script `f` (from `compile_script`) and runs it. Scripts run
    /// in order share the global object and the global lexical
    /// environment, like several `<script>` elements.
    pub fn run_script(&mut self, f: &CompiledFunction) -> Result<Outcome, LoadError> {
        let t = self.load(f)?;
        Ok(self.call_template(t, Value::UNDEFINED, &[]))
    }

    /// The value of global `name`: its lexical binding if it has one (the
    /// TDZ marker if uninitialized), else the global object's own
    /// property (`None` for an accessor property). A heap reference in it
    /// is valid until the next allocation.
    pub fn global(&self, name: &str) -> Option<Value> {
        let g = self.interp.globals.as_ref()?;
        let nogc = self.cx.nogc();
        let units: Vec<u16> = name.encode_utf16().collect();
        if let Some(b) = g.names.get(&units) {
            return Some(lexical_get(nogc, g, b.slot));
        }
        let key = self.tables.atoms.get(&units)?.get(nogc);
        match object::get_own(nogc, g.object.get(nogc), key)? {
            (PropertyValue::Data(v), _) => Some(v),
            (PropertyValue::Accessor { .. }, _) => None,
        }
    }

    /// The code units of string value `v`, if it is a live string.
    pub fn string_units(&self, v: Value) -> Option<Vec<u16>> {
        units_of(self.cx.nogc(), v)
    }

    /// `v` copied out of the heap (for an [`Outcome`]'s value, which is
    /// only valid until the next allocation).
    pub fn host_value(&self, v: Value) -> HostValue {
        host_value(self.cx.nogc(), v)
    }

    /// The error name and message of a thrown value `v`, if it is an
    /// object with a name: its `name` property (own or inherited, a
    /// string), else its constructor's `name`; the message is its
    /// `message` property if that is a string, else empty. Getters aren't
    /// run. A heap reference in `v` must still be valid (no allocation
    /// since the run returned it).
    pub fn error_summary(&self, v: Value) -> Option<(String, String)> {
        let nogc = self.cx.nogc();
        let o = cell_of::<Object>(nogc, v, CellKind::Object)?;
        let atoms = &self.tables.atoms;
        let text = |o: Gc<'_, Object>, key: &str| -> Option<String> {
            let units: Vec<u16> = key.encode_utf16().collect();
            let k = atoms.get(&units)?.get(nogc);
            match object::get(nogc, o, k) {
                object::Got::Value(v) => units_of(nogc, v).map(|u| String::from_utf16_lossy(&u)),
                object::Got::Getter(_) => None,
            }
        };
        let name = text(o, "name").or_else(|| {
            let units: Vec<u16> = "constructor".encode_utf16().collect();
            let k = atoms.get(&units)?.get(nogc);
            match object::get(nogc, o, k) {
                object::Got::Value(c) => {
                    text(cell_of::<Object>(nogc, c, CellKind::Object)?, "name")
                }
                object::Got::Getter(_) => None,
            }
        })?;
        Some((name, text(o, "message").unwrap_or_default()))
    }

    /// Installs host function `f` as global `name`: a writable,
    /// configurable, non-enumerable property of the global object, like a
    /// built-in function (ECMA-262 §18). Replaces an earlier one of the
    /// same name. A `let` or `const` of that name shadows it, as for any
    /// global property.
    pub fn define_native(&mut self, name: &str, f: NativeFn) -> Result<(), DefineError> {
        let Vm {
            cx, tables, interp, ..
        } = self;
        // Before the index is picked: `prepare` adds `Function.prototype`'s
        // host function to the table.
        cx.scope(|s| prepare(s, tables, interp))
            .map_err(|()| DefineError::OutOfMemory)?;
        // Replacing a host function reuses its slot in the table.
        let existing = {
            let nogc = cx.nogc();
            interp.globals.as_ref().and_then(|g| {
                let units: Vec<u16> = name.encode_utf16().collect();
                let key = tables.atoms.get(&units)?.get(nogc);
                match object::get_own(nogc, g.object.get(nogc), key)? {
                    (PropertyValue::Data(v), _) => native_index(nogc, v),
                    (PropertyValue::Accessor { .. }, _) => None,
                }
            })
        };
        let index = existing.unwrap_or(interp.natives.len());
        let done = cx.scope(|s| {
            let oom = |_| DefineError::OutOfMemory;
            let intrinsics = interp.intrinsics.as_ref().expect("made by prepare");
            let k = string::atom(s, tables, name).map_err(oom)?.bind(s.nogc());
            let k = s.root(k);
            let proto = s.root(intrinsics.function_prototype.get(s.nogc()));
            let c = new_host_function(s, tables, intrinsics, proto, index as u64, k, 0)
                .map_err(|()| DefineError::OutOfMemory)?
                .bind(s.nogc());
            let c = s.root(c);
            let globals = interp.globals.as_ref().expect("made by prepare");
            let o = s.root(globals.object.get(s.nogc()));
            let attrs = Attrs(Attrs::WRITABLE.0 | Attrs::CONFIGURABLE.0);
            match object::define(s, o, k, RootedValue::Object(c), attrs) {
                Ok(true) => Ok(()),
                Ok(false) => Err(DefineError::Refused),
                Err(_) => Err(DefineError::OutOfMemory),
            }
        });
        if done.is_ok() {
            match existing {
                Some(i) => interp.natives[i] = f,
                None => interp.natives.push(f),
            }
        }
        done
    }

    /// Frames' worth of slots in use (for tests: back to the base after a
    /// run).
    pub fn stack_top(&self) -> u32 {
        self.interp.stack.top.get()
    }

    /// Loaded templates.
    pub fn template(&self, t: u32) -> &Template {
        &self.interp.templates[t as usize]
    }
}

fn load_tree(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    templates: &mut Vec<Template>,
    f: &CompiledFunction,
) -> Result<u32, LoadError> {
    let limits = f.limits();
    verify(&f.code, &limits)
        .and_then(|()| verify_handlers(&f.code, &f.handlers, &limits))
        .map_err(|error| LoadError::Verify {
            function: f.name.clone(),
            error,
        })?;
    let mut constants = Vec::with_capacity(f.constants.len());
    for c in &f.constants {
        constants.push(match c {
            Constant::Number(d) => Value::number(*d),
            Constant::String(text) => {
                let a = string::atom(s, tables, text)
                    .map_err(|_| LoadError::OutOfMemory)?
                    .bind(s.nogc());
                Value::string(HeapRef(a.offset()))
            }
        });
    }
    let name_atom = string::atom(s, tables, &f.name)
        .map_err(|_| LoadError::OutOfMemory)?
        .bind(s.nogc());
    let name_atom = Value::string(HeapRef(name_atom.offset()));
    let index = templates.len() as u32;
    templates.push(Template {
        name: f.name.clone(),
        code: f.code.as_slice().into(),
        handlers: f.handlers.clone(),
        constants,
        limits,
        params: f.params,
        length: f.length,
        constructor: f.constructor,
        class_kind: f.class_kind,
        generator: f.generator,
        is_async: f.is_async,
        name_atom,
        functions: Vec::new(),
        feedback: vec![Feedback::NONE; f.ics as usize],
    });
    let mut functions = Vec::with_capacity(f.functions.len());
    for g in &f.functions {
        functions.push(load_tree(s, tables, templates, g)?);
    }
    templates[index as usize].functions = functions;
    Ok(index)
}

/// Makes the stack anchor, the global environment and the `typeof`
/// atoms on first use.
fn prepare(s: &mut Scope<'_>, tables: &mut Tables, st: &mut State) -> Result<(), ()> {
    if st.anchor.is_none() {
        let a = s.alloc::<StackAnchor>(8).map_err(|_| ())?.bind(s.nogc());
        s.nogc().write_u64(a, 0, CellKind::Stack as u64);
        st.anchor = Some(s.nogc().global(a));
    }
    if st.intrinsics.is_none() {
        st.intrinsics = Some(make_intrinsics(s, tables, &mut st.natives)?);
    }
    if st.globals.is_none() {
        let proto = st
            .intrinsics
            .as_ref()
            .expect("just made")
            .object_prototype
            .get(s.nogc());
        let proto = s.root(proto);
        let o = object::new_object(s, tables, Some(proto), object::DEFAULT_INLINE)
            .map_err(|_| ())?
            .bind(s.nogc());
        let object = s.nogc().global(o);
        let e = s
            .alloc::<EnvCell>(ENV_SLOTS + 8 * FIRST_LEXICAL_SLOTS)
            .map_err(|_| ())?
            .bind(s.nogc());
        let nogc = s.nogc();
        init_env(nogc, e, FIRST_LEXICAL_SLOTS, None);
        let globals = Globals {
            object,
            lexical: nogc.global(e),
            names: HashMap::new(),
        };
        let intrinsics = st.intrinsics.as_ref().expect("just made");
        builtins::install_globals(s, tables, intrinsics, &globals.object)?;
        st.globals = Some(globals);
    }
    if st.type_names.is_empty() {
        for name in TYPE_NAMES {
            let a = string::atom(s, tables, name)
                .map_err(|_| ())?
                .bind(s.nogc());
            st.type_names.push(Value::string(HeapRef(a.offset())));
        }
    }
    Ok(())
}

/// The intrinsics and the function property atoms (on first use).
fn make_intrinsics(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    natives: &mut Vec<NativeFn>,
) -> Result<Intrinsics, ()> {
    let oom = |_| ();
    let mut atom = |s: &mut Scope<'_>, text: &str| -> Result<Global<JsString>, ()> {
        let a = string::atom(s, tables, text).map_err(oom)?.bind(s.nogc());
        Ok(s.nogc().global(a))
    };
    let length = atom(s, "length")?;
    let name = atom(s, "name")?;
    let prototype = atom(s, "prototype")?;
    let constructor = atom(s, "constructor")?;
    let message = atom(s, "message")?;
    let cause = atom(s, "cause")?;
    let to_string = atom(s, "toString")?;
    let callee = atom(s, "callee")?;
    let empty = atom(s, "")?;
    let op = object::new_object(s, tables, None, object::DEFAULT_INLINE)
        .map_err(oom)?
        .bind(s.nogc());
    let object_prototype = s.nogc().global(op);
    // Function.prototype accepts any arguments and returns undefined
    // (ECMA-262 §20.2.3).
    let index = natives.len() as u32;
    let fp = s.scope(|n| -> Result<Global<Object>, ()> {
        let proto = n.root(object_prototype.get(n.nogc()));
        let f = object::new_function_object(n, tables, proto, FUNCTION_INLINE, object::HOST)
            .map_err(oom)?
            .bind(n.nogc());
        let nogc = n.nogc();
        nogc.write_u32(f, object::internal_word(nogc, f), index);
        let f = n.root(f);
        let (l, nm) = (n.root(length.get(n.nogc())), n.root(name.get(n.nogc())));
        let e = RootedValue::String(n.root(empty.get(n.nogc())));
        define_fixed(n, f, l, RootedValue::Primitive(Value::from_i32(0)))?;
        define_fixed(n, f, nm, e)?;
        Ok(n.nogc().global(f.get(n.nogc())))
    })?;
    let ap = s.scope(|n| -> Result<Global<Object>, ()> {
        let proto = n.root(object_prototype.get(n.nogc()));
        let a = elements::new_array(n, tables, Some(proto))
            .map_err(oom)?
            .bind(n.nogc());
        Ok(n.nogc().global(a))
    })?;
    let mut intrinsics = Intrinsics {
        object_prototype,
        function_prototype: fp,
        array_prototype: ap,
        length,
        name,
        prototype,
        constructor,
        message,
        cause,
        to_string,
        errors: Vec::new(),
        throw_type_error: None,
        callee,
        symbols: None,
        primitives: None,
        promise: None,
        iterators: None,
        generators: None,
    };
    builtins::make_intrinsics(s, tables, &mut intrinsics)?;
    // Only once everything exists: a failed attempt leaves no dead entry.
    natives.push(Box::new(|_, _| Ok(HostValue::Undefined)));
    Ok(intrinsics)
}

/// Defines `length` or `name` on a new function: not writable, not
/// enumerable, configurable (ECMA-262 §10.2.9, §10.2.10).
pub(crate) fn define_fixed(
    s: &mut Scope<'_>,
    f: ferrojs_core::gc::Root<'_, Object>,
    key: ferrojs_core::gc::Root<'_, JsString>,
    v: RootedValue<'_>,
) -> Result<(), ()> {
    match object::define(s, f, key, v, Attrs::CONFIGURABLE) {
        Ok(true) => Ok(()),
        _ => Err(()),
    }
}

/// A new closure of template `t` (OrdinaryFunctionCreate, plus
/// MakeConstructor for constructors); `env` is an environment cell offset
/// (rooted by the caller: it is read again after the allocation).
fn new_function(
    s: &mut Scope<'_>,
    tables: &mut Tables,
    intr: &Intrinsics,
    templates: &[Template],
    t: u32,
    env: Option<&dyn Fn() -> u32>,
) -> Result<Value, ()> {
    let tmpl = &templates[t as usize];
    let (length, name_atom, constructor) = (tmpl.length, tmpl.name_atom, tmpl.constructor);
    // A generator function (task 1.12f, §15.5.3): its prototype is
    // %GeneratorFunction.prototype%, and its `prototype` a fresh object
    // inheriting %GeneratorPrototype% with no `constructor`.
    let generators = intr.generators.as_ref().filter(|_| tmpl.generator);
    // An async function's prototype is %AsyncFunction.prototype%
    // (§15.8.4, task 1.12g); it has no `prototype` of its own.
    let async_proto = intr
        .generators
        .as_ref()
        .filter(|_| tmpl.is_async)
        .map(|g| &g.async_function_prototype);
    s.scope(|n| {
        let oom = |_| ();
        let proto = match (generators, async_proto) {
            (Some(g), _) => n.root(g.function_prototype.get(n.nogc())),
            (None, Some(a)) => n.root(a.get(n.nogc())),
            (None, None) => n.root(intr.function_prototype.get(n.nogc())),
        };
        let f = object::new_function_object(n, tables, proto, FUNCTION_INLINE, object::CLOSURE)
            .map_err(oom)?
            .bind(n.nogc());
        let nogc = n.nogc();
        let at = object::internal_word(nogc, f);
        nogc.write_u32(f, at, t);
        let env = env.map_or(0, |e| e());
        nogc.write_ref(f, at + 4, nogc.handle::<EnvCell>(env));
        let f = n.root(f);
        let len = n.root(intr.length.get(n.nogc()));
        let length = Value::from_i32(i32::try_from(length).unwrap_or(i32::MAX));
        define_fixed(n, f, len, RootedValue::Primitive(length))?;
        let key = n.root(intr.name.get(n.nogc()));
        let name = rooted(n, name_atom).ok_or(())?;
        define_fixed(n, f, key, name)?;
        if let Some(g) = generators {
            let gp = n.root(g.prototype.get(n.nogc()));
            let p = object::new_object(n, tables, Some(gp), object::DEFAULT_INLINE)
                .map_err(oom)?
                .bind(n.nogc());
            let p = n.root(p);
            let key = n.root(intr.prototype.get(n.nogc()));
            if object::define(n, f, key, RootedValue::Object(p), Attrs::WRITABLE) != Ok(true) {
                return Err(());
            }
        } else if constructor {
            // MakeConstructor: a fresh prototype object whose
            // `constructor` is the function.
            let op = n.root(intr.object_prototype.get(n.nogc()));
            let p = object::new_object(n, tables, Some(op), object::DEFAULT_INLINE)
                .map_err(oom)?
                .bind(n.nogc());
            let p = n.root(p);
            let key = n.root(intr.constructor.get(n.nogc()));
            let attrs = Attrs(Attrs::WRITABLE.0 | Attrs::CONFIGURABLE.0);
            if object::define(n, p, key, RootedValue::Object(f), attrs) != Ok(true) {
                return Err(());
            }
            let key = n.root(intr.prototype.get(n.nogc()));
            if object::define(n, f, key, RootedValue::Object(p), Attrs::WRITABLE) != Ok(true) {
                return Err(());
            }
        }
        Ok(Value::object(HeapRef(f.get(n.nogc()).offset())))
    })
}

/// A new host function object with internal word `word` (a host
/// function table index, or a built-in's tag and index), prototype
/// `proto`, named `name`, with `length` `length`. Built-in constructors
/// get their `prototype` property from the caller.
pub(crate) fn new_host_function<'s>(
    s: &mut Scope<'s>,
    tables: &mut Tables,
    intr: &Intrinsics,
    proto: ferrojs_core::gc::Root<'_, Object>,
    word: u64,
    name: ferrojs_core::gc::Root<'_, JsString>,
    length: u32,
) -> Result<ferrojs_core::Unbound<Object>, ()> {
    let oom = |_| ();
    let f = object::new_function_object(s, tables, proto, FUNCTION_INLINE, object::HOST)
        .map_err(oom)?
        .bind(s.nogc());
    let nogc = s.nogc();
    nogc.write_u64(f, object::internal_word(nogc, f), word);
    let f = s.root(f);
    let len = s.root(intr.length.get(s.nogc()));
    let length = Value::from_i32(i32::try_from(length).unwrap_or(i32::MAX));
    define_fixed(s, f, len, RootedValue::Primitive(length))?;
    let key = s.root(intr.name.get(s.nogc()));
    define_fixed(s, f, key, RootedValue::String(name))?;
    Ok(f.get(s.nogc()).unbind())
}

/// Function object `v`'s header flags and internal word, if `v` is a
/// live function object.
/// On the call path: one header read, one internal word read.
#[inline]
pub(crate) fn function_word(nogc: NoGc<'_>, v: Value) -> Option<(u64, u64)> {
    let Kind::Object(HeapRef(r)) = v.kind() else {
        return None;
    };
    let o = nogc.handle::<Object>(r)?;
    let header = nogc.read_u64(o, 0);
    if header as u8 != CellKind::Object as u8 || header & (object::CLOSURE | object::HOST) == 0 {
        return None;
    }
    let word = object::INLINE + 8 * object::inline_count(header);
    Some((header & 0xff00, nogc.read_u64(o, word)))
}

/// Fills a new environment cell of `count` slots with `undefined`.
fn init_env(nogc: NoGc<'_>, e: Gc<'_, EnvCell>, count: u32, parent: Option<Gc<'_, EnvCell>>) {
    nogc.write_u64(e, 0, CellKind::Env as u64 | (u64::from(count) << 32));
    nogc.write_ref(e, ENV_PARENT, parent);
    for i in 0..count {
        nogc.write_u64(e, ENV_SLOTS + 8 * i, Value::UNDEFINED.to_bits());
    }
}

/// Global lexical binding `slot`'s value.
fn lexical_get(nogc: NoGc<'_>, g: &Globals, slot: u32) -> Value {
    let bits = nogc.read_u64(g.lexical.get(nogc), ENV_SLOTS + 8 * slot);
    Value::from_bits_checked(bits).unwrap_or(Value::UNINITIALIZED)
}

/// The code units of string value `v`, if it is a live string cell.
fn units_of(nogc: NoGc<'_>, v: Value) -> Option<Vec<u16>> {
    let Kind::String(HeapRef(r)) = v.kind() else {
        return None;
    };
    let s = nogc.handle::<JsString>(r)?;
    (nogc.read_u8(s, 0) == CellKind::String as u8).then(|| string::units(nogc, s))
}

/// `v` rooted in scope `n` (for storing it after allocations), or `None`
/// for values a property can't hold (the TDZ marker, dead references).
pub(crate) fn rooted<'n>(n: &Scope<'n>, v: Value) -> Option<RootedValue<'n>> {
    let nogc = n.nogc();
    match v.kind() {
        Kind::String(HeapRef(r)) => Some(RootedValue::String(n.root(nogc.handle(r)?))),
        Kind::Object(HeapRef(r)) => Some(RootedValue::Object(n.root(nogc.handle(r)?))),
        Kind::Other(ferrojs_value::OtherKind::Symbol, _) => Some(RootedValue::Symbol(
            n.root(crate::symbol::of_value(nogc, v)?),
        )),
        Kind::Other(..) | Kind::Uninitialized => None,
        _ => Some(RootedValue::Primitive(v)),
    }
}

/// How a call went on: in a new frame, or done (a host function's
/// result).
enum Called {
    Frame,
    Native(Value),
}

/// The host function index of `v`, if it is a live host function (not
/// a built-in).
fn native_index(nogc: NoGc<'_>, v: Value) -> Option<usize> {
    match function_word(nogc, v)? {
        (flags, word)
            if flags & (object::HOST | object::BOUND) == object::HOST
                && word & builtins::BUILTIN_TAG == 0 =>
        {
            Some(word as u32 as usize)
        }
        _ => None,
    }
}

/// The built-in `v` is, if it is a live built-in function object.
pub(crate) fn builtin_of(nogc: NoGc<'_>, v: Value) -> Option<Builtin> {
    match function_word(nogc, v)? {
        (flags, word)
            if flags & (object::HOST | object::BOUND) == object::HOST
                && word & builtins::BUILTIN_TAG != 0 =>
        {
            Builtin::from_index(word as u32)
        }
        _ => None,
    }
}

/// `v` copied out of the heap ([`HostValue`]).
fn host_value(nogc: NoGc<'_>, v: Value) -> HostValue {
    match v.kind() {
        Kind::Undefined | Kind::Uninitialized => HostValue::Undefined,
        Kind::Null => HostValue::Null,
        Kind::Bool(b) => HostValue::Bool(b),
        Kind::Int32(_) | Kind::Double(_) => HostValue::Number(v.as_number().unwrap_or(f64::NAN)),
        Kind::String(_) => match units_of(nogc, v) {
            Some(u) => HostValue::String(String::from_utf16_lossy(&u)),
            None => HostValue::Undefined,
        },
        Kind::Object(_) => {
            if function_word(nogc, v).is_some() {
                HostValue::Function
            } else {
                HostValue::Object
            }
        }
        // Symbols (and BigInts, later) have no host form yet.
        Kind::Other(..) => HostValue::Object,
    }
}

/// The string cell of string value `v`, if it is a live string.
fn string_cell(nogc: NoGc<'_>, v: Value) -> Option<Gc<'_, JsString>> {
    let Kind::String(HeapRef(r)) = v.kind() else {
        return None;
    };
    let s = nogc.handle::<JsString>(r)?;
    (nogc.read_u8(s, 0) == CellKind::String as u8).then_some(s)
}

/// The cell `v` refers to if it is a live cell of `kind`.
pub(crate) fn cell_of<'a, T>(nogc: NoGc<'a>, v: Value, kind: CellKind) -> Option<Gc<'a, T>> {
    let Kind::Object(HeapRef(r)) = v.kind() else {
        return None;
    };
    let c = nogc.handle::<T>(r)?;
    (nogc.read_u8(c, 0) == kind as u8).then_some(c)
}

/// Writes value `v` into `cell` at `field`, with the barrier.
fn store<T>(nogc: NoGc<'_>, cell: Gc<'_, T>, field: u32, v: Value) {
    let bits = v.to_bits();
    let referent = value_ref(bits).and_then(|r| nogc.handle::<()>(r));
    nogc.write_value_bits(cell, field, bits, referent);
}

/// A property key after ToPropertyKey.
enum Key {
    /// An array index: the elements store.
    Index(u32),
    /// Any other key, as code units: a named property.
    Name(Vec<u16>),
    /// A symbol: its cell's offset (task 1.13c).
    Symbol(u32),
}

/// The base of a property access.
enum Base<'a> {
    Object(Gc<'a, Object>),
    /// A string primitive and its length.
    String(Gc<'a, JsString>, u32),
    /// A number or boolean.
    Primitive,
    Nullish,
    /// Anything that isn't a value (the TDZ marker, a dead reference).
    Other,
}

/// ToNumber for primitives other than strings and symbols.
fn to_number(v: Value) -> Option<f64> {
    match v.kind() {
        Kind::Undefined => Some(f64::NAN),
        Kind::Null => Some(0.0),
        Kind::Bool(b) => Some(if b { 1.0 } else { 0.0 }),
        Kind::Int32(i) => Some(f64::from(i)),
        Kind::Double(d) => Some(d),
        Kind::Object(_) | Kind::String(_) | Kind::Other(..) | Kind::Uninitialized => None,
    }
}

/// The interpreter over one entry call.
pub(crate) struct Interp<'r, 's> {
    pub(crate) s: &'r mut Scope<'s>,
    stack: &'r FrameStack,
    templates: &'r mut Vec<Template>,
    type_names: &'r [Value],
    globals: &'r mut Globals,
    pub(crate) intrinsics: &'r Intrinsics,
    pub(crate) tables: &'r mut Tables,
    natives: &'r mut Vec<NativeFn>,
    /// The embedder's hooks (D-041): `Math.random`, job order (1.14).
    pub(crate) host: &'r mut dyn crate::host::Host,
    interrupt: &'r std::sync::atomic::AtomicBool,
    fp: u32,
    tmpl: u32,
    /// How many built-in calls into script code ([`Interp::call_value`])
    /// are running, one inside the other.
    depth: u32,
    /// How many levels of JSON's reviver walk and `JSON.stringify` are
    /// running, across nested calls (task 1.13i).
    pub(crate) json_depth: u32,
    last_error: Option<ErrorKind>,
    terminating: bool,
    oom: bool,
    /// The getter or setter call a property op left for the dispatch
    /// loop ([`Flow::Accessor`]). Its values are references read from
    /// live objects; the loop writes them into a frame before anything
    /// can allocate.
    pending: Option<PendingCall>,
}

/// An accessor call waiting for the dispatch loop.
#[derive(Clone, Copy, Debug)]
struct PendingCall {
    callee: Value,
    this: Value,
    /// The setter's argument; `None` for a getter.
    arg: Option<Value>,
}

impl Interp<'_, '_> {
    #[inline]
    fn slot(&self, n: u32) -> u64 {
        self.stack.get(self.fp + n)
    }

    #[inline]
    fn set_slot(&self, n: u32, bits: u64) {
        self.stack.put(self.fp + n, bits)
    }

    fn template(&self) -> &Template {
        &self.templates[self.tmpl as usize]
    }

    /// The running function's code.
    fn code(&self) -> Rc<[u8]> {
        self.template().code.clone()
    }

    /// The running function's callee, the arguments it was passed and
    /// its parameter count (for its arguments object, task 1.12d): right
    /// only before it writes a parameter register.
    pub(crate) fn frame_arguments(&self) -> (Value, Vec<Value>, u32) {
        let t = self.template();
        let argc = self.slot(ARGC) as u32;
        let value = |slot| Value::from_bits_checked(self.slot(slot)).unwrap_or(Value::UNDEFINED);
        let args = (0..argc)
            .map(|i| {
                if i < t.params {
                    value(HEADER + i)
                } else {
                    value(HEADER + t.limits.registers + (i - t.params))
                }
            })
            .collect();
        (value(CALLEE), args, t.params)
    }

    /// The end of the current frame: registers, then extra arguments.
    fn frame_end(&self) -> u32 {
        let t = self.template();
        let extra = (self.slot(ARGC) as u32).saturating_sub(t.params);
        self.fp + HEADER + t.limits.registers + extra
    }

    fn env(&self) -> Value {
        Value::from_bits_checked(self.slot(ENV)).unwrap_or(Value::UNDEFINED)
    }

    /// The template of closure `callee` (a value in a frame).
    #[inline]
    fn template_of(&self, callee: Value) -> Option<u32> {
        self.closure_word(callee).map(|word| word as u32)
    }

    /// Closure `callee`'s internal word: its template in the low half,
    /// its environment's offset (0 for none) in the high half. Fixed when
    /// the closure is made, and the heap doesn't move cells (D-002), so a
    /// call reads it once and passes it on to [`Self::write_frame`].
    #[inline]
    fn closure_word(&self, callee: Value) -> Option<u64> {
        match function_word(self.s.nogc(), callee)? {
            (flags, word) if flags & object::CLOSURE != 0 => Some(word),
            _ => None,
        }
    }

    /// The host function index of `callee`, if it is a host function.
    fn native_of(&self, callee: Value) -> Option<usize> {
        native_index(self.s.nogc(), callee)
    }

    /// `v` copied out of the heap for a host function.
    fn host_value(&self, v: Value) -> HostValue {
        host_value(self.s.nogc(), v)
    }

    /// A host function's result as a value (strings are allocated);
    /// objects and functions can't be made from the host side.
    fn value_of_host(&mut self, h: HostValue) -> Completion {
        match h {
            HostValue::Undefined => Ok(Value::UNDEFINED),
            HostValue::Null => Ok(Value::NULL),
            HostValue::Bool(b) => Ok(Value::from_bool(b)),
            HostValue::Number(x) => Ok(Value::number(x)),
            HostValue::String(t) => {
                let units: Vec<u16> = t.encode_utf16().collect();
                self.make_string(&units)
            }
            HostValue::Object | HostValue::Function => Err(self.error(ErrorKind::HostResult)),
        }
    }

    /// Calls `callee`, which isn't a closure: a host function or a
    /// built-in runs to completion without a frame; anything else is a
    /// `TypeError`.
    fn call_host(&mut self, callee: Value, this: Value, args: &[Value]) -> Result<Called, Thrown> {
        if let Some(i) = self.native_of(callee) {
            return self.call_native(i, this, args).map(Called::Native);
        }
        if let Some(b) = builtin_of(self.s.nogc(), callee) {
            if let Flow::Throw = self.check_interrupt() {
                return Err(Thrown);
            }
            return builtins::call(self, b, callee, this, args, Value::UNDEFINED)
                .map(Called::Native);
        }
        Err(self.error(ErrorKind::NotCallable))
    }

    /// Calls host function `i` with `this` and `args`: its result, or
    /// the throw (its error value, already pending).
    fn call_native(&mut self, i: usize, this: Value, args: &[Value]) -> Result<Value, Thrown> {
        if let Flow::Throw = self.check_interrupt() {
            return Err(Thrown);
        }
        // Copies: nothing below holds a heap reference while the host
        // function runs, and it can't allocate on the engine's heap.
        let this = self.host_value(this);
        let args: Vec<HostValue> = args.iter().map(|&a| self.host_value(a)).collect();
        let f = self
            .natives
            .get_mut(i)
            .expect("native cells index the table");
        match f(&this, &args) {
            Ok(h) => self.value_of_host(h),
            Err(h) => {
                let v = self.value_of_host(h)?;
                self.last_error = None;
                self.stack.put(0, v.to_bits());
                Err(Thrown)
            }
        }
    }

    /// Throws a new error object for engine error `e` (task 1.10c): its
    /// type and message come from [`builtins::describe`].
    pub(crate) fn error(&mut self, e: ErrorKind) -> Thrown {
        let (ty, message) = builtins::describe(e);
        let thrown = self.throw_error(ty, message);
        if !self.oom {
            self.last_error = Some(e);
        }
        thrown
    }

    /// Throws a new error object of type `ty` with `message`, as the
    /// built-ins do (no [`ErrorKind`] is recorded).
    pub(crate) fn throw_error(&mut self, ty: ErrorType, message: &str) -> Thrown {
        let units: Vec<u16> = message.encode_utf16().collect();
        let proto = self.intrinsics.errors[ty as usize]
            .prototype
            .get(self.s.nogc())
            .offset();
        match builtins::new_error_object(self, proto, Some(&units), None) {
            Ok(v) => {
                self.last_error = None;
                self.stack.put(0, v.to_bits());
                Thrown
            }
            Err(()) => self.out_of_memory(),
        }
    }

    /// A throw for what this interpreter can't do yet (strings, objects):
    /// `undefined` with no error kind, like the toy context.
    pub(crate) fn fail<T>(&mut self) -> Result<T, Thrown> {
        self.last_error = None;
        self.stack.put(0, Value::UNDEFINED.to_bits());
        Err(Thrown)
    }

    /// Whether the run is stopping (out of memory, an interrupt): no
    /// handler may catch what is being thrown.
    pub(crate) fn is_terminating(&self) -> bool {
        self.terminating
    }

    /// Allocation failed: stop, uncatchably.
    pub(crate) fn out_of_memory(&mut self) -> Thrown {
        self.oom = true;
        self.terminating = true;
        self.stack.put(0, Value::UNDEFINED.to_bits());
        Thrown
    }

    /// Flattens string value `v` if it is a rope that hasn't been
    /// (task 1.17, D-067), before it is read in full: later reads of it
    /// copy one flat string instead of walking the tree. Best effort: if
    /// the allocation fails the rope stays and reads still walk it.
    #[inline(always)]
    fn flatten(&mut self, v: Value) {
        if v.is_string() {
            self.flatten_string(v);
        }
    }
    #[inline(never)]
    fn flatten_string(&mut self, v: Value) {
        let nogc = self.s.nogc();
        let Some(r) = string_cell(nogc, v) else {
            return;
        };
        if !string::needs_flatten(nogc, r) {
            return;
        }
        let _ = self.s.scope(|n| {
            let r = n.root(string_cell(n.nogc(), v).expect("a string"));
            string::flatten(n, r)
        });
    }

    fn numbers(&mut self, a: Value, b: Value, f: impl FnOnce(f64, f64) -> f64) -> Completion {
        if coerce::slow(a) || coerce::slow(b) {
            return self.numbers_slow(a, b, f);
        }
        self.flatten(a);
        self.flatten(b);
        match (self.num(a), self.num(b)) {
            (Some(x), Some(y)) => Ok(Value::number(f(x, y))),
            _ => self.fail(),
        }
    }

    fn predicate(&mut self, a: Value, b: Value, f: impl FnOnce(f64, f64) -> bool) -> Completion {
        self.flatten(a);
        self.flatten(b);
        match (self.num(a), self.num(b)) {
            (Some(x), Some(y)) => Ok(Value::from_bool(f(x, y))),
            _ => self.fail(),
        }
    }

    /// The code units of string value `v`.
    pub(crate) fn units(&self, v: Value) -> Option<Vec<u16>> {
        units_of(self.s.nogc(), v)
    }

    /// The length of string value `v`, without copying it.
    fn str_len(&self, v: Value) -> Option<u32> {
        let nogc = self.s.nogc();
        string_cell(nogc, v).map(|s| string::len(nogc, s))
    }

    /// Whether `a` and `b` are strings with the same contents.
    fn same_string(&self, a: Value, b: Value) -> bool {
        if a.is_string() && a == b {
            return true;
        }
        // In place, without copying either (lengths first).
        let nogc = self.s.nogc();
        match (string_cell(nogc, a), string_cell(nogc, b)) {
            (Some(x), Some(y)) => string::equal(nogc, x, y),
            _ => false,
        }
    }

    /// ToNumber for primitives other than symbols (strings by
    /// StringToNumber); `None` for objects until ToPrimitive exists.
    pub(crate) fn num(&self, v: Value) -> Option<f64> {
        if v.is_string() {
            // A lone surrogate becomes U+FFFD, which is just as invalid in
            // a StringNumericLiteral: the result is NaN either way.
            return self
                .units(v)
                .map(|u| number::string_to_number(&String::from_utf16_lossy(&u)));
        }
        to_number(v)
    }

    /// Flattens string value `v` if it is an unflattened rope (for the
    /// built-ins, before reading it unit by unit).
    pub(crate) fn flatten_value(&mut self, v: Value) {
        self.flatten(v);
    }

    /// The string cell of string value `v` (for the built-ins).
    pub(crate) fn string_cell_of(&self, v: Value) -> Option<Gc<'_, JsString>> {
        string_cell(self.s.nogc(), v)
    }

    /// ToNumber for primitives other than symbols (for the built-ins).
    pub(crate) fn number_of(&self, v: Value) -> Option<f64> {
        self.num(v)
    }

    /// ToString for primitives other than symbols, as code units.
    pub(crate) fn text(&self, v: Value) -> Option<Vec<u16>> {
        let t = match v.kind() {
            Kind::String(_) => return self.units(v),
            Kind::Undefined => "undefined".to_owned(),
            Kind::Null => "null".to_owned(),
            Kind::Bool(b) => b.to_string(),
            _ => number::to_js_string(v.as_number()?),
        };
        Some(t.encode_utf16().collect())
    }

    /// Code-unit order of two strings, if both are.
    fn string_order(&self, a: Value, b: Value) -> Option<std::cmp::Ordering> {
        if !(a.is_string() && b.is_string()) {
            return None;
        }
        let nogc = self.s.nogc();
        Some(string::compare(
            nogc,
            string_cell(nogc, a)?,
            string_cell(nogc, b)?,
        ))
    }

    /// The `RangeError` for a string longer than [`MAX_STRING_UNITS`].
    #[cold]
    fn string_too_long(&mut self) -> Thrown {
        self.throw_error(ErrorType::Range, "the string would be too long")
    }

    /// A new (not interned) string cell holding `units`.
    pub(crate) fn make_string(&mut self, units: &[u16]) -> Completion {
        if units.len() > MAX_STRING_UNITS {
            return Err(self.string_too_long());
        }
        match string::alloc_units(self.s, units) {
            Ok(g) => Ok(Value::string(HeapRef(g.bind(self.s.nogc()).offset()))),
            Err(_) => Err(self.out_of_memory()),
        }
    }

    /// `a + b` when either is a string: ToString of the side that isn't
    /// (short text), then a flat copy for short results and a rope over
    /// two string cells for long ones, so nothing long is copied (task
    /// 1.17, D-067). Kept out of `rt_add` so the numeric path stays small.
    #[inline(never)]
    fn concat_values(&mut self, a: Value, b: Value) -> Completion {
        if a.is_string() && b.is_string() {
            // Two strings, the common case (D-139): each cell is looked
            // up once, where the general path below looks up each twice.
            let done = self.s.scope(|n| {
                let nogc = n.nogc();
                let (Some(x), Some(y)) = (string_cell(nogc, a), string_cell(nogc, b)) else {
                    return Ok(None);
                };
                let len = string::len(nogc, x) as usize + string::len(nogc, y) as usize;
                if len > MAX_STRING_UNITS {
                    return Ok(Some(None));
                }
                if len < string::MIN_ROPE as usize {
                    let mut u = string::units(nogc, x);
                    u.extend_from_slice(&string::units(nogc, y));
                    return string::alloc_units(n, &u).map(|g| Some(Some(g)));
                }
                let (x, y) = (n.root(x), n.root(y));
                string::concat(n, x, y).map(|g| Some(Some(g)))
            });
            match done {
                Ok(Some(Some(g))) => {
                    return Ok(Value::string(HeapRef(g.bind(self.s.nogc()).offset())));
                }
                Ok(Some(None)) => return Err(self.string_too_long()),
                // Not a live string cell: the general path decides.
                Ok(None) => {}
                Err(_) => return Err(self.out_of_memory()),
            }
        }
        let text = |v: Value| match self.str_len(v) {
            Some(l) => Some((l as usize, None)),
            None => self.text(v).map(|t| (t.len(), Some(t))),
        };
        let (Some((la, ta)), Some((lb, tb))) = (text(a), text(b)) else {
            // ToString of a symbol is a TypeError (task 1.13c).
            let nogc = self.s.nogc();
            if [a, b]
                .iter()
                .any(|&v| crate::symbol::of_value(nogc, v).is_some())
            {
                return Err(
                    self.throw_error(ErrorType::Type, "cannot convert a symbol to a string")
                );
            }
            return self.fail();
        };
        if la + lb > MAX_STRING_UNITS {
            return Err(self.string_too_long());
        }
        if la + lb < string::MIN_ROPE as usize {
            let (Some(mut x), Some(y)) =
                (ta.or_else(|| self.units(a)), tb.or_else(|| self.units(b)))
            else {
                return self.fail();
            };
            x.extend_from_slice(&y);
            return self.make_string(&x);
        }
        let done = self.s.scope(|n| {
            // Root both strings before allocating either text.
            let mut ra = ta
                .is_none()
                .then(|| n.root(string_cell(n.nogc(), a).expect("a string")));
            let mut rb = tb
                .is_none()
                .then(|| n.root(string_cell(n.nogc(), b).expect("a string")));
            if let Some(t) = ta {
                let g = string::alloc_units(n, &t)?.bind(n.nogc());
                ra = Some(n.root(g));
            }
            if let Some(t) = tb {
                let g = string::alloc_units(n, &t)?.bind(n.nogc());
                rb = Some(n.root(g));
            }
            let (ra, rb) = (ra.expect("rooted"), rb.expect("rooted"));
            string::concat(n, ra, rb)
        });
        match done {
            Ok(g) => Ok(Value::string(HeapRef(g.bind(self.s.nogc()).offset()))),
            Err(_) => Err(self.out_of_memory()),
        }
    }

    /// The atom offset and code units of a global name (a string
    /// constant, so an atom); a throw for anything else.
    fn name_key(&mut self, name: Value) -> Result<(u32, Vec<u16>), Thrown> {
        let nogc = self.s.nogc();
        if let Kind::String(HeapRef(r)) = name.kind() {
            if let Some(k) = nogc.handle::<JsString>(r) {
                if nogc.read_u8(k, 0) == CellKind::String as u8 && string::is_atom(nogc, k) {
                    return Ok((r, string::units(nogc, k)));
                }
            }
        }
        self.fail()
    }

    /// ToPropertyKey for primitives other than symbols; a throw for the
    /// rest (objects need ToPrimitive, 1.13).
    fn key(&mut self, k: Value) -> Result<Key, Thrown> {
        if let Some(i) = k.as_int32() {
            if let Ok(i) = u32::try_from(i) {
                return Ok(Key::Index(i));
            }
        }
        if let Some(d) = k.as_number() {
            if let Some(i) = number::array_index_of_number(d) {
                return Ok(Key::Index(i));
            }
        }
        if matches!(
            k.kind(),
            Kind::Object(_) | Kind::Other(..) | Kind::Uninitialized
        ) {
            if let Some(sym) = crate::symbol::of_value(self.s.nogc(), k) {
                return Ok(Key::Symbol(sym.offset()));
            }
            if matches!(k.kind(), Kind::Object(_)) {
                // ToPropertyKey through ToPrimitive (task 1.13d).
                return Ok(match builtins::convert::to_property_key(self, k)? {
                    builtins::convert::Key::Index(i) => Key::Index(i),
                    builtins::convert::Key::Name(u) => Key::Name(u),
                    builtins::convert::Key::Symbol(s) => Key::Symbol(s),
                });
            }
            return self.fail();
        }
        let Some(units) = self.text(k) else {
            return self.fail();
        };
        Ok(match number::array_index_of_units(&units) {
            Some(i) => Key::Index(i),
            None => Key::Name(units),
        })
    }

    /// A string key looked at once: `Ok` with the offset of an atom that
    /// works as a named key just as it stands ([`string::is_plain_key`]:
    /// every name constant is an atom, and most aren't an array index,
    /// `length` or an unfinished built-in's name, so none of the property
    /// paths' special cases apply), else `Err` with what [`Self::key`]
    /// makes of it. `None` for anything but a live string. Lets `o.name`
    /// skip copying the name and looking its atom up again by hash.
    fn string_key(&self, k: Value) -> Option<Result<u32, Key>> {
        let Kind::String(HeapRef(r)) = k.kind() else {
            return None;
        };
        let nogc = self.s.nogc();
        let s = nogc.handle::<JsString>(r)?;
        if nogc.read_u8(s, 0) != CellKind::String as u8 {
            return None;
        }
        if string::is_plain_key(nogc, s) {
            return Some(Ok(r));
        }
        let units = string::units(nogc, s);
        Some(Err(match number::array_index_of_units(&units) {
            Some(i) => Key::Index(i),
            None => Key::Name(units),
        }))
    }

    /// OrdinarySet of property `atom` (an atom's offset, from
    /// [`Self::string_key`]) of object `o` to `v`: [`Self::put`] without
    /// interning the key.
    fn put_atom(&mut self, o: Value, atom: u32, v: Value) -> Result<SetResult, Thrown> {
        let done = self.s.scope(|n| {
            let nogc = n.nogc();
            let obj = cell_of::<Object>(nogc, o, CellKind::Object).expect("checked by the caller");
            let obj = n.root(obj);
            let Some(v) = rooted(n, v) else {
                return Ok(None);
            };
            let Some(k) = n.nogc().handle::<JsString>(atom) else {
                return Ok(None);
            };
            let k = n.root(k);
            object::set(n, obj, k, v).map(Some)
        });
        match done {
            Ok(Some(r)) => Ok(r),
            // A value no property can hold.
            Ok(None) => self.fail(),
            Err(_) => Err(self.out_of_memory()),
        }
    }

    /// What kind of base `v` is.
    fn base(&self, v: Value) -> Base<'_> {
        let nogc = self.s.nogc();
        match v.kind() {
            Kind::Undefined | Kind::Null => Base::Nullish,
            Kind::Bool(_) | Kind::Int32(_) | Kind::Double(_) => Base::Primitive,
            Kind::String(HeapRef(r)) => match nogc.handle::<JsString>(r) {
                Some(s) if nogc.read_u8(s, 0) == CellKind::String as u8 => {
                    Base::String(s, string::len(nogc, s))
                }
                _ => Base::Other,
            },
            Kind::Object(_) => match cell_of::<Object>(nogc, v, CellKind::Object) {
                Some(o) => Base::Object(o),
                None => Base::Other,
            },
            Kind::Other(..) | Kind::Uninitialized => Base::Other,
        }
    }

    /// The existing atom for `units`, if any (no allocation: a key no
    /// atom exists for is on no object).
    pub(crate) fn find_atom(&self, units: &[u16]) -> Option<Gc<'_, JsString>> {
        let nogc = self.s.nogc();
        self.tables.atoms.get(units).map(|g| g.get(nogc))
    }

    /// \[\[HasProperty\]\] on an ordinary object: own, then up the
    /// prototype chain. An array's `length` is always there.
    fn has(&self, o: Gc<'_, Object>, key: &Key) -> bool {
        let nogc = self.s.nogc();
        match key {
            Key::Index(i) => {
                let mut cur = Some(o.cast::<Object>());
                while let Some(obj) = cur {
                    if elements::get_own(nogc, obj, *i).is_some() {
                        return true;
                    }
                    cur = object::prototype(nogc, obj);
                }
                false
            }
            Key::Name(units) => {
                let length = is_length(units);
                let Some(k) = self.find_atom(units) else {
                    return false;
                };
                let mut cur = Some(o.cast::<Object>());
                while let Some(obj) = cur {
                    if length && elements::is_array(nogc, obj) {
                        return true;
                    }
                    if object::get_own(nogc, obj, k).is_some() {
                        return true;
                    }
                    cur = object::prototype(nogc, obj);
                }
                false
            }
            Key::Symbol(sym) => {
                let Some(k) = nogc.handle::<JsString>(*sym) else {
                    return false;
                };
                let mut cur = Some(o.cast::<Object>());
                while let Some(obj) = cur {
                    if object::get_own(nogc, obj, k).is_some() {
                        return true;
                    }
                    cur = object::prototype(nogc, obj);
                }
                false
            }
        }
    }

    /// Sets (`define` false: OrdinarySet) or defines (CreateDataProperty)
    /// property `key` of object `o` to `v`, interning a named key. Returns
    /// whether the object accepted it.
    fn put(&mut self, o: Value, key: Key, v: Value, define: bool) -> Result<SetResult, Thrown> {
        if let Key::Name(units) = &key {
            if !define
                && is_length(units)
                && cell_of::<Object>(self.s.nogc(), o, CellKind::Object)
                    .is_some_and(|obj| elements::is_array(self.s.nogc(), obj))
            {
                // OrdinarySet of an array's `length`: ArraySetLength
                // (task 1.13f).
                return builtins::set_array_length(self, o, v).map(SetResult::Done);
            }
        }
        let tables = &mut *self.tables;
        let done = self.s.scope(|n| {
            let nogc = n.nogc();
            let obj = cell_of::<Object>(nogc, o, CellKind::Object).expect("checked by the caller");
            let obj = n.root(obj);
            let Some(v) = rooted(n, v) else {
                return Ok(None);
            };
            match key {
                // CreateDataProperty ignores inherited elements (1.13a).
                Key::Index(i) if define => {
                    elements::define_property(n, obj, i, Descriptor::data(v, Attrs::DEFAULT))
                        .map(|ok| Some(SetResult::Done(ok)))
                }
                Key::Index(i) => elements::set(n, obj, i, v).map(|ok| Some(SetResult::Done(ok))),
                Key::Name(units) => {
                    if is_length(&units) && elements::is_array(n.nogc(), obj.get(n.nogc())) {
                        // CreateDataProperty of an array's `length`: not
                        // something the compiler emits.
                        return Ok(None);
                    }
                    let k = string::atom_units(n, tables, &units)?.bind(n.nogc());
                    let k = n.root(k);
                    if define {
                        object::define(n, obj, k, v, Attrs::DEFAULT)
                            .map(|ok| Some(SetResult::Done(ok)))
                    } else {
                        object::set(n, obj, k, v).map(Some)
                    }
                }
                Key::Symbol(sym) => {
                    let Some(k) = n.nogc().handle::<JsString>(sym) else {
                        return Ok(None);
                    };
                    let k = n.root(k);
                    if define {
                        object::define(n, obj, k, v, Attrs::DEFAULT)
                            .map(|ok| Some(SetResult::Done(ok)))
                    } else {
                        object::set(n, obj, k, v).map(Some)
                    }
                }
            }
        });
        match done {
            Ok(Some(r)) => Ok(r),
            // A value no property can hold, or CreateDataProperty of an array's `length`.
            Ok(None) => self.fail(),
            Err(_) => Err(self.out_of_memory()),
        }
    }

    /// The global lexical binding named `units`.
    fn lexical(&self, units: &[u16]) -> Option<Binding> {
        self.globals.names.get(units).copied()
    }

    fn lexical_value(&self, b: Binding) -> Value {
        lexical_get(self.s.nogc(), self.globals, b.slot)
    }

    fn lexical_set(&self, slot: u32, v: Value) {
        let nogc = self.s.nogc();
        store(
            nogc,
            self.globals.lexical.get(nogc),
            ENV_SLOTS + 8 * slot,
            v,
        );
    }

    /// Adds an uninitialized global lexical binding, growing the
    /// environment cell (by copying) when it is full.
    fn lexical_add(&mut self, units: Vec<u16>, constant: bool) -> Result<(), Thrown> {
        let Ok(slot) = u32::try_from(self.globals.names.len()) else {
            return self.fail();
        };
        let nogc = self.s.nogc();
        let cap = (nogc.read_u64(self.globals.lexical.get(nogc), 0) >> 32) as u32;
        if slot >= cap {
            let Some(new_cap) = cap.checked_mul(2).filter(|&c| {
                c.checked_mul(8)
                    .and_then(|b| b.checked_add(ENV_SLOTS))
                    .is_some()
            }) else {
                return self.fail();
            };
            // The old cell stays reachable through its global until the
            // new one replaces it.
            let e = match self.s.alloc::<EnvCell>(ENV_SLOTS + 8 * new_cap) {
                Ok(e) => e.bind(self.s.nogc()),
                Err(_) => return Err(self.out_of_memory()),
            };
            let nogc = self.s.nogc();
            init_env(nogc, e, new_cap, None);
            let old = self.globals.lexical.get(nogc);
            for i in 0..cap {
                let v = Value::from_bits_checked(nogc.read_u64(old, ENV_SLOTS + 8 * i))
                    .unwrap_or(Value::UNINITIALIZED);
                store(nogc, e, ENV_SLOTS + 8 * i, v);
            }
            self.globals.lexical.set(nogc, e);
        }
        self.lexical_set(slot, Value::UNINITIALIZED);
        self.globals.names.insert(units, Binding { slot, constant });
        Ok(())
    }

    /// The setter OrdinarySet would call for `key` on primitive `obj`
    /// (a string, number or boolean): found on its prototype chain, not
    /// shadowed by an own string index or `length`.
    fn primitive_setter(&self, obj: Value, key: &Key) -> Option<Value> {
        let nogc = self.s.nogc();
        let p = self.intrinsics.primitives.as_ref()?;
        let proto = match self.base(obj) {
            Base::String(_, len) => {
                let own = match key {
                    Key::Index(i) => *i < len,
                    Key::Name(units) => is_length(units),
                    Key::Symbol(_) => false,
                };
                if own {
                    return None;
                }
                &p.string_prototype
            }
            _ => match obj.kind() {
                Kind::Bool(_) => &p.boolean_prototype,
                _ => &p.number_prototype,
            },
        };
        let k = match key {
            Key::Index(i) => {
                // Elements hold no accessors yet (D-071).
                let _ = i;
                return None;
            }
            Key::Name(units) => self.find_atom(units)?,
            Key::Symbol(sym) => nogc.handle::<JsString>(*sym)?,
        };
        let mut cur = Some(proto.get(nogc));
        while let Some(o) = cur {
            match object::get_own(nogc, o, k) {
                Some((PropertyValue::Accessor { set, .. }, _)) if !set.is_undefined() => {
                    return Some(set)
                }
                Some(_) => return None,
                None => cur = object::prototype(nogc, o),
            }
        }
        None
    }

    /// The global object as a value.
    pub(crate) fn global_value(&self) -> Value {
        Value::object(HeapRef(self.globals.object.get(self.s.nogc()).offset()))
    }

    /// The property global name `key` (an atom offset), found on no
    /// lexical binding, resolves to: the first one on the global object
    /// or its prototype chain (HasBinding of the global object record is
    /// HasProperty, ECMA-262 §9.1.1.2.1; GetBindingValue and
    /// SetMutableBinding then reach the same property through Get and
    /// Set), or `None` if the name is unresolvable. One found on
    /// Object.prototype or beyond fails cleanly where the built-ins will
    /// have a different one, as in [`builtins::props::get`]; a name found
    /// nowhere is unresolvable even if a built-in still to come would
    /// have it (as before: a missing global stays a `ReferenceError`).
    fn global_lookup(&mut self, key: u32) -> Result<Option<PropertyValue>, Thrown> {
        let g = self.global_value();
        let k = builtins::props::PropKey::Name(key);
        let op = Value::object(HeapRef(
            self.intrinsics.object_prototype.get(self.s.nogc()).offset(),
        ));
        let mut cur = g;
        let mut past_op = false;
        while !cur.is_null() {
            past_op |= cur == op;
            if let Some((p, _)) = builtins::props::get_own_property(self, cur, k) {
                if past_op && builtins::props::unfinished(self, g, k) {
                    return self.fail();
                }
                return Ok(Some(p));
            }
            cur = builtins::props::prototype_value(self, cur);
        }
        Ok(None)
    }

    /// The global object's own property `key` (an atom offset).
    fn global_own(&self, key: u32) -> Option<(PropertyValue, Attrs)> {
        let nogc = self.s.nogc();
        object::get_own(nogc, self.globals.object.get(nogc), nogc.handle(key)?)
    }

    /// Sets (`attrs` `None`: OrdinarySet) or defines the global object's
    /// property `key` (an atom offset) to `v`.
    fn global_put(&mut self, key: u32, v: Value, attrs: Option<Attrs>) -> Result<(), Thrown> {
        self.global_put_strict(key, v, attrs, None)
    }

    /// [`Interp::global_put`]; for an assignment (`attrs` `None`),
    /// `strict` says what a refusal does: a `TypeError` in strict code,
    /// nothing in sloppy code (`undefined = 1`, task 1.13d). `None` keeps
    /// the old clean failure. A setter is a clean failure here (see
    /// [`Interp::global_put_or_setter`]).
    fn global_put_strict(
        &mut self,
        key: u32,
        v: Value,
        attrs: Option<Attrs>,
        strict: Option<bool>,
    ) -> Result<(), Thrown> {
        match self.global_put_or_setter(key, v, attrs, strict)? {
            None => Ok(()),
            Some(_) => self.fail(),
        }
    }

    /// [`Interp::global_put_strict`], except that for an assignment
    /// (`strict` given) a setter (own or inherited) is handed back for
    /// the caller to call, with the global object as `this`.
    fn global_put_or_setter(
        &mut self,
        key: u32,
        v: Value,
        attrs: Option<Attrs>,
        strict: Option<bool>,
    ) -> Result<Option<Value>, Thrown> {
        let object = &self.globals.object;
        let done = self.s.scope(|n| {
            let nogc = n.nogc();
            let o = n.root(object.get(nogc));
            let k = n.root(nogc.handle::<JsString>(key).expect("names are live atoms"));
            let Some(v) = rooted(n, v) else {
                return Ok(None);
            };
            match attrs {
                None => object::set(n, o, k, v).map(Some),
                Some(a) => object::define(n, o, k, v, a).map(|ok| Some(SetResult::Done(ok))),
            }
        });
        let done = match done {
            Ok(Some(SetResult::Setter(f))) if strict.is_some() => return Ok(Some(f)),
            Ok(Some(SetResult::Done(ok))) => Ok(Some(ok)),
            Ok(_) => Ok(None),
            Err(e) => Err(e),
        };
        match (done, strict) {
            (Ok(Some(true)), _) => Ok(None),
            // A non-writable global (NaN, Infinity, undefined since 1.13d).
            (Ok(Some(false)), Some(false)) => Ok(None),
            (Ok(Some(false)), Some(true)) => Err(self.error(ErrorKind::PropertyRefused)),
            // Refused, a setter, or a value no property can hold.
            (Ok(_), _) => self.fail(),
            (Err(_), _) => Err(self.out_of_memory()),
        }
    }

    /// The environment `depth` levels out and slot `slot`, if in range.
    fn env_cell(&self, slot: EnvSlot) -> Option<(Gc<'_, EnvCell>, u32)> {
        let nogc = self.s.nogc();
        let mut e = cell_of::<EnvCell>(nogc, self.env(), CellKind::Env)?;
        for _ in 0..slot.depth {
            e = nogc.read_ref(e, ENV_PARENT)?;
        }
        let count = (nogc.read_u64(e, 0) >> 32) as u32;
        (slot.slot < count).then_some((e, ENV_SLOTS + 8 * slot.slot))
    }

    /// Allocates an environment of `count` slots with `parent` (read after
    /// the allocation, so it must be rooted: the frame's environment),
    /// filled by `fill`.
    fn new_env(&mut self, count: u32, fill: impl Fn(NoGc<'_>, u32) -> Value) -> Result<(), Thrown> {
        if count > MAX_ENV_SLOTS {
            return self.fail();
        }
        let e = match self.s.alloc::<EnvCell>(ENV_SLOTS + 8 * count) {
            Ok(e) => e.bind(self.s.nogc()),
            Err(_) => return Err(self.out_of_memory()),
        };
        let nogc = self.s.nogc();
        let parent = cell_of::<EnvCell>(nogc, self.env(), CellKind::Env);
        nogc.write_u64(e, 0, CellKind::Env as u64 | (u64::from(count) << 32));
        nogc.write_ref(e, ENV_PARENT, parent);
        for i in 0..count {
            store(nogc, e, ENV_SLOTS + 8 * i, fill(nogc, i));
        }
        self.set_slot(ENV, Value::object(HeapRef(e.offset())).to_bits());
        Ok(())
    }

    /// Runs `callee` as the entry frame until it returns or throws.
    fn run(&mut self, callee: Value, this: Value, args: &[Value]) -> Outcome {
        let top = self.stack.top.get();
        // The entry frame: callee, this and arguments are written before
        // anything can collect.
        match self.push_frame(top, callee, this, args, NO_CALLER, 0, 0) {
            Ok(()) => {}
            Err(Thrown) => return self.uncaught(),
        }
        match self.run_loop(0) {
            Ok(v) => Outcome::Returned(v),
            Err(Thrown) => self.uncaught(),
        }
    }

    /// Runs the current frame, an entry frame (no caller), from `pc`
    /// until it returns (`Ok`) or throws out of it (`Err`, the exception
    /// pending). A generator that suspends returns from its frame.
    fn run_loop(&mut self, start: usize) -> Completion {
        let mut pc = start;
        // The running function's code; replaced whenever the frame changes.
        let mut code = self.code();
        loop {
            let (flow, len) = step(self, &code, pc);
            let flow = match flow {
                Flow::Call => {
                    // Calls read their operands again (one decode per call,
                    // none per other instruction).
                    let (insn, _) = decode(&code, pc).expect("verified bytecode decodes");
                    let site = CallSite::of(&insn).expect("only calls return Flow::Call");
                    match self.call(site, pc) {
                        Ok(Called::Frame) => {
                            pc = 0;
                            code = self.code();
                            continue;
                        }
                        // A host function ran without a frame: a tail call
                        // returns its result from this frame.
                        Ok(Called::Native(v)) if site.tail => Flow::Return(v),
                        Ok(Called::Native(v)) => {
                            self.set(site.dst, v);
                            Flow::Next
                        }
                        Err(Thrown) => Flow::Throw,
                    }
                }
                Flow::Accessor => {
                    let (insn, _) = decode(&code, pc).expect("verified bytecode decodes");
                    let dst = accessor_dst(&insn);
                    match self.call_accessor(dst, pc) {
                        Ok(Called::Frame) => {
                            pc = 0;
                            code = self.code();
                            continue;
                        }
                        Ok(Called::Native(v)) => {
                            if let Some(d) = dst {
                                self.set(d, v);
                            }
                            Flow::Next
                        }
                        Err(Thrown) => Flow::Throw,
                    }
                }
                // A generator suspends (task 1.12f, D-097): its frame is
                // saved and it returns the generator or the iterator
                // result.
                Flow::Suspend => match self.suspend(&code, pc) {
                    Ok(v) => Flow::Return(v),
                    Err(Thrown) => Flow::Throw,
                },
                flow => flow,
            };
            match flow {
                Flow::Next => pc += len,
                Flow::Jump(l) => {
                    pc = usize::try_from(pc as i64 + i64::from(l.0)).expect("verified jump")
                }
                Flow::Return(mut v) => {
                    let caller = self.slot(CALLER_FP);
                    let info = self.slot(RETURN_INFO);
                    if info & CONSTRUCT != 0
                        && !matches!(v.kind(), Kind::Object(_))
                        && self.template().class_kind == ClassKind::Derived
                    {
                        // A derived constructor's result (task 1.12e).
                        match self.derived_result(v) {
                            Ok(this) => v = this,
                            // Thrown by [[Construct]], outside the
                            // constructor's own handlers: out of the entry
                            // frame, or at the caller's call.
                            Err(Thrown) if caller == NO_CALLER => return Err(Thrown),
                            Err(Thrown) => {
                                let call_pc = self.slot(CALL_PC) as usize;
                                self.pop_frame();
                                match self.unwind(call_pc) {
                                    Some(target) => {
                                        pc = target;
                                        code = self.code();
                                    }
                                    None => return Err(Thrown),
                                }
                                continue;
                            }
                        }
                    }
                    if caller == NO_CALLER {
                        return Ok(v);
                    }
                    let call_pc = self.slot(CALL_PC) as usize;
                    // A constructor's non-object result: the new object,
                    // already in the destination register.
                    let keep = info & CONSTRUCT != 0 && !matches!(v.kind(), Kind::Object(_));
                    self.fp = caller as u32;
                    self.tmpl = self
                        .template_of(Value::from_bits_checked(self.slot(CALLEE)).expect("callee"))
                        .expect("a caller frame runs a function");
                    self.stack.top.set(self.frame_end());
                    code = self.code();
                    let (_, call_len) = decode(&code, call_pc).expect("verified call");
                    pc = call_pc + call_len;
                    if info & DISCARD == 0 && !keep {
                        self.set(Reg(info as u32), v);
                    }
                }
                Flow::Throw => match self.unwind(pc) {
                    Some(target) => {
                        pc = target;
                        code = self.code();
                    }
                    None => return Err(Thrown),
                },
                Flow::Call | Flow::Accessor | Flow::Suspend => unreachable!("handled above"),
            }
        }
    }

    /// Calls `callee` with `this` and `args` from a built-in (task 1.14,
    /// D-111): a closure runs in a new entry frame above everything on
    /// the frame stack (temporaries included) until it returns or
    /// throws; a built-in or host function runs directly. Anything else
    /// is a `TypeError`. Values the caller needs afterwards must be kept
    /// reachable (in temporaries, [`Interp::push_temp`]): the callee can
    /// allocate.
    pub(crate) fn call_value(&mut self, callee: Value, this: Value, args: &[Value]) -> Completion {
        if self.template_of(callee).is_some() {
            return self.enter_frame(callee, this, args, false);
        }
        // `call`, `apply` and bound functions first, as in the call path
        // (task 1.13b). Nothing in between runs script code or allocates,
        // and the values it adds are reachable from `callee` and `args`.
        let original = callee;
        let (callee, this, args) = builtins::unwrap_call(self, callee, this, args.to_vec())?;
        let args = &args[..];
        if self.template_of(callee).is_some() {
            return self.enter_frame(callee, this, args, false);
        }
        let unwrapped = callee != original;
        // A built-in can call a built-in that calls back (a `toString`
        // that is `toLocaleString`): counted like a frame.
        if self.depth >= MAX_NATIVE_DEPTH {
            return Err(self.error(ErrorKind::StackOverflow));
        }
        self.depth += 1;
        let called = if unwrapped {
            self.call_host_kept(callee, this, args)
        } else {
            self.call_host(callee, this, args)
        };
        self.depth -= 1;
        match called? {
            Called::Native(v) => Ok(v),
            Called::Frame => unreachable!("host calls run without a frame"),
        }
    }

    /// IsConstructor(`v`) (ECMA-262 §7.2.4): an ordinary function made
    /// as a constructor, or a built-in constructor.
    pub(crate) fn is_constructor(&self, v: Value) -> bool {
        // A bound function is one if its target is (§10.4.1.3 step 5).
        let v = builtins::bound_target(self, v);
        match self.template_of(v) {
            Some(t) => self.templates[t as usize].constructor,
            None => builtin_of(self.s.nogc(), v).is_some_and(|b| b.is_constructor()),
        }
    }

    /// Construct(`callee`, `args`) from a built-in (§7.3.15), with
    /// `new.target` = `callee` (task 1.13f): `callee` must be a
    /// constructor ([`Interp::is_constructor`]). Like
    /// [`Interp::call_value`], values needed afterwards must be kept
    /// reachable.
    /// The caller must keep `callee` itself reachable too: the arguments
    /// a bound function adds are rooted only through it.
    pub(crate) fn construct_value(&mut self, callee: Value, args: &[Value]) -> Completion {
        // A bound function constructs its target (task 1.13b).
        let (callee, args) = builtins::unwrap_construct(self, callee, args.to_vec())?;
        let args = &args[..];
        if let Some(t) = self.template_of(callee) {
            if !self.templates[t as usize].constructor {
                return Err(self.error(ErrorKind::NotAConstructor));
            }
            return self.enter_frame(callee, Value::UNDEFINED, args, true);
        }
        let Some(b) = builtin_of(self.s.nogc(), callee).filter(|b| b.is_constructor()) else {
            return Err(self.error(ErrorKind::NotAConstructor));
        };
        if self.depth >= MAX_NATIVE_DEPTH {
            return Err(self.error(ErrorKind::StackOverflow));
        }
        if let Flow::Throw = self.check_interrupt() {
            return Err(Thrown);
        }
        self.depth += 1;
        let r = builtins::call(self, b, callee, Value::UNDEFINED, args, callee);
        self.depth -= 1;
        r
    }

    /// Runs closure `callee` in a new entry frame at the top of the frame
    /// stack; `construct` makes a new object from it for `this` first.
    fn enter_frame(
        &mut self,
        callee: Value,
        this: Value,
        args: &[Value],
        construct: bool,
    ) -> Completion {
        let t = self.template_of(callee).expect("a closure");
        let kind = self.templates[t as usize].class_kind;
        if !construct && kind != ClassKind::None {
            return Err(self.error(ErrorKind::ClassConstructorCall));
        }
        let (fp, tmpl, top) = (self.fp, self.tmpl, self.stack.top.get());
        if self.depth >= MAX_NATIVE_DEPTH || !self.fits(top, t, args.len() as u32) {
            return Err(self.error(ErrorKind::StackOverflow));
        }
        if let Flow::Throw = self.check_interrupt() {
            return Err(Thrown);
        }
        let this = if construct && kind == ClassKind::Derived {
            // Unbound until `super()`; the dispatch loop checks the result
            // (task 1.12e).
            Value::UNINITIALIZED
        } else if construct {
            // Kept in a temporary while the frame is written.
            let o = self.create_from_constructor(callee)?;
            self.push_temp(o)?;
            o
        } else {
            this
        };
        let frame = self.stack.top.get();
        self.depth += 1;
        let info = if construct { CONSTRUCT } else { 0 };
        let result = match self.push_frame(frame, callee, this, args, NO_CALLER, 0, info) {
            Ok(()) => {
                if construct {
                    self.stack.put(self.fp + NEW_TARGET, callee.to_bits());
                }
                self.run_loop(0)
            }
            Err(Thrown) => Err(Thrown),
        };
        self.depth -= 1;
        self.fp = fp;
        self.tmpl = tmpl;
        self.stack.top.set(top);
        match result {
            // A constructor's non-object result: the new object.
            Ok(v) if construct && !matches!(v.kind(), Kind::Object(_)) => Ok(this),
            r => r,
        }
    }

    /// Pushes `v` on the frame stack above everything else, where the
    /// collector sees it, until [`Interp::pop_temps`]; its index.
    pub(crate) fn push_temp(&mut self, v: Value) -> Result<u32, Thrown> {
        let top = self.stack.top.get();
        if u64::from(top) + u64::from(RESERVE) >= u64::from(self.stack.capacity()) {
            return Err(self.error(ErrorKind::StackOverflow));
        }
        self.stack.put(top, v.to_bits());
        self.stack.top.set(top + 1);
        Ok(top)
    }

    /// Temporary `i`'s value.
    pub(crate) fn temp(&self, i: u32) -> Value {
        Value::from_bits_checked(self.stack.get(i)).unwrap_or(Value::UNDEFINED)
    }

    /// The frame stack's top, to give to [`Interp::pop_temps`].
    pub(crate) fn temps_mark(&self) -> u32 {
        self.stack.top.get()
    }

    /// Drops the temporaries pushed since `mark`.
    pub(crate) fn pop_temps(&mut self, mark: u32) {
        debug_assert!(mark <= self.stack.top.get());
        self.stack.top.set(mark);
    }

    /// The pending exception, taken (for a built-in that catches it), or
    /// `None` if it can't be caught (termination, out of memory).
    pub(crate) fn take_exception(&mut self) -> Option<Value> {
        if self.terminating || self.oom {
            return None;
        }
        let v = Value::from_bits_checked(self.stack.get(0)).unwrap_or(Value::UNDEFINED);
        self.stack.put(0, Value::UNDEFINED.to_bits());
        self.last_error = None;
        Some(v)
    }

    /// Throws `v` from a built-in.
    pub(crate) fn throw_value(&mut self, v: Value) -> Thrown {
        self.last_error = None;
        self.stack.put(0, v.to_bits());
        Thrown
    }

    pub(crate) fn uncaught(&mut self) -> Outcome {
        if self.oom {
            Outcome::OutOfMemory
        } else if self.terminating {
            Outcome::Terminated
        } else {
            let v = Value::from_bits_checked(self.stack.get(0)).unwrap_or(Value::UNDEFINED);
            self.stack.put(0, Value::UNDEFINED.to_bits());
            Outcome::Threw(v, self.last_error)
        }
    }

    /// Finds the handler for the pending exception, popping frames: the
    /// pc to continue at, or `None` if it leaves the entry frame.
    fn unwind(&mut self, mut pc: usize) -> Option<usize> {
        loop {
            if !self.terminating {
                let h = self
                    .template()
                    .handlers
                    .iter()
                    .find(|h| (h.start as usize..h.end as usize).contains(&pc))
                    .copied();
                if let Some(h) = h {
                    let v = Value::from_bits_checked(self.stack.get(0)).unwrap_or(Value::UNDEFINED);
                    self.stack.put(0, Value::UNDEFINED.to_bits());
                    self.set(h.exception, v);
                    return Some(h.target as usize);
                }
            }
            let caller = self.slot(CALLER_FP);
            if caller == NO_CALLER {
                return None;
            }
            pc = self.slot(CALL_PC) as usize;
            self.fp = caller as u32;
            self.tmpl = self
                .template_of(Value::from_bits_checked(self.slot(CALLEE)).expect("callee"))
                .expect("a caller frame runs a function");
            self.stack.top.set(self.frame_end());
        }
    }

    /// Performs a call from the instruction at `pc`: on success the new
    /// frame is current and runs from pc 0.
    fn call(&mut self, site: CallSite, pc: usize) -> Result<Called, Thrown> {
        if site.construct {
            return self.construct(site, pc);
        }
        let callee = self.reg(site.callee);
        let this = self.reg(site.this);
        let info = u64::from(site.dst.0);
        let Some(word) = self.closure_word(callee) else {
            // Bytecode functions first: host calls are the rare case.
            // Not callable before the arguments: a spread call's may be
            // billions of holes.
            if function_word(self.s.nogc(), callee).is_none() {
                return Err(self.error(ErrorKind::NotCallable));
            }
            let args = self.call_args(&site)?;
            return self.call_other(callee, this, args, site.tail, info, pc);
        };
        // A few arguments are copied to the Rust stack, not a new `Vec`:
        // one allocation less per call. They must be copied either way,
        // since a tail call's frame overwrites its caller's registers.
        let argc = site.argc.0 as usize;
        if !site.spread && argc <= INLINE_ARGS {
            let mut buf = [Value::UNDEFINED; INLINE_ARGS];
            for (i, a) in buf[..argc].iter_mut().enumerate() {
                *a = self.reg(Reg(site.args.0 + i as u32));
            }
            return self.enter(word, callee, this, &buf[..argc], site.tail, info, pc);
        }
        let args = self.call_args(&site)?;
        self.enter(word, callee, this, &args, site.tail, info, pc)
    }

    /// The interrupt check (`OpCtx::check_interrupt`) for code outside the dispatch loop.
    pub(crate) fn poll_interrupt(&mut self) -> Result<(), Thrown> {
        match self.check_interrupt() {
            Flow::Throw => Err(Thrown),
            _ => Ok(()),
        }
    }

    /// Calls `callee`, which isn't a closure: `Function.prototype.call`,
    /// `apply` and bound functions are applied first (task 1.13b, D-090),
    /// so a closure they lead to gets a frame like a direct call; anything
    /// else goes to [`Self::call_host`].
    fn call_other(
        &mut self,
        callee: Value,
        this: Value,
        args: Vec<Value>,
        tail: bool,
        info: u64,
        pc: usize,
    ) -> Result<Called, Thrown> {
        // Fast path: a callee that isn't a bound function, `call` or
        // `apply` needs no unwrapping (one header read).
        if let Some((flags, word)) = function_word(self.s.nogc(), callee) {
            let plain = flags & object::BOUND == 0
                && !(flags & object::HOST != 0
                    && word & builtins::BUILTIN_TAG != 0
                    && matches!(
                        Builtin::from_index(word as u32),
                        Some(Builtin::FunctionCall | Builtin::FunctionApply)
                    ));
            if plain {
                return self.call_host(callee, this, &args);
            }
        }
        let original = callee;
        let (callee, this, args) = builtins::unwrap_call(self, callee, this, args)?;
        match self.closure_word(callee) {
            Some(word) => self.enter(word, callee, this, &args, tail, info, pc),
            None if callee == original => self.call_host(callee, this, &args),
            None => self.call_host_kept(callee, this, &args),
        }
    }

    /// [`Self::call_host`] with the callee, `this` and the arguments kept
    /// in temporaries while it runs: after `call`, `apply` or a bound
    /// function they may be reachable only through an argument list or
    /// a bound function that script code the callee runs can drop
    /// (D-081).
    fn call_host_kept(
        &mut self,
        callee: Value,
        this: Value,
        args: &[Value],
    ) -> Result<Called, Thrown> {
        let mark = self.temps_mark();
        for &v in [callee, this].iter().chain(args) {
            if crate::value_ref(v.to_bits()).is_some() {
                if let Err(e) = self.push_temp(v) {
                    self.pop_temps(mark);
                    return Err(e);
                }
            }
        }
        let r = self.call_host(callee, this, args);
        self.pop_temps(mark);
        r
    }

    /// Pushes the frame for closure `callee` (internal word `word`, from
    /// [`Self::closure_word`]) called from the instruction at `pc`,
    /// replacing the current frame for a tail call; `info` is the return
    /// info of a call that isn't a tail call.
    #[allow(clippy::too_many_arguments)]
    fn enter(
        &mut self,
        word: u64,
        callee: Value,
        this: Value,
        args: &[Value],
        tail: bool,
        info: u64,
        pc: usize,
    ) -> Result<Called, Thrown> {
        let t = word as u32;
        let argc = u32::try_from(args.len()).unwrap_or(u32::MAX);
        if self.templates[t as usize].class_kind != ClassKind::None {
            return Err(self.error(ErrorKind::ClassConstructorCall));
        }
        // Stack overflow before the interrupt check, as in the toy
        // context (`push_frame` checks again with the exact frame).
        let start = if tail { self.fp } else { self.frame_end() };
        if !self.fits(start, t, argc) {
            return Err(self.error(ErrorKind::StackOverflow));
        }
        if let Flow::Throw = self.check_interrupt() {
            return Err(Thrown);
        }
        if tail {
            // Keep this frame's link to its caller (ARCHITECTURE.md §3.4).
            let (caller, call_pc, info) = (
                self.slot(CALLER_FP),
                self.slot(CALL_PC),
                self.slot(RETURN_INFO),
            );
            let fp = self.fp;
            self.write_frame(fp, word, callee, this, args, caller, call_pc, info)?;
        } else {
            let top = self.frame_end();
            let caller = u64::from(self.fp);
            self.write_frame(top, word, callee, this, args, caller, pc as u64, info)?;
        }
        Ok(Called::Frame)
    }

    /// `new callee(args)` for an ordinary function (\[\[Construct\]\],
    /// ECMA-262 §10.2.2): OrdinaryCreateFromConstructor, then a frame with
    /// the new object as `this` and `new.target` = `callee`. The object
    /// also goes to `site.dst` (a temporary only `Construct` writes) so it
    /// stays reachable, and is the result unless the constructor returns
    /// an object.
    fn construct(&mut self, site: CallSite, pc: usize) -> Result<Called, Thrown> {
        // The arguments before `dst` is written: bytecode the compiler
        // didn't make may put `dst` among them (review of 1.10b). Not a
        // constructor before the arguments: a spread call's may be
        // billions of holes.
        let callee = self.reg(site.callee);
        if !self.is_constructor(callee) {
            return Err(self.error(ErrorKind::NotAConstructor));
        }
        let args = if site.forward {
            self.frame_args()
        } else {
            self.call_args(&site)?
        };
        // A bound function constructs its target, with its bound arguments
        // first (task 1.13b).
        let (callee, args) = builtins::unwrap_construct(self, callee, args)?;
        // `new.target` is the callee (a bound function's target), except
        // that `super(...)` passes on the running constructor's (task
        // 1.12e, D-106).
        let new_target = if site.super_call {
            self.new_target()
        } else {
            callee
        };
        let t = match self.template_of(callee) {
            Some(t) if self.templates[t as usize].constructor => t,
            None => match builtin_of(self.s.nogc(), callee) {
                Some(b) if b.is_constructor() => {
                    // A built-in constructor runs without a frame.
                    if let Flow::Throw = self.check_interrupt() {
                        return Err(Thrown);
                    }
                    return builtins::call(self, b, callee, Value::UNDEFINED, &args, new_target)
                        .map(Called::Native);
                }
                // Host functions, non-constructor built-ins and
                // non-functions.
                _ => return Err(self.error(ErrorKind::NotAConstructor)),
            },
            // Arrows and methods.
            _ => return Err(self.error(ErrorKind::NotAConstructor)),
        };
        let top = self.frame_end();
        let argc = u32::try_from(args.len()).unwrap_or(u32::MAX);
        if !self.fits(top, t, argc) {
            return Err(self.error(ErrorKind::StackOverflow));
        }
        if let Flow::Throw = self.check_interrupt() {
            return Err(Thrown);
        }
        // A derived constructor starts with `this` unbound (the TDZ
        // marker); its result is checked on return, so `dst` needs no
        // object (task 1.12e).
        let this = if self.templates[t as usize].class_kind == ClassKind::Derived {
            self.set(site.dst, Value::UNDEFINED);
            Value::UNINITIALIZED
        } else {
            if !matches!(new_target.kind(), Kind::Object(_)) {
                return self.fail();
            }
            let this = self.create_from_constructor(new_target)?;
            self.set(site.dst, this);
            this
        };
        let info = u64::from(site.dst.0) | CONSTRUCT;
        self.push_frame(
            top,
            callee,
            this,
            &args,
            u64::from(self.fp),
            pc as u64,
            info,
        )?;
        self.stack.put(self.fp + NEW_TARGET, new_target.to_bits());
        Ok(Called::Frame)
    }

    /// OrdinaryCreateFromConstructor(`f`, "%Object.prototype%"): a new
    /// ordinary object whose prototype is `f.prototype` if that is an
    /// object, else `Object.prototype`. A closure's `prototype` is a
    /// non-configurable data property, so no getter can run here (and a
    /// `new.target` from `super()` is a class constructor).
    fn create_from_constructor(&mut self, f: Value) -> Completion {
        let fallback = self.intrinsics.object_prototype.get(self.s.nogc()).offset();
        self.create_from_constructor_or(f, fallback, 0, 0)
    }

    /// OrdinaryCreateFromConstructor(`f`, the object at `fallback`), with
    /// `inline` inline slots, made by [`object::new_function_object`]
    /// with `class` if that isn't 0.
    fn create_from_constructor_or(
        &mut self,
        f: Value,
        fallback: u32,
        class: u64,
        inline: u32,
    ) -> Completion {
        let nogc = self.s.nogc();
        let o = cell_of::<Object>(nogc, f, CellKind::Object).expect("a closure");
        let key = self.intrinsics.prototype.get(nogc);
        let proto = match object::get_own(nogc, o, key) {
            Some((PropertyValue::Data(v), _)) => {
                cell_of::<Object>(nogc, v, CellKind::Object).map(|p| p.offset())
            }
            _ => None,
        };
        let proto = proto.unwrap_or(fallback);
        let tables = &mut *self.tables;
        let made = self.s.scope(|n| {
            let p = n.nogc().handle::<Object>(proto).expect("a live prototype");
            let p = n.root(p);
            if class == 0 {
                object::new_object(n, tables, Some(p), object::DEFAULT_INLINE)
                    .map(|o| o.bind(n.nogc()).offset())
            } else {
                object::new_function_object(n, tables, p, inline, class)
                    .map(|o| o.bind(n.nogc()).offset())
            }
        });
        match made {
            Ok(o) => Ok(Value::object(HeapRef(o))),
            Err(_) => Err(self.out_of_memory()),
        }
    }

    /// The arguments of `site`. A spread call's come from its array, which
    /// only the compiler's temporary holds (no script code can change it),
    /// so they stay rooted through it like register arguments.
    #[inline]
    fn call_args(&mut self, site: &CallSite) -> Result<Vec<Value>, Thrown> {
        if site.spread {
            return self.spread_args(site);
        }
        Ok((0..site.argc.0)
            .map(|i| self.reg(Reg(site.args.0 + i)))
            .collect())
    }

    /// The most arguments any call can pass: what the frame stack holds.
    pub(crate) fn max_args(&self) -> u32 {
        self.stack.capacity()
    }

    /// The arguments past the declared parameters (a rest parameter's).
    pub(crate) fn extra_args(&self) -> Vec<Value> {
        let t = self.template();
        let first = HEADER + t.limits.registers;
        let extra = (self.slot(ARGC) as u32).saturating_sub(t.params);
        (0..extra)
            .map(|i| Value::from_bits_checked(self.slot(first + i)).unwrap_or(Value::UNINITIALIZED))
            .collect()
    }

    /// Whether a frame for template `t` with `argc` arguments fits at `fp`.
    fn fits(&self, fp: u32, t: u32, argc: u32) -> bool {
        let template = &self.templates[t as usize];
        let extra = argc.saturating_sub(template.params);
        let end = u64::from(fp)
            + u64::from(HEADER + template.limits.registers)
            + u64::from(extra)
            + u64::from(RESERVE);
        end <= u64::from(self.stack.capacity())
    }

    /// Makes the pending getter or setter call from the property op at
    /// `pc`: like a call from that instruction, with the result going to
    /// `dst` (a getter) or dropped (`None`, a setter).
    fn call_accessor(&mut self, dst: Option<Reg>, pc: usize) -> Result<Called, Thrown> {
        let p = self
            .pending
            .take()
            .expect("Flow::Accessor leaves a pending call");
        let args: &[Value] = match &p.arg {
            Some(v) => std::slice::from_ref(v),
            None => &[],
        };
        let info = dst.map_or(DISCARD, |d| u64::from(d.0));
        match self.closure_word(p.callee) {
            Some(word) => self.enter(word, p.callee, p.this, args, false, info, pc),
            // Only functions are stored as getters and setters, so
            // NotCallable can't happen yet; Object.defineProperty (1.13)
            // checks too. A bound function getter unwraps like a call.
            None => self.call_other(p.callee, p.this, args.to_vec(), false, info, pc),
        }
    }

    /// Writes a frame at `fp` for closure `callee` and makes it
    /// current; a `RangeError` (in the current frame) if it doesn't fit.
    #[allow(clippy::too_many_arguments)]
    fn push_frame(
        &mut self,
        fp: u32,
        callee: Value,
        this: Value,
        args: &[Value],
        caller: u64,
        call_pc: u64,
        info: u64,
    ) -> Result<(), Thrown> {
        let word = self.closure_word(callee).expect("checked by the caller");
        self.write_frame(fp, word, callee, this, args, caller, call_pc, info)
    }

    /// [`Self::push_frame`] with closure `callee`'s internal word already
    /// read ([`Self::closure_word`]).
    #[allow(clippy::too_many_arguments)]
    fn write_frame(
        &mut self,
        fp: u32,
        word: u64,
        callee: Value,
        this: Value,
        args: &[Value],
        caller: u64,
        call_pc: u64,
        info: u64,
    ) -> Result<(), Thrown> {
        debug_assert_eq!(self.closure_word(callee), Some(word), "callee's own word");
        let t = word as u32;
        let env = match (word >> 32) as u32 {
            0 => Value::UNDEFINED,
            e => Value::object(HeapRef(e)),
        };
        let template = &self.templates[t as usize];
        let (regs, params) = (template.limits.registers, template.params);
        let argc = u32::try_from(args.len()).unwrap_or(u32::MAX);
        let extra = argc.saturating_sub(params);
        if !self.fits(fp, t, argc) {
            return Err(self.error(ErrorKind::StackOverflow));
        }
        let st = self.stack;
        st.put(fp + CALLEE, callee.to_bits());
        st.put(fp + THIS, this.to_bits());
        st.put(fp + NEW_TARGET, Value::UNDEFINED.to_bits());
        st.put(fp + ENV, env.to_bits());
        st.put(fp + CALLER_FP, caller);
        st.put(fp + CALL_PC, call_pc);
        st.put(fp + RETURN_INFO, info);
        st.put(fp + ARGC, u64::from(argc));
        let base = fp + HEADER;
        for r in 0..regs {
            let v = if r < params {
                args.get(r as usize).copied().unwrap_or(Value::UNDEFINED)
            } else {
                Value::UNDEFINED
            };
            st.put(base + r, v.to_bits());
        }
        for (i, a) in args.iter().skip(params as usize).enumerate() {
            st.put(base + regs + i as u32, a.to_bits());
        }
        self.fp = fp;
        self.tmpl = t;
        st.top.set(base + regs + extra);
        Ok(())
    }
}

impl OpCtx for Interp<'_, '_> {
    #[inline]
    fn reg(&self, r: Reg) -> Value {
        // Registers always hold valid values (verified code writes only
        // values; frames start filled).
        Value::from_bits_checked(self.slot(HEADER + r.0)).unwrap_or(Value::UNINITIALIZED)
    }
    #[inline]
    fn set(&mut self, r: Reg, v: Value) {
        self.set_slot(HEADER + r.0, v.to_bits());
    }
    fn constant(&self, c: Const) -> Value {
        self.template().constants[c.0 as usize]
    }
    fn note(&mut self, ic: Ic, fb: Feedback) {
        let slot = &mut self.templates[self.tmpl as usize].feedback[ic.0 as usize];
        *slot = slot.union(fb);
    }
    fn throw(&mut self, v: Value) -> Flow {
        self.last_error = None;
        self.stack.put(0, v.to_bits());
        Flow::Throw
    }
    fn check_interrupt(&mut self) -> Flow {
        if self.interrupt.load(Ordering::Relaxed) {
            self.terminating = true;
            self.stack.put(0, Value::NULL.to_bits());
            return Flow::Throw;
        }
        Flow::Next
    }

    fn rt_create_closure(&mut self, f: Func) -> Completion {
        let t = self.template().functions[f.0 as usize];
        let stack = self.stack;
        let fp = self.fp;
        let env_of = move || match Value::from_bits_checked(stack.get(fp + ENV)).map(Value::kind) {
            Some(Kind::Object(HeapRef(e))) => e,
            _ => 0,
        };
        new_function(
            self.s,
            self.tables,
            self.intrinsics,
            self.templates,
            t,
            Some(&env_of),
        )
        .map_err(|()| self.out_of_memory())
    }
    fn current_closure(&self) -> Value {
        Value::from_bits_checked(self.slot(CALLEE)).unwrap_or(Value::UNDEFINED)
    }
    fn push_env(&mut self, slots: Count) -> Result<(), Thrown> {
        self.new_env(slots.0, |_, _| Value::UNDEFINED)
    }
    fn pop_env(&mut self) -> Result<(), Thrown> {
        let nogc = self.s.nogc();
        let Some(e) = cell_of::<EnvCell>(nogc, self.env(), CellKind::Env) else {
            return self.fail();
        };
        let parent = nogc
            .read_ref::<_, EnvCell>(e, ENV_PARENT)
            .map_or(Value::UNDEFINED, |p| Value::object(HeapRef(p.offset())));
        self.set_slot(ENV, parent.to_bits());
        Ok(())
    }
    fn copy_env(&mut self) -> Result<(), Thrown> {
        let nogc = self.s.nogc();
        let Some(e) = cell_of::<EnvCell>(nogc, self.env(), CellKind::Env) else {
            return self.fail();
        };
        let count = (nogc.read_u64(e, 0) >> 32) as u32;
        let parent = nogc.read_u32(e, ENV_PARENT);
        // The old environment stays current (so it and every value in it
        // stay rooted) until the copy is allocated; `new_env` then links
        // the copy to it, and the link is moved to the old parent.
        let values: Vec<Value> = (0..count)
            .map(|i| {
                Value::from_bits_checked(nogc.read_u64(e, ENV_SLOTS + 8 * i))
                    .unwrap_or(Value::UNINITIALIZED)
            })
            .collect();
        self.new_env(count, |_, i| values[i as usize])?;
        let nogc = self.s.nogc();
        let copy = cell_of::<EnvCell>(nogc, self.env(), CellKind::Env).expect("just made");
        nogc.write_ref(copy, ENV_PARENT, nogc.handle::<EnvCell>(parent));
        Ok(())
    }
    fn env_value(&self) -> Value {
        self.env()
    }
    fn set_env(&mut self, v: Value) -> Result<(), Thrown> {
        if v.is_undefined() || cell_of::<EnvCell>(self.s.nogc(), v, CellKind::Env).is_some() {
            self.set_slot(ENV, v.to_bits());
            Ok(())
        } else {
            self.fail()
        }
    }
    fn env_get(&mut self, slot: EnvSlot) -> Completion {
        match self.env_cell(slot) {
            Some((e, field)) => Ok(Value::from_bits_checked(self.s.nogc().read_u64(e, field))
                .unwrap_or(Value::UNINITIALIZED)),
            None => self.fail(),
        }
    }
    fn env_set(&mut self, slot: EnvSlot, v: Value) -> Result<(), Thrown> {
        match self.env_cell(slot) {
            Some((e, field)) => {
                store(self.s.nogc(), e, field, v);
                Ok(())
            }
            None => self.fail(),
        }
    }

    fn rt_throw_error(&mut self, e: ErrorKind) -> Flow {
        self.error(e);
        Flow::Throw
    }
    fn this_value(&self) -> Value {
        // The TDZ marker in a derived constructor before `super()` (task
        // 1.12e) doesn't pass the check: frames hold nothing else invalid.
        Value::from_bits_checked(self.slot(THIS)).unwrap_or(Value::UNINITIALIZED)
    }
    fn new_target(&self) -> Value {
        Value::from_bits_checked(self.slot(NEW_TARGET)).unwrap_or(Value::UNDEFINED)
    }
    fn rt_sloppy_this(&mut self) -> Completion {
        let v = self.this_value();
        match v.kind() {
            Kind::Object(_) => Ok(v),
            Kind::Undefined | Kind::Null => Ok(Value::object(HeapRef(
                self.globals.object.get(self.s.nogc()).offset(),
            ))),
            // ToObject of a primitive (task 1.13d), bound once: the
            // frame's `this` becomes the wrapper (D-059's gap).
            _ => {
                let o = self.box_this(v)?;
                self.set_slot(THIS, o.to_bits());
                Ok(o)
            }
        }
    }
    fn global_this(&self) -> Value {
        Value::object(HeapRef(self.globals.object.get(self.s.nogc()).offset()))
    }
    fn rt_create_arguments(&mut self, mapped: bool) -> Completion {
        self.create_arguments(mapped)
    }
    fn rt_load_mapped_param(&mut self, args: Value, index: Count) -> Completion {
        self.load_mapped_param(args, index.0)
    }
    fn rt_store_mapped_param(&mut self, args: Value, index: Count, v: Value) -> Result<(), Thrown> {
        self.store_mapped_param(args, index.0, v)
    }
    fn rt_instance_of(&mut self, v: Value, target: Value) -> Completion {
        // InstanceofOperator (§13.10.2). Step 2: a script-defined
        // @@hasInstance would be called (Function.prototype's default
        // and calls from here come later, 1.13b): a clean failure. Without
        // one every function uses OrdinaryHasInstance (§7.3.21).
        let nogc = self.s.nogc();
        if let (Some(t), Some(sym)) = (
            cell_of::<Object>(nogc, target, CellKind::Object),
            self.intrinsics.symbols.as_ref(),
        ) {
            let w = sym.well_known[builtins::WellKnown::HasInstance as usize].get(nogc);
            match object::get(nogc, t, crate::symbol::key_cell(w)) {
                // Function.prototype's default, still to come, would be
                // found by a non-callable object inheriting it.
                object::Got::Value(h)
                    if h.is_undefined()
                        && function_word(nogc, target).is_none()
                        && builtins::unfinished_symbol(
                            nogc,
                            self.intrinsics,
                            self.global_value(),
                            target,
                            w.offset(),
                        ) =>
                {
                    return self.fail();
                }
                object::Got::Value(h) if h.is_undefined() || h.is_null() => {}
                _ => return self.fail(),
            }
        }
        if function_word(nogc, target).is_none() {
            return Err(self.error(ErrorKind::BadInstanceOf));
        }
        // OrdinaryHasInstance step 2: a bound function delegates to its
        // target (task 1.13b; with no Symbol.hasInstance, InstanceofOperator
        // on the target is OrdinaryHasInstance again).
        let target = builtins::bound_target(self, target);
        let nogc = self.s.nogc();
        let Some(o) = cell_of::<Object>(nogc, v, CellKind::Object) else {
            return Ok(Value::from_bool(false));
        };
        let f = cell_of::<Object>(nogc, target, CellKind::Object).expect("a function");
        let key = self.intrinsics.prototype.get(nogc);
        let p = match object::get(nogc, f, key) {
            object::Got::Value(p) => p,
            // A getter for `prototype` can only be inherited from a
            // built-in prototype, none of which has one yet.
            object::Got::Getter(_) => return self.fail(),
        };
        let Some(p) = cell_of::<Object>(nogc, p, CellKind::Object) else {
            return Err(self.error(ErrorKind::BadInstanceOf));
        };
        let mut cur = object::prototype(nogc, o);
        while let Some(c) = cur {
            if c.offset() == p.offset() {
                return Ok(Value::from_bool(true));
            }
            cur = object::prototype(nogc, c);
        }
        Ok(Value::from_bool(false))
    }
    fn rt_load_name(&mut self, name: Value) -> Access {
        let (key, units) = self.name_key(name)?;
        if let Some(b) = self.lexical(&units) {
            let v = self.lexical_value(b);
            if v.is_uninitialized() {
                return Err(self.error(ErrorKind::UninitializedBinding).into());
            }
            return Ok(v);
        }
        if let Some((PropertyValue::Data(v), _)) = self.global_own(key) {
            return Ok(v);
        }
        // GetBindingValue of the global object record (§9.1.1.2.6):
        // Get(globalObject, N) on an accessor or an inherited property.
        match self.global_lookup(key)? {
            None => Err(self.error(ErrorKind::UnresolvableReference).into()),
            Some(PropertyValue::Data(v)) => Ok(v),
            Some(PropertyValue::Accessor { get, .. }) => {
                if get.is_undefined() {
                    return Ok(Value::UNDEFINED);
                }
                // The getter runs as a call from this instruction, with
                // the global object as `this` (D-059).
                self.pending = Some(PendingCall {
                    callee: get,
                    this: self.global_value(),
                    arg: None,
                });
                Err(Detour::Call)
            }
        }
    }

    fn rt_store_name(&mut self, name: Value, v: Value, strict: bool) -> Result<(), Detour> {
        let (key, units) = self.name_key(name)?;
        if let Some(b) = self.lexical(&units) {
            if self.lexical_value(b).is_uninitialized() {
                return Err(self.error(ErrorKind::UninitializedBinding).into());
            }
            if b.constant {
                return Err(self.error(ErrorKind::ConstAssignment).into());
            }
            if v.is_uninitialized() {
                return Ok(self.fail()?);
            }
            self.lexical_set(b.slot, v);
            return Ok(());
        }
        // Sloppy code: Set(globalObject, N, V, false) right away, one
        // lookup on the common path. OrdinarySet creates a writable,
        // enumerable, configurable property for an unresolvable name (an
        // implicit global, §6.2.5.6 step 3b), ignores a refusal and
        // hands back a setter (own or inherited), which runs as a call
        // from this instruction with the global object as `this`
        // (D-059); the assignment succeeds whatever it returns.
        if !strict {
            return match self.global_put_or_setter(key, v, None, Some(false))? {
                None => Ok(()),
                Some(set) => {
                    self.pending = Some(PendingCall {
                        callee: set,
                        this: self.global_value(),
                        arg: Some(v),
                    });
                    Err(Detour::Call)
                }
            };
        }
        // Strict code. The common case: an own data property.
        if let Some((PropertyValue::Data(_), _)) = self.global_own(key) {
            return Ok(self.global_put_strict(key, v, None, Some(strict))?);
        }
        // SetMutableBinding of the global object record (§9.1.1.2.5) or
        // PutValue of an unresolvable reference (§6.2.5.6 step 3).
        match self.global_lookup(key)? {
            // Strict code may not create a global.
            None if strict => Err(self.error(ErrorKind::UnresolvableReference).into()),
            // Set(globalObject, N, V, S) with an accessor (own or
            // inherited) deciding: the setter runs as a call from this
            // instruction with the global object as `this` (D-059); the
            // assignment succeeds whatever it returns. Without a setter
            // it is refused: a TypeError in strict code.
            Some(PropertyValue::Accessor { set, .. }) => {
                if set.is_undefined() {
                    if strict {
                        return Err(self.error(ErrorKind::PropertyRefused).into());
                    }
                    return Ok(());
                }
                if v.is_uninitialized() {
                    return Ok(self.fail()?);
                }
                self.pending = Some(PendingCall {
                    callee: set,
                    this: self.global_value(),
                    arg: Some(v),
                });
                Err(Detour::Call)
            }
            // An inherited data property (a read-only one refuses) or, in
            // sloppy code, none: OrdinarySet creates a writable,
            // enumerable, configurable own property (an implicit global).
            _ => Ok(self.global_put_strict(key, v, None, Some(strict))?),
        }
    }
    fn rt_declare_global(&mut self, name: Value, kind: GlobalKind) -> Result<(), Thrown> {
        let (key, units) = self.name_key(name)?;
        let lexical = self.lexical(&units).is_some();
        match kind {
            GlobalKind::Var | GlobalKind::Function => {
                if lexical {
                    return Err(self.error(ErrorKind::GlobalRedeclaration));
                }
                // CanDeclareGlobalFunction (§9.1.1.4.16): a
                // non-configurable property must be a writable, enumerable
                // data property.
                if kind == GlobalKind::Function {
                    let existing = self.global_own(key);
                    if let Some((pv, a)) = existing {
                        let ok = a.contains(Attrs::CONFIGURABLE)
                            || (matches!(pv, PropertyValue::Data(_))
                                && a.contains(Attrs::WRITABLE)
                                && a.contains(Attrs::ENUMERABLE));
                        if !ok {
                            return Err(self.throw_error(
                                ErrorType::Type,
                                "a global function declaration clashes with a fixed property",
                            ));
                        }
                    }
                    // CreateGlobalFunctionBinding (§9.1.1.4.18): missing or
                    // configurable, the binding becomes a writable,
                    // enumerable, non-configurable data property (the
                    // function is stored into it next).
                    if !matches!(existing, Some((_, a)) if !a.contains(Attrs::CONFIGURABLE)) {
                        let attrs = Attrs(Attrs::WRITABLE.0 | Attrs::ENUMERABLE.0);
                        self.global_put(key, Value::UNDEFINED, Some(attrs))?;
                    }
                    return Ok(());
                }
                // CreateGlobalVarBinding: an existing property (an
                // implicit global, say) stays as it is.
                if self.global_own(key).is_none() {
                    let attrs = Attrs(Attrs::WRITABLE.0 | Attrs::ENUMERABLE.0);
                    self.global_put(key, Value::UNDEFINED, Some(attrs))?;
                }
                Ok(())
            }
            GlobalKind::Let | GlobalKind::Const => {
                // HasRestrictedGlobalProperty: a non-configurable property
                // (a declared var) can't be shadowed; an implicit global
                // can.
                let restricted = self
                    .global_own(key)
                    .is_some_and(|(_, a)| !a.contains(Attrs::CONFIGURABLE));
                if lexical || restricted {
                    return Err(self.error(ErrorKind::GlobalRedeclaration));
                }
                self.lexical_add(units, kind == GlobalKind::Const)
            }
        }
    }
    fn rt_init_global(&mut self, name: Value, v: Value) -> Result<(), Thrown> {
        let (_, units) = self.name_key(name)?;
        match self.lexical(&units) {
            Some(b) if !v.is_uninitialized() => {
                self.lexical_set(b.slot, v);
                Ok(())
            }
            _ => self.fail(),
        }
    }

    fn rt_add(&mut self, a: Value, b: Value) -> Completion {
        if coerce::slow(a) || coerce::slow(b) {
            return self.add_slow(a, b);
        }
        if a.is_string() || b.is_string() {
            return self.concat_values(a, b);
        }
        self.numbers(a, b, |x, y| x + y)
    }
    fn rt_sub(&mut self, a: Value, b: Value) -> Completion {
        self.numbers(a, b, |x, y| x - y)
    }
    fn rt_mul(&mut self, a: Value, b: Value) -> Completion {
        self.numbers(a, b, |x, y| x * y)
    }
    fn rt_less_than(&mut self, a: Value, b: Value) -> Completion {
        if coerce::slow(a) || coerce::slow(b) {
            return self.compare_slow(None, a, b);
        }
        self.flatten(a);
        self.flatten(b);
        if let Some(o) = self.string_order(a, b) {
            return Ok(Value::from_bool(o.is_lt()));
        }
        self.predicate(a, b, |x, y| x < y)
    }
    fn rt_strict_equal(&mut self, a: Value, b: Value) -> bool {
        // Numbers are handled inline. Strings compare by contents (only
        // atoms are interned); everything else by identity.
        // No flattening here: `StrictEqual` must not allocate. Strings of
        // different lengths are told apart without reading them.
        a == b || self.same_string(a, b)
    }
    fn rt_numeric(&mut self, op: NumericOp, a: Value, b: Value) -> Completion {
        self.numbers(a, b, |x, y| number::numeric(op, x, y))
    }
    fn rt_compare(&mut self, op: CompareOp, a: Value, b: Value) -> Completion {
        if coerce::slow(a) || coerce::slow(b) {
            return self.compare_slow(Some(op), a, b);
        }
        self.flatten(a);
        self.flatten(b);
        if let Some(o) = self.string_order(a, b) {
            return Ok(Value::from_bool(match op {
                CompareOp::Greater => o.is_gt(),
                CompareOp::LessEq => o.is_le(),
                CompareOp::GreaterEq => o.is_ge(),
            }));
        }
        self.predicate(a, b, |x, y| number::compare(op, x, y))
    }
    fn rt_unary(&mut self, op: UnaryOp, a: Value) -> Completion {
        if coerce::slow(a) {
            return self.unary_slow(op, a);
        }
        self.flatten(a);
        match self.num(a) {
            Some(x) => Ok(Value::number(number::unary(op, x))),
            None => self.fail(),
        }
    }
    fn rt_loose_equal(&mut self, a: Value, b: Value) -> Completion {
        if a.is_nullish() || b.is_nullish() {
            return Ok(Value::from_bool(a.is_nullish() && b.is_nullish()));
        }
        // Two strings compare by contents, two cells by identity; an
        // object against a primitive needs ToPrimitive (with the
        // built-ins); any other mix compares as numbers.
        if a.is_string() && b.is_string() {
            if self.str_len(a) == self.str_len(b) {
                self.flatten(a);
                self.flatten(b);
            }
            return Ok(Value::from_bool(self.same_string(a, b)));
        }
        if coerce::slow(a) || coerce::slow(b) {
            return self.loose_equal_slow(a, b);
        }
        self.predicate(a, b, |x, y| x == y)
    }
    fn rt_to_boolean(&mut self, v: Value) -> bool {
        match v.kind() {
            Kind::Undefined | Kind::Null => false,
            Kind::Bool(b) => b,
            Kind::Int32(i) => i != 0,
            Kind::Double(d) => !(d == 0.0 || d.is_nan()),
            Kind::String(HeapRef(r)) => {
                let nogc = self.s.nogc();
                nogc.handle::<crate::JsString>(r)
                    .is_some_and(|s| string::len(nogc, s) > 0)
            }
            Kind::Object(_) | Kind::Other(..) | Kind::Uninitialized => true,
        }
    }
    fn rt_typeof(&mut self, v: Value) -> Value {
        let name = match v.kind() {
            Kind::Undefined | Kind::Uninitialized => TypeName::Undefined,
            Kind::Null => TypeName::Object,
            Kind::Bool(_) => TypeName::Boolean,
            Kind::Int32(_) | Kind::Double(_) => TypeName::Number,
            Kind::String(_) => TypeName::String,
            Kind::Object(_) if function_word(self.s.nogc(), v).is_some() => TypeName::Function,
            Kind::Object(_) => TypeName::Object,
            Kind::Other(ferrojs_value::OtherKind::Symbol, _) => TypeName::Symbol,
            Kind::Other(ferrojs_value::OtherKind::BigInt, _) => TypeName::Bigint,
        };
        self.type_names[name as usize]
    }
    fn rt_typeof_name(&mut self, name: Value) -> Completion {
        let (key, units) = self.name_key(name)?;
        let v = match self.lexical(&units) {
            Some(b) => {
                let v = self.lexical_value(b);
                if v.is_uninitialized() {
                    return Err(self.error(ErrorKind::UninitializedBinding));
                }
                v
            }
            None => match self.global_own(key) {
                Some((PropertyValue::Data(v), _)) => v,
                // typeof of an unresolvable reference is "undefined"
                // (§13.5.3.1 step 2a); anything else is read through
                // Get(globalObject, N). The getter is called from here
                // (`typeof` has to see its result), bounded like a
                // built-in calling back (`MAX_NATIVE_DEPTH`).
                _ => match self.global_lookup(key)? {
                    None => Value::UNDEFINED,
                    Some(PropertyValue::Data(v)) => v,
                    Some(PropertyValue::Accessor { get, .. }) if get.is_undefined() => {
                        Value::UNDEFINED
                    }
                    Some(PropertyValue::Accessor { get, .. }) => {
                        let g = self.global_value();
                        self.call_value(get, g, &[])?
                    }
                },
            },
        };
        Ok(self.rt_typeof(v))
    }
    fn rt_to_string(&mut self, v: Value) -> Completion {
        match self.text(v) {
            Some(units) => self.make_string(&units),
            // ToString of a symbol is a TypeError (task 1.13c).
            None if crate::symbol::of_value(self.s.nogc(), v).is_some() => {
                Err(self.throw_error(ErrorType::Type, "cannot convert a symbol to a string"))
            }
            // An object through ToPrimitive (task 1.13d).
            None if matches!(v.kind(), Kind::Object(_)) => self.string_of_object(v),
            None => self.fail(),
        }
    }

    fn rt_new_array(&mut self, count: Count) -> Completion {
        self.new_array(count.0)
    }
    fn rt_array_push(&mut self, arr: Value, v: Value) -> Result<(), Thrown> {
        self.array_push(arr, v)
    }
    fn rt_array_elide(&mut self, arr: Value, count: Count) -> Result<(), Thrown> {
        self.array_elide(arr, count.0)
    }
    fn rt_array_spread(&mut self, arr: Value, src: Value) -> Result<(), Thrown> {
        self.array_spread(arr, src)
    }
    fn rt_create_rest(&mut self) -> Completion {
        self.create_rest()
    }
    fn rt_get_iterator(&mut self, v: Value) -> Result<(Value, Value), Thrown> {
        self.get_iterator(v)
    }
    fn rt_iterator_step(
        &mut self,
        iter: Value,
        next: Value,
        read_value: bool,
    ) -> Result<Option<Value>, Thrown> {
        self.iterator_step(iter, next, read_value)
    }
    fn rt_iterator_rest(&mut self, iter: Value, next: Value, finished: bool) -> Completion {
        self.iterator_rest(iter, next, finished)
    }
    fn rt_iterator_close(&mut self, iter: Value, on_throw: bool) -> Result<(), Thrown> {
        if on_throw {
            self.iterator_close_on_throw(iter)
        } else {
            self.iterator_close(iter)
        }
    }
    fn rt_to_property_key(&mut self, v: Value) -> Completion {
        self.property_key_of(v)
    }
    fn rt_copy_data_properties(&mut self, src: Value, excluded: Value) -> Completion {
        self.copy_data_properties(src, excluded)
    }
    fn rt_generator_start(&mut self) -> Completion {
        self.generator_start()
    }
    fn rt_create_iter_result(&mut self, v: Value) -> Completion {
        let mark = self.temps_mark();
        let r = builtins::iterator::create_iter_result(self, v, false);
        self.pop_temps(mark);
        r
    }
    fn rt_yield_star_step(
        &mut self,
        iter: Value,
        next: Value,
        received: Value,
        mode: i32,
    ) -> Result<(Value, i32), Thrown> {
        self.yield_star_step(iter, next, received, mode)
    }
    fn rt_async_start(&mut self) -> Result<(Value, Value), Thrown> {
        self.async_start()
    }
    fn rt_await(&mut self, gen: Value, v: Value) -> Result<(), Thrown> {
        self.await_value(gen, v)
    }
    fn rt_async_finish(
        &mut self,
        gen: Value,
        promise: Value,
        v: Value,
        reject: bool,
    ) -> Result<(), Thrown> {
        self.async_finish(gen, promise, v, reject)
    }
    fn rt_new_object(&mut self) -> Completion {
        let tables = &mut *self.tables;
        let intr = self.intrinsics;
        let made = self.s.scope(|n| {
            let proto = n.root(intr.object_prototype.get(n.nogc()));
            object::new_object(n, tables, Some(proto), object::DEFAULT_INLINE)
                .map(|o| o.bind(n.nogc()).offset())
        });
        match made {
            Ok(o) => Ok(Value::object(HeapRef(o))),
            Err(_) => Err(self.out_of_memory()),
        }
    }
    fn rt_get_property(&mut self, obj: Value, key: Value) -> Access {
        if obj.is_nullish() {
            return Err(self.error(ErrorKind::NullishBase).into());
        }
        // An object and a plain atom (`o.name`): the `Key::Name` path
        // below without its special cases, none of which apply. (Objects
        // whose named properties aren't ordinary, such as proxies or
        // typed arrays once they exist, must be kept out of this path.)
        let string_key = self.string_key(key);
        if let Some(Ok(atom)) = string_key {
            let got = match self.base(obj) {
                Base::Object(o) => {
                    let nogc = self.s.nogc();
                    let k = nogc
                        .handle::<JsString>(atom)
                        .expect("checked by string_key");
                    Some(object::get(nogc, o, k))
                }
                _ => None,
            };
            match got {
                Some(object::Got::Value(v)) => return Ok(v),
                Some(object::Got::Getter(get)) => {
                    self.pending = Some(PendingCall {
                        callee: get,
                        this: obj,
                        arg: None,
                    });
                    return Err(Detour::Call);
                }
                None => {}
            }
        }
        let key = match string_key {
            Some(Err(key)) => key,
            _ => self.key(key)?,
        };
        if matches!(key, Key::Index(_)) {
            self.flatten(obj);
        }
        let nogc = self.s.nogc();
        // A symbol's properties are Symbol.prototype's, with the symbol as
        // the receiver (task 1.13c).
        let receiver = obj;
        let obj = match obj.kind() {
            Kind::Other(..) => {
                match (crate::symbol::of_value(nogc, obj), &self.intrinsics.symbols) {
                    (Some(_), Some(sym)) => {
                        Value::object(HeapRef(sym.prototype.get(nogc).offset()))
                    }
                    _ => obj,
                }
            }
            // A primitive's other properties are its prototype's, with the
            // primitive as the receiver (task 1.13d); a string keeps its
            // own indices and `length`.
            Kind::Bool(_) | Kind::Int32(_) | Kind::Double(_) | Kind::String(_) => {
                // (A string's indices are handled below, past its length
                // too, without looking at the string twice.)
                let own = obj.is_string()
                    && match &key {
                        Key::Index(_) => true,
                        Key::Name(units) => is_length(units),
                        Key::Symbol(_) => false,
                    };
                match (&self.intrinsics.primitives, own) {
                    (Some(p), false) => {
                        let proto = match obj.kind() {
                            Kind::Bool(_) => &p.boolean_prototype,
                            Kind::String(_) => &p.string_prototype,
                            _ => &p.number_prototype,
                        };
                        Value::object(HeapRef(proto.get(nogc).offset()))
                    }
                    _ => obj,
                }
            }
            _ => obj,
        };
        match (self.base(obj), &key) {
            (Base::Object(o), Key::Index(i)) => Ok(elements::get(nogc, o, *i)),
            (Base::Object(o), Key::Symbol(sym)) => {
                let found = nogc.handle::<JsString>(*sym).and_then(|k| {
                    let mut cur = Some(o.cast::<Object>());
                    while let Some(obj) = cur {
                        if let Some((v, _)) = object::get_own(nogc, obj, k) {
                            return Some(v);
                        }
                        cur = object::prototype(nogc, obj);
                    }
                    None
                });
                match found {
                    Some(PropertyValue::Data(v)) => Ok(v),
                    // A well-known-symbol method the built-ins will have.
                    None if builtins::unfinished_symbol(
                        nogc,
                        self.intrinsics,
                        self.global_value(),
                        obj,
                        *sym,
                    ) =>
                    {
                        Ok(self.fail()?)
                    }
                    None => Ok(Value::UNDEFINED),
                    Some(PropertyValue::Accessor { get, .. }) if get.is_undefined() => {
                        Ok(Value::UNDEFINED)
                    }
                    Some(PropertyValue::Accessor { get, .. }) => {
                        self.pending = Some(PendingCall {
                            callee: get,
                            this: receiver,
                            arg: None,
                        });
                        Err(Detour::Call)
                    }
                }
            }
            (Base::Object(o), Key::Name(units)) => {
                if is_length(units) && elements::is_array(nogc, o) {
                    return Ok(Value::number(f64::from(elements::length(nogc, o))));
                }
                let length = is_length(units);
                let op = self.intrinsics.object_prototype.get(nogc).offset();
                let found = self.find_atom(units).and_then(|k| {
                    let mut cur = Some(o.cast::<Object>());
                    while let Some(obj) = cur {
                        // An array anywhere on the chain has its own
                        // `length`.
                        if length && elements::is_array(nogc, obj) {
                            let l = f64::from(elements::length(nogc, obj));
                            return Some((PropertyValue::Data(Value::number(l)), false));
                        }
                        if let Some((v, _)) = object::get_own(nogc, obj, k) {
                            return Some((v, obj.offset() == op));
                        }
                        cur = object::prototype(nogc, obj);
                    }
                    None
                });
                // What the built-ins will have (1.13): found nowhere, or
                // on Object.prototype, which they would shadow.
                if !matches!(found, Some((_, false)))
                    && builtins::unfinished_name(
                        nogc,
                        self.tables,
                        self.intrinsics,
                        self.global_value(),
                        obj,
                        units,
                    )
                {
                    return Ok(self.fail()?);
                }
                let found = found.map(|(v, _)| v);
                match found {
                    Some(PropertyValue::Data(v)) => Ok(v),
                    Some(PropertyValue::Accessor { get, .. }) if get.is_undefined() => {
                        Ok(Value::UNDEFINED)
                    }
                    Some(PropertyValue::Accessor { get, .. }) => {
                        // The receiver is the base, wherever the getter was
                        // found.
                        self.pending = Some(PendingCall {
                            callee: get,
                            this: receiver,
                            arg: None,
                        });
                        Err(Detour::Call)
                    }
                    None => Ok(Value::UNDEFINED),
                }
            }
            (Base::String(_, len), Key::Name(units)) if is_length(units) => {
                Ok(Value::number(f64::from(len)))
            }
            (Base::String(s, len), Key::Index(i)) => {
                if *i >= len {
                    // Past the end: the prototype chain's element (task
                    // 1.13d).
                    return Ok(match &self.intrinsics.primitives {
                        Some(p) => elements::get(nogc, p.string_prototype.get(nogc), *i),
                        None => Value::UNDEFINED,
                    });
                }
                let unit = string::unit_at(nogc, s, *i).expect("below the length");
                Ok(self.make_string(&[unit])?)
            }
            // Other keys on strings, numbers and booleans need their
            // prototypes (1.13).
            _ => Ok(self.fail()?),
        }
    }
    fn rt_set_property(
        &mut self,
        obj: Value,
        key: Value,
        v: Value,
        strict: bool,
    ) -> Result<(), Detour> {
        if obj.is_nullish() {
            return Err(self.error(ErrorKind::NullishBase).into());
        }
        // An object and a plain atom (`o.name = v`): the object case below
        // without interning the key again (the same exclusions as in
        // `rt_get_property`).
        let string_key = self.string_key(key);
        if let Some(Ok(atom)) = string_key {
            if matches!(self.base(obj), Base::Object(_)) {
                let ok = match self.put_atom(obj, atom, v)? {
                    SetResult::Done(ok) => ok,
                    SetResult::Setter(f) => {
                        self.pending = Some(PendingCall {
                            callee: f,
                            this: obj,
                            arg: Some(v),
                        });
                        return Err(Detour::Call);
                    }
                };
                if !ok && strict {
                    return Err(self.error(ErrorKind::PropertyRefused).into());
                }
                return Ok(());
            }
        }
        let key = match string_key {
            Some(Err(key)) => key,
            _ => self.key(key)?,
        };
        // A non-writable well-known-symbol member the built-ins will have
        // (Function.prototype[@@hasInstance], ...) would refuse.
        if let Key::Symbol(sym) = key {
            let base = if matches!(self.base(obj), Base::Object(_)) {
                obj
            } else {
                Value::UNDEFINED
            };
            let nogc = self.s.nogc();
            let g = self.global_value();
            if builtins::unfinished_symbol(nogc, self.intrinsics, g, base, sym) {
                return Ok(self.fail()?);
            }
        }
        if matches!(&key, Key::Name(u) if u.iter().copied().eq("__proto__".encode_utf16())) {
            // The Object.prototype accessor sets the prototype (1.13).
            return Ok(self.fail()?);
        }
        let ok = match self.base(obj) {
            Base::Object(_) => match self.put(obj, key, v, false)? {
                SetResult::Done(ok) => ok,
                SetResult::Setter(f) => {
                    // The assignment succeeds whatever the setter returns.
                    self.pending = Some(PendingCall {
                        callee: f,
                        this: obj,
                        arg: Some(v),
                    });
                    return Err(Detour::Call);
                }
            },
            // OrdinarySet with a primitive receiver (task 1.13d): an own
            // string index or `length` refuses, an inherited setter runs
            // with the primitive as `this`, anything else refuses (the
            // receiver isn't an object).
            Base::String(..) | Base::Primitive => match self.primitive_setter(obj, &key) {
                Some(f) => {
                    self.pending = Some(PendingCall {
                        callee: f,
                        this: obj,
                        arg: Some(v),
                    });
                    return Err(Detour::Call);
                }
                None => false,
            },
            Base::Nullish | Base::Other => return Ok(self.fail()?),
        };
        if !ok && strict {
            return Err(self.error(ErrorKind::PropertyRefused).into());
        }
        Ok(())
    }
    fn rt_define_property(&mut self, obj: Value, key: Value, v: Value) -> Result<(), Thrown> {
        let key = self.key(key)?;
        if !matches!(self.base(obj), Base::Object(_)) {
            return self.fail();
        }
        if self.put(obj, key, v, true)? == SetResult::Done(true) {
            Ok(())
        } else {
            // Literals define on fresh extensible objects: can't refuse.
            self.fail()
        }
    }
    fn rt_define_accessor(
        &mut self,
        obj: Value,
        key: Value,
        f: Value,
        setter: bool,
    ) -> Result<(), Thrown> {
        let key = self.key(key)?;
        let Base::Object(_) = self.base(obj) else {
            return self.fail();
        };
        if let Key::Index(_) = key {
            // The elements store has no accessors yet (D-040).
            return self.fail();
        }
        let tables = &mut *self.tables;
        let done = self.s.scope(|n| {
            let nogc = n.nogc();
            let o = cell_of::<Object>(nogc, obj, CellKind::Object).expect("checked above");
            let o = n.root(o);
            let Some(f) = rooted(n, f) else {
                return Ok(false);
            };
            let k = match &key {
                Key::Name(units) => string::atom_units(n, tables, units)?.bind(n.nogc()),
                Key::Symbol(sym) => match n.nogc().handle::<JsString>(*sym) {
                    Some(k) => k,
                    None => return Ok(false),
                },
                Key::Index(_) => unreachable!("turned away above"),
            };
            let k = n.root(k);
            let half = Some(f);
            let desc = Descriptor {
                get: if setter { None } else { half },
                set: if setter { half } else { None },
                enumerable: Some(true),
                configurable: Some(true),
                ..Descriptor::default()
            };
            object::define_property(n, o, k, desc)
        });
        match done {
            Ok(true) => Ok(()),
            // Literals define on fresh extensible objects: can't refuse.
            Ok(false) => self.fail(),
            Err(_) => Err(self.out_of_memory()),
        }
    }
    fn rt_delete_property(&mut self, obj: Value, key: Value, strict: bool) -> Completion {
        if obj.is_nullish() {
            return Err(self.error(ErrorKind::NullishBase));
        }
        let key = self.key(key)?;
        let gone = match (self.base(obj), key) {
            (Base::Object(o), Key::Index(i)) => elements::delete(self.s.nogc(), o, i),
            (Base::Object(o), Key::Name(units)) => {
                let nogc = self.s.nogc();
                if is_length(&units) && elements::is_array(nogc, o) {
                    false
                } else {
                    match self.find_atom(&units).map(|k| k.offset()) {
                        None => true,
                        Some(k) => {
                            let o = o.offset();
                            let done = self.s.scope(|n| {
                                let nogc = n.nogc();
                                let o = n.root(nogc.handle::<Object>(o).expect("a live object"));
                                let k = n.root(nogc.handle::<JsString>(k).expect("a live atom"));
                                object::delete(n, o, k)
                            });
                            match done {
                                Ok(gone) => gone,
                                Err(_) => return Err(self.out_of_memory()),
                            }
                        }
                    }
                }
            }
            (Base::Object(o), Key::Symbol(sym)) => {
                // A non-configurable member the built-ins will have.
                let g = self.global_value();
                let ov = Value::object(HeapRef(o.offset()));
                if builtins::unfinished_own_symbol(self.s.nogc(), self.intrinsics, g, ov, sym) {
                    return self.fail();
                }
                let o = o.offset();
                let done = self.s.scope(|n| {
                    let nogc = n.nogc();
                    let o = n.root(nogc.handle::<Object>(o).expect("a live object"));
                    let k = n.root(nogc.handle::<JsString>(sym).expect("a live symbol"));
                    object::delete(n, o, k)
                });
                match done {
                    Ok(gone) => gone,
                    Err(_) => return Err(self.out_of_memory()),
                }
            }
            (Base::String(_, len), Key::Index(i)) => i >= len,
            (Base::String(..), Key::Name(units)) => !is_length(&units),
            (Base::String(..), Key::Symbol(_)) => true,
            (Base::Primitive, _) => true,
            (Base::Nullish | Base::Other, _) => return self.fail(),
        };
        if !gone && strict {
            return Err(self.error(ErrorKind::PropertyRefused));
        }
        Ok(Value::from_bool(gone))
    }
    // Classes (task 1.12e): in `interp/class.rs`.
    fn rt_create_class(
        &mut self,
        f: Func,
        parent: Value,
        heritage: bool,
    ) -> Result<(Value, Value), Thrown> {
        self.create_class(f, parent, heritage)
    }
    fn rt_define_method(
        &mut self,
        obj: Value,
        key: Value,
        f: Value,
        kind: i32,
    ) -> Result<(), Thrown> {
        self.define_method(obj, key, f, kind)
    }
    fn rt_get_prototype_of(&mut self, v: Value) -> Completion {
        self.get_prototype_of(v)
    }
    fn rt_get_super(&mut self, base: Value, key: Value, this: Value) -> Access {
        self.get_super(base, key, this)
    }
    fn rt_set_super(
        &mut self,
        base: Value,
        key: Value,
        v: Value,
        this: Value,
    ) -> Result<(), Detour> {
        self.set_super(base, key, v, this)
    }
    fn rt_bind_this(&mut self, v: Value) -> Result<(), Thrown> {
        self.bind_this(v)
    }
    fn rt_has_property(&mut self, key: Value, obj: Value) -> Completion {
        match self.base(obj) {
            Base::Object(_) => {}
            Base::Other => return self.fail(),
            _ => return Err(self.error(ErrorKind::NotAnObject)),
        }
        let key = self.key(key)?;
        let Base::Object(o) = self.base(obj) else {
            unreachable!("checked above")
        };
        let has = self.has(o, &key);
        if !has
            && matches!(&key, Key::Symbol(sym)
                if builtins::unfinished_symbol(
                    self.s.nogc(), self.intrinsics, self.global_value(), obj, *sym))
        {
            return self.fail();
        }
        if !has
            && matches!(&key, Key::Name(u)
                if builtins::unfinished_name(
                    self.s.nogc(), self.tables, self.intrinsics, self.global_value(), obj, u))
        {
            // Inherited from Object.prototype or Function.prototype once
            // their methods exist (1.13).
            return self.fail();
        }
        Ok(Value::from_bool(has))
    }
}

/// Whether `units` spell `length`.
fn is_length(units: &[u16]) -> bool {
    units.iter().copied().eq("length".encode_utf16())
}
