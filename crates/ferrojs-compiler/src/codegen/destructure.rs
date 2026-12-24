//! Destructuring (task 1.12c, D-126): binding patterns in `var`, `let`
//! and `const` declarations, catch clauses and parameters, and
//! assignment patterns (ECMA-262 §8.6.2 BindingInitialization, §8.6.3
//! IteratorBindingInitialization, §14.3.3 and §13.15.5 Destructuring
//! Assignment).
//!
//! An array pattern runs the iterator protocol with the `GetIterator`,
//! `IteratorStep` and `IteratorRest` ops, keeping the Iterator Record
//! and its `done` flag in three temporaries. Its element code is covered
//! by an exception handler that closes the iterator (unless `done`) and
//! rethrows: IteratorClose with a throw completion. When the pattern
//! finishes normally, `IteratorClose` closes an iterator that isn't done.
//!
//! An object pattern checks RequireObjectCoercible, then reads each
//! property with the property-get ops. A rest property copies the
//! remaining own enumerable properties (`CopyDataProperties`), with the
//! keys already used collected in an array as they are evaluated.

use super::*;

/// How a binding pattern's names are written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum BindKind {
    /// A `var` declaration: PutValue of the name's binding.
    Var,
    /// `let`, `const`, a catch or function parameter:
    /// InitializeReferencedBinding.
    Init,
}

/// One element of an array pattern, binding or assignment.
#[derive(Clone, Copy)]
enum Element<'b, 'a> {
    Binding(&'b BindingPattern<'a>),
    Assign(&'b AssignmentTargetMaybeDefault<'a>),
}

/// Where one value of a pattern goes, with its default, once any
/// reference it needs has been evaluated.
enum Dest<'b, 'a> {
    /// A binding pattern (an identifier or a nested pattern).
    Binding(&'b BindingPattern<'a>, BindKind),
    /// An identifier assignment target, its reference resolved.
    Name(Target, &'b IdentifierReference<'a>),
    /// A parenthesized identifier target: no NamedEvaluation.
    Unnamed(Target),
    /// A property assignment target, its object and key evaluated.
    Property(PropRef),
    /// A nested assignment pattern.
    Pattern(&'b AssignmentTargetPattern<'a>),
}

impl Gen<'_> {
    /// Binds pattern `p` to the value in `v` (BindingInitialization).
    /// `v` must be a register the pattern's stores can't change: a
    /// temporary.
    pub(super) fn bind_pattern(
        &mut self,
        p: &BindingPattern<'_>,
        v: Reg,
        kind: BindKind,
    ) -> CResult<()> {
        match p {
            BindingPattern::BindingIdentifier(id) => self.bind_identifier(id, v, kind),
            BindingPattern::AssignmentPattern(a) => {
                // Only inside patterns: a default for the value.
                let t = self.temp()?;
                self.asm.mov(t, v);
                self.default_value(t, &a.right, binding_name(&a.left))?;
                self.bind_pattern(&a.left, t, kind)?;
                self.free(t);
                Ok(())
            }
            BindingPattern::ObjectPattern(o) => self.object_binding(o, v, kind),
            BindingPattern::ArrayPattern(a) => {
                let elements: Vec<Option<Element<'_, '_>>> = a
                    .elements
                    .iter()
                    .map(|e| e.as_ref().map(Element::Binding))
                    .collect();
                let rest = a.rest.as_ref().map(|r| RestOf::Binding(&r.argument, kind));
                self.array_destructure(v, &elements, rest, kind)
            }
        }
    }

    /// Writes `v` to the binding of `id`.
    fn bind_identifier(
        &mut self,
        id: &BindingIdentifier<'_>,
        v: Reg,
        kind: BindKind,
    ) -> CResult<()> {
        let sym = symbol_of(id);
        let home = self.scoping.symbol_scope_id(sym);
        if kind == BindKind::Init {
            self.init_binding(sym, home, v);
            self.initialized.insert(sym);
            return Ok(());
        }
        if self.catch_names.iter().any(|n| n == id.name.as_str()) {
            // Annex B.3.4: the initializer assigns the catch parameter.
            return unsupported("`var` redeclaring a catch parameter", id.span);
        }
        match self.locate(sym, home, id.span)? {
            Loc::Reg(r) if r != v => self.asm.mov(r, v),
            Loc::Reg(_) => {}
            Loc::Env(slot) => self.asm.store_env(slot, v),
            Loc::Global { name, .. } if self.strict() => self.asm.store_name_strict(name, v),
            Loc::Global { name, .. } => self.asm.store_name(name, v),
            Loc::Mapped { func, index } => self.store_mapped(func, index, v)?,
        }
        Ok(())
    }

    /// `v = v === undefined ? init : v`, naming an anonymous function
    /// `init` after `name` (NamedEvaluation).
    fn default_value(&mut self, v: Reg, init: &Expression<'_>, name: Option<&str>) -> CResult<()> {
        let skip = self.asm.new_label();
        let t = self.temp()?;
        self.asm.load_undefined(t);
        self.asm.strict_equal(t, v, t);
        self.asm.jump_if_false(t, skip);
        self.free(t);
        self.property_value(init, name, false, v)?;
        self.asm.bind(skip);
        Ok(())
    }

    /// Destructuring assignment of the value in `v` to pattern `p`
    /// (§13.15.5.2). `v` must be a temporary.
    pub(super) fn assign_pattern(
        &mut self,
        p: &AssignmentTargetPattern<'_>,
        v: Reg,
    ) -> CResult<()> {
        match p {
            AssignmentTargetPattern::ObjectAssignmentTarget(o) => self.object_assign(o, v),
            AssignmentTargetPattern::ArrayAssignmentTarget(a) => {
                let elements: Vec<Option<Element<'_, '_>>> = a
                    .elements
                    .iter()
                    .map(|e| e.as_ref().map(Element::Assign))
                    .collect();
                let rest = a.rest.as_ref().map(|r| RestOf::Assign(&r.target));
                self.array_destructure(v, &elements, rest, BindKind::Init)
            }
        }
    }

    /// Evaluates the reference of assignment target `t` (the object and
    /// key of a property, nothing for a name) before its value is read.
    fn assign_dest<'b, 'a>(&mut self, t: &'b AssignmentTarget<'a>) -> CResult<Dest<'b, 'a>> {
        if let Some(p) = t.as_assignment_target_pattern() {
            return Ok(Dest::Pattern(p));
        }
        if t.as_simple_assignment_target()
            .and_then(|s| self.call_target(s))
            .is_some()
        {
            // `[f()] = …` in sloppy code (D-045).
            return unsupported("assignment to a call in a pattern", t.span());
        }
        if let Some(m) = t.as_member_expression() {
            // Later code may assign locals the reference reads.
            return Ok(Dest::Property(self.prop_ref(m, true)?));
        }
        match t {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                Ok(Dest::Name(self.write_target(id)?, id))
            }
            _ => unsupported("this assignment target", t.span()),
        }
    }

    /// [`Gen::assign_dest`] for a target with a default: a parenthesized
    /// identifier (`(a) = f`) is not an IdentifierRef, so NamedEvaluation
    /// doesn't name the default (oxc drops the parentheses: the target
    /// then starts after the element).
    fn assign_dest_named<'b, 'a>(
        &mut self,
        d: &'b AssignmentTargetWithDefault<'a>,
    ) -> CResult<Dest<'b, 'a>> {
        let dest = self.assign_dest(&d.binding)?;
        Ok(match dest {
            Dest::Name(t, id) if id.span.start != d.span.start => Dest::Unnamed(t),
            other => other,
        })
    }

    /// Stores `v` (a temporary) in `dest` and releases what it holds.
    fn store_dest(&mut self, dest: Dest<'_, '_>, v: Reg) -> CResult<()> {
        match dest {
            Dest::Binding(p, kind) => self.bind_pattern(p, v, kind),
            Dest::Name(t, _) | Dest::Unnamed(t) => self.store_reg(t, v),
            Dest::Property(r) => {
                self.set_prop(&r, v)?;
                self.release_ref(r);
                Ok(())
            }
            Dest::Pattern(p) => self.assign_pattern(p, v),
        }
    }

    /// The name NamedEvaluation gives an anonymous function stored in
    /// `dest`.
    fn dest_name<'d>(dest: &'d Dest<'_, '_>) -> Option<&'d str> {
        match dest {
            Dest::Binding(p, _) => binding_name(p),
            Dest::Name(_, id) => Some(id.name.as_str()),
            Dest::Unnamed(_) | Dest::Property(_) | Dest::Pattern(_) => None,
        }
    }

    /// An array pattern of `v` (IteratorBindingInitialization,
    /// IteratorDestructuringAssignmentEvaluation).
    fn array_destructure(
        &mut self,
        v: Reg,
        elements: &[Option<Element<'_, '_>>],
        rest: Option<RestOf<'_, '_>>,
        kind: BindKind,
    ) -> CResult<()> {
        // The Iterator Record and its [[Done]].
        let iter = self.temp()?;
        let next = self.temp()?;
        let done = self.temp()?;
        let exception = self.temp()?;
        self.asm.get_iterator(iter, next, v);
        self.asm.load_false(done);
        let saved = self.save_env()?;
        let (start, end, handler, after) = (
            self.asm.new_label(),
            self.asm.new_label(),
            self.asm.new_label(),
            self.asm.new_label(),
        );
        self.asm.bind(start);
        // A generator's `return` resume inside the elements closes the
        // iterator too (task 1.12f).
        self.open_iterators.push((iter, done));
        for e in elements {
            let Some(e) = e else {
                // An elision: IteratorStep, the value not read.
                self.asm.iterator_skip(iter, next, done);
                continue;
            };
            // The target's reference first, then the step, then the
            // default, then the store.
            let (dest, init) = match *e {
                Element::Binding(BindingPattern::AssignmentPattern(a)) => {
                    (Dest::Binding(&a.left, kind), Some(&a.right))
                }
                Element::Binding(p) => (Dest::Binding(p, kind), None),
                Element::Assign(AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(d)) => {
                    (self.assign_dest_named(d)?, Some(&d.init))
                }
                Element::Assign(t) => {
                    let t = t.as_assignment_target().expect("not a default");
                    (self.assign_dest(t)?, None)
                }
            };
            let val = self.temp()?;
            self.asm.iterator_step(val, iter, next, done);
            if let Some(init) = init {
                self.default_value(val, init, Self::dest_name(&dest))?;
            }
            self.store_dest_after(dest, val)?;
        }
        if let Some(rest) = rest {
            let dest = match rest {
                RestOf::Binding(p, kind) => Dest::Binding(p, kind),
                RestOf::Assign(t) => self.assign_dest(t)?,
            };
            let val = self.temp()?;
            self.asm.iterator_rest(val, iter, next, done);
            self.store_dest_after(dest, val)?;
        }
        self.open_iterators.pop();
        self.asm.bind(end);
        // A normal completion: IteratorClose unless done.
        self.asm.iterator_close(iter, done);
        self.asm.jump(after);
        self.handlers.push((start, end, handler, exception));
        // A throw completion: IteratorClose unless done, then rethrow.
        self.asm.bind(handler);
        if let Some(saved) = saved {
            self.asm.set_env(saved);
        }
        self.asm.iterator_close_on_throw(iter, done);
        self.asm.throw(exception);
        self.asm.bind(after);
        if let Some(saved) = saved {
            self.free(saved);
        }
        self.free(exception);
        self.free(done);
        self.free(next);
        self.free(iter);
        Ok(())
    }

    /// [`Gen::store_dest`] for a value in temporary `val` allocated after
    /// the destination's own temporaries: frees `val` first.
    fn store_dest_after(&mut self, dest: Dest<'_, '_>, val: Reg) -> CResult<()> {
        match dest {
            Dest::Property(r) => {
                self.set_prop(&r, val)?;
                self.free(val);
                self.release_ref(r);
                Ok(())
            }
            dest => {
                self.store_dest(dest, val)?;
                self.free(val);
                Ok(())
            }
        }
    }

    /// An object binding pattern of `v`
    /// (§14.3.3.1 PropertyBindingInitialization, RestBindingInitialization).
    fn object_binding(&mut self, o: &ObjectPattern<'_>, v: Reg, kind: BindKind) -> CResult<()> {
        self.asm.require_object_coercible(v);
        let excluded = self.excluded_keys(o.rest.is_some())?;
        for p in &o.properties {
            let key = self.pattern_key(&p.key, p.computed, excluded)?;
            let (target, init) = match &p.value {
                BindingPattern::AssignmentPattern(a) => (&a.left, Some(&a.right)),
                other => (other, None),
            };
            let val = self.temp()?;
            self.get_pattern_key(val, v, &key)?;
            if let Some(init) = init {
                self.default_value(val, init, binding_name(target))?;
            }
            self.bind_pattern(target, val, kind)?;
            self.free(val);
            self.release_key(key);
        }
        if let (Some(rest), Some(x)) = (&o.rest, excluded) {
            let val = self.temp()?;
            self.asm.copy_data_properties(val, v, x);
            self.bind_pattern(&rest.argument, val, kind)?;
            self.free(val);
        }
        if let Some(x) = excluded {
            self.free(x);
        }
        Ok(())
    }

    /// An object assignment pattern of `v` (§13.15.5.3
    /// PropertyDestructuringAssignmentEvaluation, §13.15.5.4
    /// RestDestructuringAssignmentEvaluation).
    fn object_assign(&mut self, o: &ObjectAssignmentTarget<'_>, v: Reg) -> CResult<()> {
        self.asm.require_object_coercible(v);
        let excluded = self.excluded_keys(o.rest.is_some())?;
        for p in &o.properties {
            match p {
                AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(p) => {
                    // `{ x }` / `{ x = init }`: the name is the key.
                    let name = p.binding.name.as_str();
                    let key = self.pattern_key_name(name, excluded)?;
                    let t = self.write_target(&p.binding)?;
                    let val = self.temp()?;
                    self.get_pattern_key(val, v, &key)?;
                    if let Some(init) = &p.init {
                        self.default_value(val, init, Some(name))?;
                    }
                    self.store_reg(t, val)?;
                    self.free(val);
                    self.release_key(key);
                }
                AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                    let key = self.pattern_key(&p.name, p.computed, excluded)?;
                    let (dest, init) = match &p.binding {
                        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(d) => {
                            (self.assign_dest_named(d)?, Some(&d.init))
                        }
                        t => (
                            self.assign_dest(t.as_assignment_target().expect("not a default"))?,
                            None,
                        ),
                    };
                    let val = self.temp()?;
                    self.get_pattern_key(val, v, &key)?;
                    if let Some(init) = init {
                        self.default_value(val, init, Self::dest_name(&dest))?;
                    }
                    self.store_dest_after(dest, val)?;
                    self.release_key(key);
                }
            }
        }
        if let (Some(rest), Some(x)) = (&o.rest, excluded) {
            let dest = self.assign_dest(&rest.target)?;
            let val = self.temp()?;
            self.asm.copy_data_properties(val, v, x);
            self.store_dest_after(dest, val)?;
        }
        if let Some(x) = excluded {
            self.free(x);
        }
        Ok(())
    }

    /// With a rest property: a new array for the keys the pattern uses.
    fn excluded_keys(&mut self, rest: bool) -> CResult<Option<Reg>> {
        if !rest {
            return Ok(None);
        }
        let x = self.temp()?;
        self.asm.new_array(x, Count(0));
        Ok(Some(x))
    }

    /// Evaluates a pattern property's key (and records it in `excluded`).
    fn pattern_key(
        &mut self,
        key: &PropertyKey<'_>,
        computed: bool,
        excluded: Option<Reg>,
    ) -> CResult<PropKey> {
        if !computed {
            let name = self.literal_key(key)?;
            return self.pattern_key_name(&name, excluded);
        }
        let e = key
            .as_expression()
            .expect("a computed key is an expression");
        let k = self.temp()?;
        self.expr_to(e, k)?;
        // ToPropertyKey now (§13.2.5.4), before an assignment target's
        // reference is evaluated; the get and a rest property use the
        // converted key.
        self.asm.to_property_key(k, k);
        if let Some(x) = excluded {
            self.asm.array_push(x, k);
        }
        Ok(PropKey::Keyed(Operand { reg: k, temp: true }))
    }

    /// A pattern property's static key `name` (recorded in `excluded`).
    fn pattern_key_name(&mut self, name: &str, excluded: Option<Reg>) -> CResult<PropKey> {
        let c = self.string_const(name)?;
        if let Some(x) = excluded {
            let k = self.temp()?;
            self.asm.load_const(k, c);
            self.asm.array_push(x, k);
            self.free(k);
        }
        Ok(PropKey::Named(c))
    }

    /// `dst = obj[key]` (GetV).
    fn get_pattern_key(&mut self, dst: Reg, obj: Reg, key: &PropKey) -> CResult<()> {
        let r = PropRef {
            obj: Operand {
                reg: obj,
                temp: false,
            },
            key: *key,
        };
        self.get_prop(dst, &r)
    }

    fn release_key(&mut self, key: PropKey) {
        if let PropKey::Keyed(k) = key {
            self.release(k);
        }
    }
}

/// An array pattern's rest element.
#[derive(Clone, Copy)]
enum RestOf<'b, 'a> {
    Binding(&'b BindingPattern<'a>, BindKind),
    Assign(&'b AssignmentTarget<'a>),
}

/// The name of a binding pattern that is an identifier.
fn binding_name<'p>(p: &'p BindingPattern<'_>) -> Option<&'p str> {
    match p {
        BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

/// The identifiers a binding pattern binds, in order.
pub(super) fn bound_identifiers<'b, 'a>(
    p: &'b BindingPattern<'a>,
) -> Vec<&'b BindingIdentifier<'a>> {
    p.get_binding_identifiers()
}
