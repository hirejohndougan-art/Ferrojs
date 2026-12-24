//! The FerroJS runtime (ARCHITECTURE.md §5, §7).
//!
//! Task 1.8 (D-038) starts it with the heap cell layouts the engine
//! defines on top of `ferrojs-core`: strings and interned atoms
//! ([`string`]), shapes ([`shape`]) and ordinary objects ([`object`]),
//! plus the [`Tracer`] that tells the collector where each kind keeps its
//! references. Task 1.7b adds the interpreter ([`interp`]): function and
//! environment cells and the frame stack (D-047). Built-ins (1.13) come
//! later.
//!
//! Every cell starts with an 8-byte header whose low byte is its
//! [`CellKind`]. Cells hold only references (32-bit offsets) and value
//! bits, never Rust pointers (D-009).
//!
//! Engine-wide tables that point into the heap (the atom table, root
//! shapes) live in [`Tables`]; [`Vm::with`] opens a root scope and hands
//! out both:
//!
//! ```
//! use ferrojs_vm::{object, string, RootedValue, Vm};
//! use ferrojs_value::Value;
//!
//! let mut vm = Vm::new(Default::default()).unwrap();
//! let got = vm.with(|s, t| {
//!     let o = object::new_object(s, t, None, object::DEFAULT_INLINE).unwrap().bind(s.nogc());
//!     let o = s.root(o);
//!     let k = string::atom(s, t, "answer").unwrap().bind(s.nogc());
//!     let k = s.root(k);
//!     object::set(s, o, k, RootedValue::Primitive(Value::from_i32(42))).unwrap();
//!     object::get(s.nogc(), o.get(s.nogc()), k.get(s.nogc()))
//! });
//! assert_eq!(got, object::Got::Value(Value::from_i32(42)));
//! ```

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use ferrojs_core::gc::{Cx, CxOptions, Global, Root, Scope};
use ferrojs_core::heap::HeapOptions;
use ferrojs_core::{Cage, CageError, Gc, Heap, NoGc, Trace};
use ferrojs_value::{Kind, Value};

mod arguments;
mod arrays;
pub(crate) mod builtins;
pub mod elements;
pub mod host;
pub mod interp;
pub mod native;
pub mod object;
pub mod shape;
pub mod string;
pub mod symbol;

pub use builtins::error_kind_info;
pub use native::{HostValue, NativeFn};
pub use object::{Descriptor, Got, Object, PropertyValue, SetResult};
pub use shape::Shape;
pub use string::JsString;

/// The kind byte at the start of every engine cell. 0 is never used (a
/// zeroed cell has no kind yet) and 0xff is the collector's freed marker.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum CellKind {
    String = 1,
    Shape = 2,
    Object = 3,
    /// An object's out-of-line named-property slots.
    Slots = 4,
    /// A dictionary-mode shape's property table.
    Dict = 5,
    /// An object's indexed properties.
    Elements = 6,
    /// No longer made: functions are objects since task 1.10a (D-057).
    /// The number stays reserved.
    Function = 7,
    /// A declarative environment: parent and binding slots.
    Env = 8,
    /// The frame stack's anchor: tracing it reports every reference on
    /// the live part of the frame stack.
    Stack = 9,
    /// No longer made: host functions are objects since task 1.10a
    /// (D-057). The number stays reserved.
    Native = 10,
    /// An accessor property's getter and setter (task 1.8d, D-055): two
    /// values, each a function or `undefined`.
    Accessor = 11,
    /// The hashed key table of a large shared shape chain (task 1.8f,
    /// D-060).
    KeyTable = 12,
    /// A symbol: its description (task 1.13c, D-073).
    Symbol = 13,
}

impl CellKind {
    pub fn from_byte(b: u8) -> Option<CellKind> {
        match b {
            1 => Some(CellKind::String),
            2 => Some(CellKind::Shape),
            3 => Some(CellKind::Object),
            4 => Some(CellKind::Slots),
            5 => Some(CellKind::Dict),
            6 => Some(CellKind::Elements),
            7 => Some(CellKind::Function),
            8 => Some(CellKind::Env),
            9 => Some(CellKind::Stack),
            10 => Some(CellKind::Native),
            11 => Some(CellKind::Accessor),
            12 => Some(CellKind::KeyTable),
            13 => Some(CellKind::Symbol),
            _ => None,
        }
    }
}

/// The heap reference inside value bits, if any.
pub fn value_ref(bits: u64) -> Option<u32> {
    match Value::from_bits_checked(bits)?.kind() {
        Kind::Object(r) | Kind::String(r) | Kind::Other(_, r) => Some(r.0),
        _ => None,
    }
}

/// Traces every engine cell kind (ARCHITECTURE.md §6.4). It shares the
/// frame stack with the interpreter so the stack anchor can report the
/// references in it.
#[derive(Debug, Default)]
pub struct Tracer {
    stack: Rc<interp::FrameStack>,
}

impl Trace for Tracer {
    fn trace(&self, cage: &Cage, cell: u32, size: u32, edges: &mut Vec<u32>) {
        let header = cage.read_u64(cell);
        let kind = CellKind::from_byte(header as u8)
            .unwrap_or_else(|| panic!("cell {cell:#x} has unknown kind {:#x}", header as u8));
        // Only elements stores (holes) and environments (bindings in
        // their TDZ) hold the uninitialized marker.
        let holes_ok = matches!(kind, CellKind::Elements | CellKind::Env);
        let value_at = |field: u32, edges: &mut Vec<u32>| {
            let bits = cage.read_u64(cell + field);
            debug_assert!(
                Value::from_bits_checked(bits).is_some()
                    || (holes_ok && bits == Value::UNINITIALIZED.to_bits()),
                "cell {cell:#x} holds invalid value bits {bits:#x} at {field:#x}"
            );
            if let Some(r) = value_ref(bits) {
                edges.push(r);
            }
        };
        match kind {
            CellKind::String => {
                // A rope's two halves (task 1.17, D-067); flat strings
                // hold no references.
                if header & string::ROPE != 0 {
                    assert!(string::ROPE_SIZE <= size, "rope larger than its cell");
                    edges.push(cage.read_u32(cell + string::ROPE_LEFT));
                    edges.push(cage.read_u32(cell + string::ROPE_RIGHT));
                }
            }
            CellKind::Shape => {
                assert!(shape::SIZE <= size, "shape larger than its cell");
                for field in shape::REF_FIELDS {
                    edges.push(cage.read_u32(cell + field));
                }
            }
            CellKind::Object => {
                edges.push((header >> 32) as u32);
                edges.push(cage.read_u32(cell + object::ELEMENTS));
                edges.push(cage.read_u32(cell + object::SLOTS));
                let inline = object::inline_count(header);
                let function = header & object::HAS_INTERNAL_WORD != 0;
                let end = object::INLINE + 8 * inline;
                let word_end = end + if function { 8 } else { 0 };
                assert!(word_end <= size, "object larger than its cell");
                for i in 0..inline {
                    value_at(object::INLINE + 8 * i, edges);
                }
                if header & (object::CLOSURE | object::BOUND) != 0 {
                    // The closure's environment (D-057), or the bound
                    // function's target, this and arguments (D-091).
                    edges.push(cage.read_u32(cell + end + 4));
                }
                if header & object::WRAPPER != 0 {
                    // A wrapper's primitive value (D-074).
                    value_at(end, edges);
                }
                if header & object::INTERNALS != 0 {
                    // Internal slots (task 1.14, D-110).
                    assert!(word_end + 8 <= size, "object larger than its cell");
                    let count = cage.read_u32(cell + word_end + 4);
                    assert!(
                        word_end + 8 + 8 * count <= size,
                        "object larger than its cell"
                    );
                    for i in 0..count {
                        value_at(word_end + 8 + 8 * i, edges);
                    }
                }
                if header & (object::ARGS_MAP | object::ARRAY_ITER | object::GENERATOR) != 0 {
                    // A mapped arguments object's parameter map (D-095),
                    // an array iterator's iterated object (D-126), a
                    // generator's saved frame (D-097).
                    edges.push(cage.read_u32(cell + end));
                }
            }
            CellKind::Dict => {
                let cap = (header >> 32) as u32;
                let len = shape::dict_len(cage, cell);
                assert!(
                    len <= cap && shape::dict_size(cap).is_some_and(|n| n <= size),
                    "bad table"
                );
                for i in 0..len {
                    edges.push(cage.read_u32(cell + shape::DICT_ENTRIES + 16 * i));
                }
            }
            CellKind::KeyTable => {
                let (cap, len) = shape::kt_cap_len(cage, cell);
                assert!(
                    len <= cap && shape::kt_size(cap).is_some_and(|n| n <= size),
                    "bad key table"
                );
                for i in 0..len {
                    edges.push(cage.read_u32(cell + shape::KT_ENTRIES + shape::KT_ENTRY * i));
                }
            }
            CellKind::Elements => {
                let cap = (header >> 32) as u32;
                if header & elements::SPARSE != 0 {
                    let count = cage.read_u32(cell + elements::COUNT);
                    assert!(
                        count <= cap && elements::DATA + 16 * cap <= size,
                        "bad elements"
                    );
                    for i in 0..count {
                        value_at(elements::DATA + 16 * i + 8, edges);
                    }
                } else {
                    assert!(elements::DATA + 8 * cap <= size, "bad elements");
                    for i in 0..cap {
                        value_at(elements::DATA + 8 * i, edges);
                    }
                }
            }
            CellKind::Function | CellKind::Native => {
                unreachable!("retired cell kind {kind:?} (D-057)")
            }
            CellKind::Env => {
                let count = (header >> 32) as u32;
                assert!(
                    interp::ENV_SLOTS + 8 * count <= size,
                    "environment larger than its cell"
                );
                edges.push(cage.read_u32(cell + interp::ENV_PARENT));
                for i in 0..count {
                    value_at(interp::ENV_SLOTS + 8 * i, edges);
                }
            }
            CellKind::Stack => self.stack.trace(edges),
            CellKind::Accessor => {
                assert!(object::ACCESSOR_SIZE <= size, "bad accessor pair");
                value_at(object::ACCESSOR_GET, edges);
                value_at(object::ACCESSOR_SET, edges);
            }
            CellKind::Symbol => {
                assert!(symbol::SIZE <= size, "bad symbol");
                value_at(symbol::DESCRIPTION, edges);
            }
            CellKind::Slots => {
                let cap = (header >> 32) as u32;
                assert!(8 + 8 * cap <= size, "slots larger than their cell");
                for i in 0..cap {
                    value_at(8 + 8 * i, edges);
                }
            }
        }
    }
}

/// Engine-wide tables pointing into the heap. Phase 1 keeps both strong:
/// atoms and root shapes live as long as the engine (D-038).
#[derive(Default)]
pub struct Tables {
    pub(crate) atoms: HashMap<Vec<u16>, Global<JsString>>,
    /// Root shapes by (prototype offset or 0, inline slot count).
    pub(crate) root_shapes: HashMap<(u32, u32), Global<Shape>>,
    /// The GlobalSymbolRegistry of `Symbol.for` (task 1.13c): key to
    /// symbol, live as long as the engine.
    pub(crate) symbol_registry: HashMap<Vec<u16>, Global<symbol::Symbol>>,
    /// The registry's symbols by cell offset (they never move or die),
    /// for `Symbol.keyFor`.
    pub(crate) registered_symbols: std::collections::HashSet<u32>,
    /// Queued jobs by the id the host was given (task 1.14, D-112): each
    /// a job record object, rooted until it runs.
    pub(crate) jobs: HashMap<u64, Global<Object>>,
    /// The next job id.
    pub(crate) next_job: u64,
}

impl Tables {
    /// How many atoms are interned.
    pub fn atom_count(&self) -> usize {
        self.atoms.len()
    }
}

/// Options for a new [`Vm`].
#[derive(Clone, Copy, Debug)]
pub struct VmOptions {
    /// Heap size in bytes (rounded to chunks by the cage).
    pub heap_size: u64,
    pub heap: HeapOptions,
    pub cx: CxOptions,
    /// Frame stack size in 8-byte slots (ARCHITECTURE.md §3.1).
    pub stack_slots: u32,
}

impl Default for VmOptions {
    fn default() -> VmOptions {
        VmOptions {
            heap_size: 64 * ferrojs_core::cage::CHUNK_SIZE as u64,
            heap: HeapOptions::default(),
            cx: CxOptions::default(),
            stack_slots: interp::DEFAULT_STACK_SLOTS,
        }
    }
}

/// The runtime: the GC context, the engine tables and the embedder's
/// host hooks.
pub struct Vm {
    pub cx: Cx,
    pub tables: Tables,
    /// Randomness, clocks and job order (D-008, D-041).
    pub host: Box<dyn host::Host>,
    /// Set from any thread to stop running code (D-007): the next
    /// interrupt check terminates execution. Stays set until cleared.
    pub interrupt: Arc<AtomicBool>,
    pub(crate) interp: interp::State,
}

impl Vm {
    /// A runtime with the default host ([`host::SystemHost`]).
    pub fn new(options: VmOptions) -> Result<Vm, CageError> {
        Vm::with_host(options, Box::new(host::SystemHost::new()))
    }

    /// A runtime with the embedder's host hooks.
    pub fn with_host(options: VmOptions, host: Box<dyn host::Host>) -> Result<Vm, CageError> {
        let cage = Cage::new(options.heap_size)?;
        let heap = Heap::from_cage(cage, options.heap);
        let stack = Rc::new(interp::FrameStack::new(options.stack_slots));
        Ok(Vm {
            cx: Cx::new(
                heap,
                Box::new(Tracer {
                    stack: stack.clone(),
                }),
                options.cx,
            ),
            tables: Tables::default(),
            host,
            interrupt: Arc::new(AtomicBool::new(false)),
            interp: interp::State::new(stack),
        })
    }

    /// Runs `f` in a new root scope with the engine tables.
    pub fn with<R>(&mut self, f: impl for<'s> FnOnce(&mut Scope<'s>, &mut Tables) -> R) -> R {
        let Vm { cx, tables, .. } = self;
        cx.scope(|s| f(s, tables))
    }
}

/// A value to store that survives allocation: primitives as they are,
/// references through a root.
#[derive(Clone, Copy)]
pub enum RootedValue<'s> {
    Primitive(Value),
    Object(Root<'s, Object>),
    String(Root<'s, JsString>),
    /// A symbol (task 1.13c).
    Symbol(Root<'s, symbol::Symbol>),
}

impl RootedValue<'_> {
    /// The value's bits and the cell it refers to, if any (for the write
    /// barrier).
    pub(crate) fn resolve<'a>(self, nogc: NoGc<'a>) -> (u64, Option<Gc<'a, ()>>) {
        match self {
            RootedValue::Primitive(v) => {
                debug_assert!(
                    value_ref(v.to_bits()).is_none(),
                    "use a root for references"
                );
                (v.to_bits(), None)
            }
            RootedValue::Object(r) => {
                let g = r.get(nogc);
                (
                    Value::object(ferrojs_value::HeapRef(g.offset())).to_bits(),
                    Some(g.cast()),
                )
            }
            RootedValue::Symbol(r) => {
                let g = r.get(nogc);
                (symbol::value(g).to_bits(), Some(g.cast()))
            }
            RootedValue::String(r) => {
                let g = r.get(nogc);
                (
                    Value::string(ferrojs_value::HeapRef(g.offset())).to_bits(),
                    Some(g.cast()),
                )
            }
        }
    }
}
