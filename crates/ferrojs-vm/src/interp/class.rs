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
use crate::builtins::convert;
use crate::builtins::props::{self, PropDesc, PropKey};

impl Interp<'_, '_> {
    /// The running frame's arguments: the parameter registers, then the
    /// extra arguments above the registers.
    pub(super) fn frame_args(&self) -> Vec<Value> {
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
            // Step 7.g.i: Get(superclass, "prototype"), which can be a
            // getter (a bound function has none of its own).
            let prototype = self.intrinsics.prototype.get(self.s.nogc()).offset();
            let p = props::get(self, parent, PropKey::Name(prototype), parent)?;
            let nogc = self.s.nogc();
            let c = cell_of::<Object>(nogc, parent, CellKind::Object).expect("a function");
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
    /// `DefineMethod` op). Class methods, getters and setters are not
    /// enumerable (DefineMethodProperty, ECMA-262 §15.4.4, §15.4.5); an
    /// object literal's getters and setters (`kind & 8`) are;
    /// fields are CreateDataPropertyOrThrow (DefineField). A refusal is a
    /// `TypeError` (DefinePropertyOrThrow).
    pub(super) fn define_method(
        &mut self,
        obj: Value,
        key: Value,
        f: Value,
        kind: i32,
    ) -> Result<(), Thrown> {
        let key = convert::to_prop_key(self, key)?;
        let mark = self.temps_mark();
        let r = self.define_element(obj, key, f, kind);
        self.pop_temps(mark);
        r
    }

    fn define_element(
        &mut self,
        obj: Value,
        key: PropKey,
        f: Value,
        kind: i32,
    ) -> Result<(), Thrown> {
        // A symbol a computed key's `toString` made may live only here.
        props::keep_keys(self, &[key])?;
        if kind & 4 != 0 {
            self.set_function_name(f, key, kind & 3)?;
        }
        let desc = match kind & 3 {
            0 => PropDesc {
                value: Some(f),
                writable: Some(true),
                enumerable: Some(false),
                configurable: Some(true),
                ..PropDesc::default()
            },
            3 => PropDesc {
                value: Some(f),
                writable: Some(true),
                enumerable: Some(true),
                configurable: Some(true),
                ..PropDesc::default()
            },
            half => PropDesc {
                get: (half == 1).then_some(f),
                set: (half == 2).then_some(f),
                // An object literal's accessors are enumerable (`kind & 8`).
                enumerable: Some(kind & 8 != 0),
                configurable: Some(true),
                ..PropDesc::default()
            },
        };
        if props::define_own_property(self, obj, key, &desc)? {
            Ok(())
        } else {
            Err(self.error(ErrorKind::PropertyRefused))
        }
    }

    /// SetFunctionName(`f`, `key`, prefix) (ECMA-262 §10.2.9): `half` 1
    /// is "get", 2 "set".
    fn set_function_name(&mut self, f: Value, key: PropKey, half: i32) -> Result<(), Thrown> {
        let mut name: Vec<u16> = match half {
            1 => "get ",
            2 => "set ",
            _ => "",
        }
        .encode_utf16()
        .collect();
        let k = props::key_value(self, key)?;
        match crate::symbol::of_value(self.s.nogc(), k) {
            // Step 2. A symbol: "[description]", or "" without one.
            Some(sym) => {
                let d = crate::symbol::description(self.s.nogc(), sym);
                if let Some(d) = self.units(d) {
                    name.push(u16::from(b'['));
                    name.extend_from_slice(&d);
                    name.push(u16::from(b']'));
                }
            }
            None => name.extend(self.units(k).unwrap_or_default()),
        }
        let v = self.make_string(&name)?;
        props::keep(self, v)?;
        let key = PropKey::Name(self.intrinsics.name.get(self.s.nogc()).offset());
        let desc = PropDesc {
            value: Some(v),
            writable: Some(false),
            enumerable: Some(false),
            configurable: Some(true),
            ..PropDesc::default()
        };
        if props::define_own_property(self, f, key, &desc)? {
            Ok(())
        } else {
            Err(self.error(ErrorKind::PropertyRefused))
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

    /// ToObject of a super base (GetValue and PutValue, §6.2.5.5-6): a
    /// `TypeError` for `null`. The compiler reads the base when the
    /// reference is made (GetSuperBase), before the key is converted and
    /// before an assignment's right side.
    fn check_super_base(&mut self, base: Value) -> Result<(), Thrown> {
        match self.base(base) {
            Base::Object(_) => Ok(()),
            Base::Nullish => Err(self.error(ErrorKind::NullishBase)),
            _ => self.fail(),
        }
    }

    /// The property `key` found on `base` or up its prototype chain; a
    /// clean failure for a built-in property that doesn't exist yet
    /// ([`props::unfinished`]), missing or shadowed on `Object.prototype`.
    fn super_lookup(
        &mut self,
        base: Value,
        key: PropKey,
    ) -> Result<Option<(PropertyValue, Attrs)>, Thrown> {
        let op = self.intrinsics.object_prototype.get(self.s.nogc()).offset();
        let op = Value::object(HeapRef(op));
        let mut cur = base;
        let mut found = None;
        while !cur.is_null() {
            found = props::get_own_property(self, cur, key);
            if found.is_some() {
                break;
            }
            cur = props::prototype_value(self, cur);
        }
        if (found.is_none() || cur == op) && props::unfinished(self, base, key) {
            return self.fail();
        }
        Ok(found)
    }

    /// `super[key]`: \[\[Get\]\] on the super base with `this`
    /// as the receiver (a getter is called with `this`).
    pub(super) fn get_super(&mut self, base: Value, key: Value, this: Value) -> Access {
        self.check_super_base(base)?;
        // A name no atom exists for is on no object: reads don't intern
        // the keys they see.
        let key = convert::to_lookup_key(self, key)?;
        let Some(key) = key.key else {
            let nogc = self.s.nogc();
            let global = self.global_value();
            let units = key.name.unwrap_or_default();
            if builtins::unfinished_name(nogc, self.tables, self.intrinsics, global, base, &units) {
                return Ok(self.fail()?);
            }
            return Ok(Value::UNDEFINED);
        };
        match self.super_lookup(base, key)? {
            None => Ok(Value::UNDEFINED),
            Some((PropertyValue::Data(v), _)) => Ok(v),
            Some((PropertyValue::Accessor { get, .. }, _)) if get.is_undefined() => {
                Ok(Value::UNDEFINED)
            }
            Some((PropertyValue::Accessor { get, .. }, _)) => {
                self.pending = Some(PendingCall {
                    callee: get,
                    this,
                    arg: None,
                });
                Err(Detour::Call)
            }
        }
    }

    /// `super[key] = v`: OrdinarySet on the super base with
    /// `this` as the receiver (ECMA-262 §10.1.9.2), in strict code (a
    /// refusal is a `TypeError`).
    pub(super) fn set_super(
        &mut self,
        base: Value,
        key: Value,
        v: Value,
        this: Value,
    ) -> Result<(), Detour> {
        self.check_super_base(base)?;
        let key = convert::to_prop_key(self, key)?;
        // OrdinarySetWithOwnDescriptor on the base's chain.
        let refused = match self.super_lookup(base, key)? {
            Some((PropertyValue::Accessor { set, .. }, _)) => {
                if !set.is_undefined() {
                    self.pending = Some(PendingCall {
                        callee: set,
                        this,
                        arg: Some(v),
                    });
                    return Err(Detour::Call);
                }
                true
            }
            Some((PropertyValue::Data(_), a)) => !a.contains(Attrs::WRITABLE),
            None => false,
        };
        // Step 2.b: the receiver must be an object.
        if refused || !matches!(self.base(this), Base::Object(_)) {
            return Err(self.error(ErrorKind::PropertyRefused).into());
        }
        let mark = self.temps_mark();
        props::keep_keys(self, &[key])?;
        // Steps 2.c-e.
        let ok = match props::get_own_property(self, this, key) {
            Some((PropertyValue::Accessor { .. }, _)) => Ok(false),
            Some((PropertyValue::Data(_), a)) if !a.contains(Attrs::WRITABLE) => Ok(false),
            // An own writable data property: its value changes (an
            // array's `length` through ArraySetLength).
            Some(_) => props::set(self, this, key, v),
            None => props::create_data_property(self, this, key, v),
        };
        self.pop_temps(mark);
        if !ok? {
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
