//! Classes in the interpreter (task 1.12e, D-105 to D-108): class
//! constructors and prototypes (ClassDefinitionEvaluation), class
//! elements, `super` property access with `this` as the receiver,
//! `super()` (a construct with the running `new.target`), and the
//! result check of derived constructors.
//!
//! A class constructor is a closure whose template has a
//! [`ClassKind`]: calling one without `new` is a `TypeError`. A derived
//! constructor's frame starts with `this` holding the TDZ marker until
//! `super()` binds it ([`Interp::bind_this`]). Home objects live in the
//! class environment (see the compiler's `codegen/class.rs`), so function
//! objects are unchanged.

use super::*;

impl Interp<'_, '_> {
    /// The arguments of call site `site`: its registers, or the running
    /// frame's own (`forward`).
    pub(super) fn site_args(&self, site: CallSite) -> Vec<Value> {
        if site.forward {
            self.frame_args()
        } else {
            (0..site.argc.0)
                .map(|i| self.reg(Reg(site.args.0 + i)))
                .collect()
        }
    }

    /// The running frame's arguments: the parameter registers, then the
    /// extra arguments above the registers.
    fn frame_args(&self) -> Vec<Value> {
        let argc = self.slot(ARGC) as u32;
        let t = self.template();
        let (params, regs) = (t.params, t.limits.registers);
        (0..argc)
            .map(|i| {
                if i < params {
                    self.reg(Reg(i))
                } else {
                    Value::from_bits_checked(self.slot(HEADER + regs + (i - params)))
                        .unwrap_or(Value::UNDEFINED)
                }
            })
            .collect()
    }

    /// \[\[Construct\]\] steps 10.c–14 for a derived constructor that
    /// returned `v`, which isn't an object: `undefined` gives the bound
    /// `this` (a `ReferenceError` if `super()` never ran), anything else
    /// is a `TypeError`.
    pub(super) fn derived_result(&mut self, v: Value) -> Completion {
        if !v.is_undefined() {
            return Err(self.error(ErrorKind::DerivedReturn));
        }
        let this = self.this_value();
        if this.is_uninitialized() {
            return Err(self.error(ErrorKind::UninitializedBinding));
        }
        Ok(this)
    }

    /// Pops the running frame without a result (a throw from
    /// \[\[Construct\]\] after the body finished).
    pub(super) fn pop_frame(&mut self) {
        let caller = self.slot(CALLER_FP);
        self.fp = caller as u32;
        self.tmpl = self
            .template_of(Value::from_bits_checked(self.slot(CALLEE)).expect("callee"))
            .expect("a caller frame runs a function");
        self.stack.top.set(self.frame_end());
    }

    /// IsConstructor for a value.
    fn is_constructor(&self, v: Value) -> bool {
        match self.template_of(v) {
            Some(t) => self.templates[t as usize].constructor,
            None => builtin_of(self.s.nogc(), v).is_some_and(Builtin::is_constructor),
        }
    }

    /// ClassDefinitionEvaluation steps 6–8 and 14–17: the prototype
    /// (inheriting from the heritage's `prototype`) and the constructor
    /// (a closure of nested function `f` over the current environment,
    /// inheriting from the heritage), linked by `prototype` and
    /// `constructor`.
    pub(super) fn create_class(
        &mut self,
        f: Func,
        parent: Value,
        heritage: bool,
    ) -> Result<(Value, Value), Thrown> {
        let t = self.template().functions[f.0 as usize];
        let nogc = self.s.nogc();
        let intr = self.intrinsics;
        let function_prototype = intr.function_prototype.get(nogc).offset();
        // Steps 6–7: protoParent and constructorParent.
        let (proto_parent, ctor_parent) = if !heritage {
            (
                Some(intr.object_prototype.get(nogc).offset()),
                function_prototype,
            )
        } else if parent.is_null() {
            (None, function_prototype)
        } else {
            // Step 7.f: IsConstructor.
            if !self.is_constructor(parent) {
                return Err(self.error(ErrorKind::BadHeritage));
            }
            let nogc = self.s.nogc();
            let c = cell_of::<Object>(nogc, parent, CellKind::Object).expect("a function");
            // Step 7.g.i: Get(superclass, "prototype").
            let p = match object::get(nogc, c, intr.prototype.get(nogc)) {
                object::Got::Value(p) => p,
                // A getter can only be inherited from a built-in, and
                // none has one yet.
                object::Got::Getter(_) => return self.fail(),
            };
            let prototype: Vec<u16> = "prototype".encode_utf16().collect();
            if p.is_undefined() && missing_builtin(nogc, parent, &prototype) {
                return self.fail();
            }
            // Step 7.g.ii: an object or null.
            let pp = if p.is_null() {
                None
            } else {
                match cell_of::<Object>(nogc, p, CellKind::Object) {
                    Some(o) => Some(o.offset()),
                    None => return Err(self.error(ErrorKind::BadHeritage)),
                }
            };
            (pp, c.offset())
        };
        let tmpl = &self.templates[t as usize];
        let (length, name_atom) = (tmpl.length, tmpl.name_atom);
        let tables = &mut *self.tables;
        let (stack, fp) = (self.stack, self.fp);
        let made = self.s.scope(|n| -> Result<(u32, u32), ()> {
            let oom = |_| ();
            let nogc = n.nogc();
            let pp = proto_parent.map(|o| n.root(nogc.handle::<Object>(o).expect("a live object")));
            let cp = n.root(nogc.handle::<Object>(ctor_parent).expect("a live object"));
            // Step 8: the prototype.
            let proto = object::new_object(n, tables, pp, object::DEFAULT_INLINE)
                .map_err(oom)?
                .bind(n.nogc());
            let proto = n.root(proto);
            // Steps 14–15: the constructor, over the class environment
            // (read after the allocations; the frame roots it).
            let c = object::new_function_object(n, tables, cp, FUNCTION_INLINE, object::CLOSURE)
                .map_err(oom)?
                .bind(n.nogc());
            let nogc = n.nogc();
            let at = object::internal_word(nogc, c);
            nogc.write_u32(c, at, t);
            let env = match Value::from_bits_checked(stack.get(fp + ENV)).map(Value::kind) {
                Some(Kind::Object(HeapRef(e))) => e,
                _ => 0,
            };
            nogc.write_ref(c, at + 4, nogc.handle::<EnvCell>(env));
            let c = n.root(c);
            let key = n.root(intr.length.get(n.nogc()));
            let length = Value::from_i32(i32::try_from(length).unwrap_or(i32::MAX));
            define_fixed(n, c, key, RootedValue::Primitive(length))?;
            let key = n.root(intr.name.get(n.nogc()));
            let name = rooted(n, name_atom).ok_or(())?;
            define_fixed(n, c, key, name)?;
            // Step 16 (MakeConstructor with writablePrototype false) and
            // step 17 (the prototype's `constructor`).
            let key = n.root(intr.prototype.get(n.nogc()));
            if object::define(n, c, key, RootedValue::Object(proto), Attrs(0)) != Ok(true) {
                return Err(());
            }
            let key = n.root(intr.constructor.get(n.nogc()));
            let attrs = Attrs(Attrs::WRITABLE.0 | Attrs::CONFIGURABLE.0);
            if object::define(n, proto, key, RootedValue::Object(c), attrs) != Ok(true) {
                return Err(());
            }
            let nogc = n.nogc();
            Ok((c.get(nogc).offset(), proto.get(nogc).offset()))
        });
        match made {
            Ok((c, p)) => Ok((Value::object(HeapRef(c)), Value::object(HeapRef(p)))),
            Err(()) => Err(self.out_of_memory()),
        }
    }

    /// Defines class element `f` on `obj` under `key` (`kind`: see the
    /// `DefineMethod` op). Methods, getters and setters are not
    /// enumerable (DefineMethodProperty, ECMA-262 §15.4.4, §15.4.5);
    /// fields are CreateDataPropertyOrThrow (DefineField). A refusal is a
    /// `TypeError` (DefinePropertyOrThrow).
    pub(super) fn define_method(
        &mut self,
        obj: Value,
        key: Value,
        f: Value,
        kind: i32,
    ) -> Result<(), Thrown> {
        let key = self.key(key)?;
        let Base::Object(_) = self.base(obj) else {
            return self.fail();
        };
        let units = match key {
            Key::Name(units) => units,
            // A field under an index key: an element with the default
            // attributes. The elements store holds no other attributes
            // and no accessors yet (D-040).
            Key::Index(i) if kind & 3 == 3 && kind & 4 == 0 => {
                return match self.put(obj, Key::Index(i), f, true)? {
                    SetResult::Done(true) => Ok(()),
                    _ => Err(self.error(ErrorKind::PropertyRefused)),
                };
            }
            Key::Index(_) => return self.fail(),
        };
        let tables = &mut *self.tables;
        let intr = self.intrinsics;
        let done = self.s.scope(|n| {
            let nogc = n.nogc();
            let o = n.root(cell_of::<Object>(nogc, obj, CellKind::Object).expect("checked above"));
            if kind & 4 != 0 {
                // SetFunctionName with the key (and a get/set prefix).
                if let Some(fo) = cell_of::<Object>(nogc, f, CellKind::Object) {
                    let fo = n.root(fo);
                    let prefix = match kind & 3 {
                        1 => "get ",
                        2 => "set ",
                        _ => "",
                    };
                    let mut name: Vec<u16> = prefix.encode_utf16().collect();
                    name.extend_from_slice(&units);
                    let nm = string::atom_units(n, tables, &name)?.bind(n.nogc());
                    let nm = n.root(nm);
                    let key = n.root(intr.name.get(n.nogc()));
                    let desc = Descriptor {
                        value: Some(RootedValue::String(nm)),
                        writable: Some(false),
                        enumerable: Some(false),
                        configurable: Some(true),
                        ..Descriptor::default()
                    };
                    if !object::define_property(n, fo, key, desc)? {
                        return Ok(false);
                    }
                }
            }
            let Some(fv) = rooted(n, f) else {
                return Ok(false);
            };
            let k = string::atom_units(n, tables, &units)?.bind(n.nogc());
            let k = n.root(k);
            match kind & 3 {
                0 => object::define(
                    n,
                    o,
                    k,
                    fv,
                    Attrs(Attrs::WRITABLE.0 | Attrs::CONFIGURABLE.0),
                ),
                3 => object::define(n, o, k, fv, Attrs::DEFAULT),
                half => {
                    let desc = Descriptor {
                        get: (half == 1).then_some(fv),
                        set: (half == 2).then_some(fv),
                        enumerable: Some(false),
                        configurable: Some(true),
                        ..Descriptor::default()
                    };
                    object::define_property(n, o, k, desc)
                }
            }
        });
        match done {
            Ok(true) => Ok(()),
            Ok(false) => Err(self.error(ErrorKind::PropertyRefused)),
            Err(_) => Err(self.out_of_memory()),
        }
    }

    /// \[\[GetPrototypeOf\]\] of an ordinary object.
    pub(super) fn get_prototype_of(&mut self, v: Value) -> Completion {
        let nogc = self.s.nogc();
        let Some(o) = cell_of::<Object>(nogc, v, CellKind::Object) else {
            return self.fail();
        };
        Ok(object::prototype(nogc, o).map_or(Value::NULL, |p| Value::object(HeapRef(p.offset()))))
    }

    /// The object `super` properties are looked up on: \[\[GetPrototypeOf\]\]
    /// of home object `home` (GetSuperBase); a `TypeError` for `null`
    /// (the property reference's base is converted with ToObject).
    fn super_base(&mut self, home: Value) -> Result<u32, Thrown> {
        let nogc = self.s.nogc();
        let Some(h) = cell_of::<Object>(nogc, home, CellKind::Object) else {
            return self.fail();
        };
        match object::prototype(nogc, h) {
            Some(p) => Ok(p.offset()),
            None => Err(self.error(ErrorKind::NullishBase)),
        }
    }

    /// `super[key]`: \[\[Get\]\] on the home object's prototype with `this`
    /// as the receiver (a getter is called with `this`).
    pub(super) fn get_super(&mut self, home: Value, key: Value, this: Value) -> Access {
        let key = self.key(key)?;
        let base = self.super_base(home)?;
        let nogc = self.s.nogc();
        let b = nogc.handle::<Object>(base).expect("a live object");
        let base_value = Value::object(HeapRef(base));
        let units = match key {
            Key::Index(i) => return Ok(elements::get(nogc, b, i)),
            Key::Name(units) => units,
        };
        if is_length(&units) && elements::is_array(nogc, b) {
            return Ok(Value::number(f64::from(elements::length(nogc, b))));
        }
        let found = self.find_atom(&units).and_then(|k| {
            let mut cur = Some(b);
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
            Some(PropertyValue::Accessor { get, .. }) if get.is_undefined() => Ok(Value::UNDEFINED),
            Some(PropertyValue::Accessor { get, .. }) => {
                self.pending = Some(PendingCall {
                    callee: get,
                    this,
                    arg: None,
                });
                Err(Detour::Call)
            }
            None if missing_builtin(nogc, base_value, &units) => Ok(self.fail()?),
            None => Ok(Value::UNDEFINED),
        }
    }

    /// `super[key] = v`: OrdinarySet on the home object's prototype with
    /// `this` as the receiver (ECMA-262 §10.1.9.2), in strict code (a
    /// refusal is a `TypeError`).
    pub(super) fn set_super(
        &mut self,
        home: Value,
        key: Value,
        v: Value,
        this: Value,
    ) -> Result<(), Detour> {
        let key = self.key(key)?;
        let base = self.super_base(home)?;
        let Key::Name(units) = key else {
            // Elements have no accessors or attributes yet: only the
            // receiver could matter, and that needs the general
            // OrdinarySet for indices.
            return Ok(self.fail()?);
        };
        if units.iter().copied().eq("__proto__".encode_utf16()) {
            // The Object.prototype accessor (1.13).
            return Ok(self.fail()?);
        }
        let nogc = self.s.nogc();
        let b = nogc.handle::<Object>(base).expect("a live object");
        let atom = self.find_atom(&units);
        // OrdinarySetWithOwnDescriptor on the base's chain.
        let found = atom.and_then(|k| {
            let mut cur = Some(b);
            while let Some(obj) = cur {
                if let Some(p) = object::get_own(nogc, obj, k) {
                    return Some(p);
                }
                cur = object::prototype(nogc, obj);
            }
            None
        });
        if found.is_none() && missing_builtin(nogc, Value::object(HeapRef(base)), &units) {
            return Ok(self.fail()?);
        }
        let refused = match found {
            Some((PropertyValue::Accessor { set, .. }, _)) => {
                if set.is_undefined() {
                    true
                } else {
                    self.pending = Some(PendingCall {
                        callee: set,
                        this,
                        arg: Some(v),
                    });
                    return Err(Detour::Call);
                }
            }
            Some((PropertyValue::Data(_), a)) => !a.contains(Attrs::WRITABLE),
            None => false,
        };
        if refused {
            return Err(self.error(ErrorKind::PropertyRefused).into());
        }
        // Steps 2.b–2.e: the receiver.
        let Base::Object(r) = self.base(this) else {
            return Err(self.error(ErrorKind::PropertyRefused).into());
        };
        let own = atom.and_then(|k| object::get_own(self.s.nogc(), r, k));
        let ok = match own {
            Some((PropertyValue::Accessor { .. }, _)) => false,
            Some((PropertyValue::Data(_), a)) if !a.contains(Attrs::WRITABLE) => false,
            // An own writable data property: its value changes.
            Some(_) => self.put(this, Key::Name(units), v, false)? == SetResult::Done(true),
            // CreateDataProperty.
            None => self.put(this, Key::Name(units), v, true)? == SetResult::Done(true),
        };
        if !ok {
            return Err(self.error(ErrorKind::PropertyRefused).into());
        }
        Ok(())
    }

    /// BindThisValue after `super()`: a `ReferenceError` if `this` is
    /// already bound.
    pub(super) fn bind_this(&mut self, v: Value) -> Result<(), Thrown> {
        if !self.this_value().is_uninitialized() {
            return Err(self.error(ErrorKind::ThisAlreadyBound));
        }
        self.set_slot(THIS, v.to_bits());
        Ok(())
    }
}
