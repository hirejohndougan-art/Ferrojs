//! Arguments objects (ECMA-262 §10.4.4; task 1.12d, D-095): what the
//! `CreateUnmappedArguments`, `CreateMappedArguments`, `LoadMappedParam`
//! and `StoreMappedParam` ops do.
//!
//! Both kinds are ordinary objects with prototype `Object.prototype`: the
//! arguments as elements, `length` and `callee` as named properties.
//!
//! A **mapped** arguments object (a sloppy function with simple, distinct
//! parameters) aliases its first min(argc, P) elements with the
//! parameters. Instead of an exotic object whose property operations
//! consult a map, the aliasing runs the other way: a mapped parameter has
//! no storage of its own, its value *is* the element. The function reads
//! and writes such a parameter through the arguments object
//! (`LoadMappedParam`, `StoreMappedParam`), so element reads, writes,
//! `in`, key enumeration and the rest need no special case. The object
//! carries the [`object::ARGS_MAP`] flag and, in its internal word, the
//! *parameter map*: a dense elements cell of P slots. Slot `i` holds a
//! hole while parameter `i` is mapped (its value is element `i`), and the
//! parameter's own value once it isn't. Removing a mapped element or
//! making it non-writable (`Object.defineProperty`, `Object.freeze`) are
//! the operations that have to look at the map ([`unmap`], called by
//! `elements::delete`, `define_property` and `set_integrity`): the
//! element's last value moves into the slot (§10.4.4.2 step 7, §10.4.4.5).
//! Parameters past `argc` are never mapped (§10.4.4.7 step 17), so their
//! slots start as `undefined`.
//!
//! Known gap: accessor elements (no object has them yet) must unmap too.

use ferrojs_bytecode::{Completion, Thrown};
use ferrojs_core::{Gc, NoGc};
use ferrojs_value::{HeapRef, Value};

use crate::elements::{self, Elements};
use crate::interp::{cell_of, rooted, Interp};
use crate::shape::Attrs;
use crate::{object, CellKind, Descriptor, Object, RootedValue};

/// Inline slots of an arguments object: `length`, `callee` and
/// @@iterator.
const INLINE: u32 = 3;

/// Writable and configurable, not enumerable (`length`, a mapped
/// object's `callee`).
const HIDDEN: Attrs = Attrs(Attrs::WRITABLE.0 | Attrs::CONFIGURABLE.0);

/// The parameter map of mapped arguments object `o`.
fn param_map<'a>(nogc: NoGc<'a>, o: Gc<'_, Object>) -> Option<Gc<'a, Elements>> {
    if nogc.read_u64(o, 0) & object::ARGS_MAP == 0 {
        return None;
    }
    nogc.read_ref(o, object::internal_word(nogc, o))
}

/// Ends the aliasing of parameter `index` with element `index` of mapped
/// arguments object `o`, if it is mapped: the parameter keeps the
/// element's current value. Called before the element is removed
/// (§10.4.4.5 \[\[Delete\]\] step 4) and after it becomes non-writable
/// (§10.4.4.2 \[\[DefineOwnProperty\]\] step 7.b).
pub(crate) fn unmap(nogc: NoGc<'_>, o: Gc<'_, Object>, index: u32) {
    if param_map(nogc, o).is_some() {
        let v = elements::get_own(nogc, o, index).unwrap_or(Value::UNDEFINED);
        unmap_with(nogc, o, index, v);
    }
}

/// [`unmap`] when the element's value `v` is already at hand.
pub(crate) fn unmap_with(nogc: NoGc<'_>, o: Gc<'_, Object>, index: u32, v: Value) {
    let Some(map) = param_map(nogc, o) else {
        return;
    };
    if elements::dense_bits(nogc, map, index) != Some(Value::UNINITIALIZED.to_bits()) {
        return;
    }
    elements::write_dense(nogc, map, index, v);
}

impl Interp<'_, '_> {
    /// CreateUnmappedArgumentsObject (§10.4.4.6) or
    /// CreateMappedArgumentsObject (§10.4.4.7) for the running function,
    /// which must not have written its parameter registers yet.
    pub(crate) fn create_arguments(&mut self, mapped: bool) -> Completion {
        let (callee, args, params) = self.frame_arguments();
        let tables = &mut *self.tables;
        let intr = self.intrinsics;
        let thrower = intr
            .throw_type_error
            .as_ref()
            .expect("made with the intrinsics");
        let made = self.s.scope(|n| -> Result<u32, ()> {
            let oom = |_| ();
            // Root every argument first: allocation below may collect.
            let mut rooted_args = Vec::with_capacity(args.len());
            for &a in &args {
                rooted_args.push(rooted(n, a).ok_or(())?);
            }
            let callee = rooted(n, callee).ok_or(())?;
            // Step 2 (both): an ordinary object (with a parameter map
            // when mapped) whose prototype is %Object.prototype%.
            let proto = n.root(intr.object_prototype.get(n.nogc()));
            let obj = if mapped {
                let o = object::new_function_object(n, tables, proto, INLINE, object::ARGS_MAP)
                    .map_err(oom)?
                    .bind(n.nogc());
                let o = n.root(o);
                let map = elements::new_holes(n, params).map_err(oom)?.bind(n.nogc());
                let nogc = n.nogc();
                // §10.4.4.7 steps 15-17: parameters with an argument are
                // mapped (holes); the rest are not.
                for i in (args.len() as u32).min(params)..params {
                    elements::write_dense(nogc, map, i, Value::UNDEFINED);
                }
                let obj = o.get(nogc);
                nogc.write_ref(obj, object::internal_word(nogc, obj), Some(map));
                o
            } else {
                let o = object::new_object(n, tables, Some(proto), INLINE)
                    .map_err(oom)?
                    .bind(n.nogc());
                n.root(o)
            };
            // Unmapped step 4, mapped step 15: `length`.
            let length = Value::number(args.len() as f64);
            let key = n.root(intr.length.get(n.nogc()));
            let ok = object::define(n, obj, key, RootedValue::Primitive(length), HIDDEN);
            if ok != Ok(true) {
                return Err(());
            }
            // Unmapped steps 5-6, mapped steps 16-17: the elements, in a
            // dense store of exactly their number when it may be dense.
            let argc = args.len() as u32;
            if argc <= elements::DENSE_LIMIT {
                let store = elements::new_holes(n, argc).map_err(oom)?.bind(n.nogc());
                let nogc = n.nogc();
                nogc.write_ref(obj.get(nogc), object::ELEMENTS, Some(store));
                for (i, v) in rooted_args.into_iter().enumerate() {
                    let (bits, referent) = v.resolve(nogc);
                    elements::write_dense_bits(nogc, store, i as u32, bits, referent);
                }
            } else {
                for (i, v) in rooted_args.into_iter().enumerate() {
                    if elements::set(n, obj, i as u32, v) != Ok(true) {
                        return Err(());
                    }
                }
            }
            // Unmapped step 7, mapped step 20: @@iterator is
            // %Array.prototype.values% (task 1.12c).
            if let (Some(iters), Some(syms)) = (&intr.iterators, &intr.symbols) {
                let nogc = n.nogc();
                let sym = syms.well_known[crate::builtins::WellKnown::Iterator as usize].get(nogc);
                let key = n.root(crate::symbol::key_cell(sym));
                let values = RootedValue::Object(n.root(iters.array_values.get(n.nogc())));
                if object::define_property(n, obj, key, Descriptor::data(values, HIDDEN))
                    != Ok(true)
                {
                    return Err(());
                }
            }
            // Unmapped step 8: `callee` throws; mapped step 21: `callee`
            // is the function.
            let callee_key = n.root(intr.callee.get(n.nogc()));
            let desc = if mapped {
                Descriptor::data(callee, HIDDEN)
            } else {
                let t = RootedValue::Object(n.root(thrower.get(n.nogc())));
                Descriptor::accessor(t, t, Attrs(0))
            };
            if object::define_property(n, obj, callee_key, desc) != Ok(true) {
                return Err(());
            }
            object::set_arguments(n.nogc(), obj.get(n.nogc()));
            Ok(obj.get(n.nogc()).offset())
        });
        match made {
            Ok(o) => Ok(Value::object(HeapRef(o))),
            Err(()) => Err(self.out_of_memory()),
        }
    }

    /// `LoadMappedParam`: parameter `index`'s value, from element `index`
    /// while it is mapped, else from the parameter map.
    pub(crate) fn load_mapped_param(&mut self, args: Value, index: u32) -> Completion {
        let nogc = self.s.nogc();
        let Some(o) = cell_of::<Object>(nogc, args, CellKind::Object) else {
            return self.fail();
        };
        let Some(map) = param_map(nogc, o) else {
            return self.fail();
        };
        match elements::dense_bits(nogc, map, index) {
            None => self.fail(),
            Some(bits) if bits == Value::UNINITIALIZED.to_bits() => {
                // A mapped element is never missing: only a delete removes
                // one, and that unmaps it first.
                Ok(elements::get_own(nogc, o, index).unwrap_or(Value::UNDEFINED))
            }
            Some(bits) => Ok(Value::from_bits_checked(bits).expect("maps hold values")),
        }
    }

    /// `StoreMappedParam`: writes parameter `index`, into element `index`
    /// while it is mapped (§10.4.4.4 \[\[Set\]\] seen from the binding:
    /// MakeArgSetter), else into the parameter map.
    pub(crate) fn store_mapped_param(
        &mut self,
        args: Value,
        index: u32,
        v: Value,
    ) -> Result<(), Thrown> {
        let nogc = self.s.nogc();
        let Some(o) = cell_of::<Object>(nogc, args, CellKind::Object) else {
            return self.fail();
        };
        let Some(map) = param_map(nogc, o) else {
            return self.fail();
        };
        match elements::dense_bits(nogc, map, index) {
            None => self.fail(),
            Some(bits) if bits == Value::UNINITIALIZED.to_bits() => {
                if elements::overwrite_own(nogc, o, index, v) {
                    Ok(())
                } else {
                    // Unreachable: see `load_mapped_param`.
                    self.fail()
                }
            }
            Some(_) => {
                elements::write_dense(nogc, map, index, v);
                Ok(())
            }
        }
    }
}
