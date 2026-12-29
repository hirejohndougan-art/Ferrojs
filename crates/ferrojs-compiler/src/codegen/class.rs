//! Classes (task 1.12e, D-105 to D-108): declarations and expressions,
//! constructors (base, derived and default), methods, getters and
//! setters (static or not), public fields (static or not, computed keys
//! included), static blocks, `super(...)` in derived constructors and
//! `super.x` / `super[k]` reads, calls and assignments in methods,
//! constructors, field initializers and static blocks.
//!
//! - **The class environment.** Every class evaluation pushes an
//!   environment for the class scope (ClassDefinitionEvaluation step 1).
//!   After the captured bindings of that scope (a class expression's own
//!   name) it holds synthetic slots, laid out in [`Layout`]: the home
//!   objects (the prototype for instance methods and the constructor, the
//!   constructor for static ones), the instance field initializer
//!   function, the inner name binding of a class declaration, and one
//!   slot per computed field key (evaluated once, at definition time).
//!   Methods and the constructor are closures over it, so `super` and the
//!   class's own name are environment reads, and function objects need no
//!   \[\[HomeObject\]\] field.
//! - **Fields** compile to synthetic methods: one function defines every
//!   instance field on `this` and is called by the constructor (a base
//!   constructor at entry, a derived one right after `super()` returns);
//!   each static field and static block is a function called once with
//!   `this` = the constructor, in order, after the class binding is
//!   initialized. These synthetic functions have no scope of their own in
//!   the semantic model: they are compiled with the class scope as their
//!   ("virtual") scope, and every reference in a field initializer is
//!   treated as captured ([`ClassScan::field_refs`]), so it is reached
//!   through the environment chain; so is the name of a class expression
//!   in a field initializer ([`ClassScan::field_decls`]).
//! - **Derived constructors** start with `this` uninitialized (the TDZ
//!   marker in the frame's `this` slot); `this` reads check it, `super()`
//!   binds it (`BindThis`), and the interpreter checks the constructor's
//!   result on return (\[\[Construct\]\] steps 10–14). They make no tail
//!   calls: a tail call would replace the frame whose result must be
//!   checked.
//!
//! Unsupported, refused cleanly: private names (`#x`), auto-accessors,
//! decorators, async methods (as for functions), spread in
//! `super(...)`, `this` in an arrow in a field initializer, `super` in arrows and in object literal methods,
//! `super.x++` and `delete super.x`.

use super::*;
use oxc_semantic::ReferenceId;

/// What kind of class constructor a function is (\[\[ConstructorKind\]\]
/// and \[\[IsClassConstructor\]\]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClassKind {
    /// Not a class constructor.
    #[default]
    None,
    /// A class without `extends`: `this` is made before the body runs.
    Base,
    /// A class with `extends`: `this` is bound by `super()`.
    Derived,
}

/// The synthetic slots of a class environment (absolute slot numbers,
/// after the scope's captured bindings).
#[derive(Clone, Copy, Debug)]
pub(super) struct Layout {
    /// Home object of instance methods and the constructor.
    home_proto: u32,
    /// Home object of static methods, fields and blocks.
    home_ctor: u32,
    /// The instance field initializer function.
    init: u32,
    /// A class declaration's inner (immutable) name binding.
    inner: Option<u32>,
    /// First computed field key slot.
    keys: u32,
    /// Synthetic slots in all.
    pub(super) extra: u32,
}

/// What a function compiled inside a class knows about it.
#[derive(Clone, Copy, Debug)]
pub(super) struct ClassCtx {
    /// The class scope (its environment holds the [`Layout`] slots).
    pub(super) scope: ScopeId,
    /// Static element: the home object is the constructor.
    pub(super) is_static: bool,
    /// The class constructor itself.
    pub(super) ctor: bool,
    /// The class has `extends`.
    pub(super) derived: bool,
    /// The class has instance fields.
    pub(super) has_fields: bool,
}

/// What the analysis needs to know about classes before it assigns
/// environment slots.
#[derive(Default)]
pub(super) struct ClassScan {
    /// References inside field initializers (outside nested functions):
    /// they run in a synthetic function, so they count as captured.
    pub(super) field_refs: HashSet<ReferenceId>,
    /// Names of class expressions inside field initializers (outside
    /// nested functions): the initializer's synthetic function has no
    /// registers of the enclosing function, so they count as captured
    /// too, even when nothing refers to them.
    pub(super) field_decls: HashSet<SymbolId>,
    /// Each class: its scope, a declaration's name, its computed field
    /// keys.
    classes: Vec<(ScopeId, Option<SymbolId>, u32)>,
    /// Arrows whose `this` is a field initializer's: the initializer
    /// function has no scope to keep it in, so they can't use it yet.
    pub(super) field_arrows: HashSet<ScopeId>,
    /// Constructors of classes with `extends`: an arrow's `this` there
    /// may be uninitialized.
    pub(super) derived_ctors: HashSet<ScopeId>,
}

/// Finds every class in `program` and the references in field
/// initializers.
pub(super) fn scan(program: &Program<'_>) -> ClassScan {
    let mut s = Scanner {
        out: ClassScan::default(),
        init: 0,
        functions: 0,
        field_this: false,
    };
    s.visit_program(program);
    s.out
}

struct Scanner {
    out: ClassScan,
    /// Inside a field initializer.
    init: u32,
    /// Functions entered since the innermost field initializer began.
    functions: u32,
    /// `this` here (or in an arrow here) is a field initializer's.
    field_this: bool,
}

impl<'a> Visit<'a> for Scanner {
    fn visit_class(&mut self, it: &Class<'a>) {
        if let Some(scope) = it.scope_id.get() {
            let decl = it
                .id
                .as_ref()
                .filter(|_| it.is_declaration())
                .map(symbol_of);
            if it.is_expression() && self.init > 0 && self.functions == 0 {
                self.out.field_decls.extend(it.id.as_ref().map(symbol_of));
            }
            let keys = it
                .body
                .body
                .iter()
                .filter(|e| matches!(e, ClassElement::PropertyDefinition(p) if p.computed))
                .count() as u32;
            self.out.classes.push((scope, decl, keys));
        }
        if it.heritage.is_some() {
            for e in &it.body.body {
                if let ClassElement::MethodDefinition(m) = e {
                    if m.kind == MethodDefinitionKind::Constructor {
                        self.out.derived_ctors.extend(m.value.scope_id.get());
                    }
                }
            }
        }
        walk::walk_class(self, it);
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        self.visit_property_key(&it.key);
        if let Some(v) = &it.value {
            let saved = self.functions;
            self.functions = 0;
            self.init += 1;
            let field_this = std::mem::replace(&mut self.field_this, true);
            self.visit_expression(v);
            self.field_this = field_this;
            self.init -= 1;
            self.functions = saved;
        }
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        if self.init > 0 && self.functions == 0 {
            if let Some(r) = it.reference_id.get() {
                self.out.field_refs.insert(r);
            }
        }
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        self.functions += 1;
        let field_this = std::mem::replace(&mut self.field_this, false);
        walk::walk_function(self, it, flags);
        self.field_this = field_this;
        self.functions -= 1;
    }

    fn visit_static_block(&mut self, it: &StaticBlock<'a>) {
        let field_this = std::mem::replace(&mut self.field_this, false);
        walk::walk_static_block(self, it);
        self.field_this = field_this;
    }

    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        if self.field_this {
            self.out.field_arrows.extend(it.scope_id.get());
        }
        self.functions += 1;
        walk::walk_arrow_function_expression(self, it);
        self.functions -= 1;
    }
}

/// Gives every class scope an environment and lays out its synthetic
/// slots; returns the layouts and the class declarations' scopes.
pub(super) fn layouts(
    env_slots: &mut HashMap<ScopeId, Vec<SymbolId>>,
    scan: &ClassScan,
) -> (HashMap<ScopeId, Layout>, HashMap<SymbolId, ScopeId>) {
    let mut classes = HashMap::new();
    let mut decls = HashMap::new();
    for &(scope, decl, keys) in &scan.classes {
        let base = env_slots.entry(scope).or_default().len() as u32;
        let inner = decl.map(|_| base + 3);
        let first_key = base + 3 + u32::from(decl.is_some());
        classes.insert(
            scope,
            Layout {
                home_proto: base,
                home_ctor: base + 1,
                init: base + 2,
                inner,
                keys: first_key,
                extra: first_key + keys - base,
            },
        );
        if let Some(sym) = decl {
            decls.insert(sym, scope);
        }
    }
    (classes, decls)
}

/// A field's key: a static name, or the class environment slot holding
/// the computed key.
#[derive(Clone)]
enum FieldKey {
    Name(String),
    Slot(u32),
}

/// A static element, run in order after the class binding exists.
enum Static<'b, 'a> {
    Field(&'b PropertyDefinition<'a>, FieldKey),
    Block(&'b StaticBlock<'a>),
}

/// `DefineMethod` kinds (see the op).
pub(super) const KIND_GETTER: i32 = 1;
pub(super) const KIND_SETTER: i32 = 2;
pub(super) const KIND_FIELD: i32 = 3;
pub(super) const KIND_NAME_FROM_KEY: i32 = 4;
/// An enumerable getter or setter (an object literal's, not a class's).
pub(super) const KIND_ENUMERABLE: i32 = 8;

impl Gen<'_> {
    /// The class context of a function nested in `scope`'s class.
    fn layout(&self, scope: ScopeId) -> Layout {
        *self
            .an
            .classes
            .get(&scope)
            .expect("every class scope has a layout")
    }

    /// Whether `scope` is `target` or inside it.
    fn within(&self, mut scope: ScopeId, target: ScopeId) -> bool {
        loop {
            if scope == target {
                return true;
            }
            match self.scoping.scope_parent_id(scope) {
                Some(p) => scope = p,
                None => return false,
            }
        }
    }

    /// Environments between code in scope `from` and `target`'s
    /// environment (like [`Gen::locate`]'s walk).
    fn depth_to(&self, from: ScopeId, target: ScopeId, span: oxc_span::Span) -> CResult<u32> {
        let mut depth = 0;
        let mut s = from;
        let mut in_this_function = !self.virtual_fn;
        loop {
            if s == target {
                return Ok(depth);
            }
            if self.an.has_env(s) {
                if in_this_function && !self.scope_stack.contains(&s) {
                    return unsupported("a scope this compiler doesn't enter", span);
                }
                depth += 1;
            }
            if s == self.scope {
                in_this_function = false;
            }
            match self.scoping.scope_parent_id(s) {
                Some(p) => s = p,
                None => return unsupported("a class outside the compiled function", span),
            }
        }
    }

    /// A class declaration's name used inside its own class body: the
    /// inner binding in the class environment (`None` for anything else).
    pub(super) fn inner_class_binding(
        &self,
        sym: SymbolId,
        from: ScopeId,
        span: oxc_span::Span,
    ) -> CResult<Option<Loc>> {
        let Some(&scope) = self.an.class_decls.get(&sym) else {
            return Ok(None);
        };
        if !self.within(from, scope) {
            return Ok(None);
        }
        let slot = self.layout(scope).inner.expect("declarations have names");
        let depth = self.depth_to(from, scope, span)?;
        Ok(Some(Loc::Env(EnvSlot { depth, slot })))
    }

    /// Whether `sym`, seen from `from`, is a class's immutable inner name
    /// binding (a class expression's name, or a declaration's name inside
    /// its body).
    pub(super) fn is_class_inner_name(&self, sym: SymbolId, from: ScopeId) -> bool {
        if self
            .an
            .classes
            .contains_key(&self.scoping.symbol_scope_id(sym))
        {
            return true;
        }
        matches!(self.an.class_decls.get(&sym), Some(&scope) if self.within(from, scope))
    }

    /// `class C { … }` as a statement: evaluates the class and
    /// initializes the outer binding.
    pub(super) fn class_declaration(&mut self, c: &Class<'_>) -> CResult<()> {
        let Some(id) = &c.id else {
            return unsupported("a class declaration without a name", c.span);
        };
        let sym = symbol_of(id);
        let t = self.temp()?;
        self.class_to(c, None, t)?;
        let home = self.scoping.symbol_scope_id(sym);
        self.init_binding(sym, home, t);
        self.initialized.insert(sym);
        self.free(t);
        Ok(())
    }

    /// Evaluates class `c` into `dst` (ClassDefinitionEvaluation). `name`
    /// names an anonymous class (NamedEvaluation).
    pub(super) fn class_to(&mut self, c: &Class<'_>, name: Option<&str>, dst: Reg) -> CResult<()> {
        if !c.decorators.is_empty() {
            return unsupported("decorators", c.span);
        }
        let scope = c.scope_id.get().expect("semantic analysis ran");
        let layout = self.layout(scope);
        let class_name = match &c.id {
            Some(id) => id.name.as_str().to_owned(),
            None => name.unwrap_or_default().to_owned(),
        };
        let derived = c.heritage.is_some();
        let mut ctor = None;
        let mut has_fields = false;
        for e in &c.body.body {
            match e {
                ClassElement::MethodDefinition(m) => {
                    if m.key.is_private_identifier() {
                        return unsupported("private class members", m.span);
                    }
                    if m.r#type != MethodDefinitionType::MethodDefinition {
                        return unsupported("TypeScript class members", m.span);
                    }
                    if m.kind == MethodDefinitionKind::Constructor {
                        ctor = Some(m);
                    }
                }
                ClassElement::PropertyDefinition(p) => {
                    if p.key.is_private_identifier() {
                        return unsupported("private class members", p.span);
                    }
                    if p.r#type != PropertyDefinitionType::PropertyDefinition || p.declare {
                        return unsupported("TypeScript class members", p.span);
                    }
                    has_fields |= !p.r#static;
                }
                ClassElement::StaticBlock(_) => {}
                ClassElement::AccessorProperty(a) => {
                    return unsupported("auto-accessors", a.span);
                }
                ClassElement::TSIndexSignature(s) => {
                    return unsupported("TypeScript class members", s.span);
                }
            }
        }
        let cx = ClassCtx {
            scope,
            is_static: false,
            ctor: true,
            derived,
            has_fields,
        };

        // Step 1: the class environment; the inner name in its TDZ.
        let pushed = self.enter_scope(scope)?;
        debug_assert!(pushed, "class scopes always have an environment");
        if let Some(slot) = layout.inner {
            let t = self.temp()?;
            self.asm.load_uninitialized(t);
            self.asm.store_env(EnvSlot { depth: 0, slot }, t);
            self.free(t);
        }
        let expr_name = c.id.as_ref().filter(|_| c.is_expression()).map(symbol_of);
        if let Some(sym) = expr_name {
            if let Some(&r) = self.locals.get(&sym) {
                self.needs_tdz.insert(sym);
                self.asm.load_uninitialized(r);
            }
        }

        // Steps 6–8 and 14–17: heritage, prototype, constructor.
        let ctor_reg = self.temp()?;
        let proto_reg = self.temp()?;
        let parent = self.temp()?;
        if let Some(h) = &c.heritage {
            self.expr_to(&h.expression, parent)?;
        }
        let func = match ctor {
            Some(m) => {
                let mut f = FnLike::function(&m.value)?;
                f.name = class_name.clone();
                f.constructor = true;
                f.class = Some(cx);
                self.nested(&f)?
            }
            None => self.default_constructor(cx, &class_name)?,
        };
        self.asm
            .create_class(ctor_reg, proto_reg, func, parent, Imm(i32::from(derived)));
        self.free(parent);
        self.asm.store_env(
            EnvSlot {
                depth: 0,
                slot: layout.home_proto,
            },
            proto_reg,
        );
        self.asm.store_env(
            EnvSlot {
                depth: 0,
                slot: layout.home_ctor,
            },
            ctor_reg,
        );

        // Steps 19–21: the elements in order. Methods are defined now,
        // field keys evaluated now; fields and static blocks run later.
        let mut next_key = layout.keys;
        let mut statics = Vec::new();
        let mut fields = Vec::new();
        for e in &c.body.body {
            match e {
                ClassElement::MethodDefinition(m)
                    if m.kind != MethodDefinitionKind::Constructor =>
                {
                    let target = if m.r#static { ctor_reg } else { proto_reg };
                    self.class_method(m, cx, target)?;
                }
                ClassElement::PropertyDefinition(p) => {
                    let key = if p.computed {
                        let k = self.temp()?;
                        let e = p.key.as_expression().expect("a computed key");
                        self.expr_to(e, k)?;
                        // ToPropertyKey now, at definition time.
                        self.asm.to_property_key(k, k);
                        self.asm.store_env(
                            EnvSlot {
                                depth: 0,
                                slot: next_key,
                            },
                            k,
                        );
                        self.free(k);
                        next_key += 1;
                        FieldKey::Slot(next_key - 1)
                    } else {
                        FieldKey::Name(self.literal_key(&p.key)?)
                    };
                    if p.r#static {
                        statics.push(Static::Field(p, key));
                    } else {
                        fields.push((&**p, key));
                    }
                }
                ClassElement::StaticBlock(b) => statics.push(Static::Block(b)),
                _ => {}
            }
        }
        if has_fields {
            let instance = ClassCtx { ctor: false, ..cx };
            let f = self.field_function(instance, &fields)?;
            let t = self.temp()?;
            self.asm.create_closure(t, f);
            self.asm.store_env(
                EnvSlot {
                    depth: 0,
                    slot: layout.init,
                },
                t,
            );
            self.free(t);
        }

        // Step 23: the class binding.
        if let Some(slot) = layout.inner {
            self.asm.store_env(EnvSlot { depth: 0, slot }, ctor_reg);
        }
        if let Some(sym) = expr_name {
            self.init_binding(sym, scope, ctor_reg);
            self.initialized.insert(sym);
        }

        // Steps 28–31: static fields and blocks, with `this` = the class.
        let static_cx = ClassCtx {
            is_static: true,
            ctor: false,
            ..cx
        };
        for s in statics {
            let f = match s {
                Static::Field(p, key) => self.field_function(static_cx, &[(p, key)])?,
                Static::Block(b) => self.static_block(b, static_cx)?,
            };
            let callee = self.temp()?;
            let r = self.temp()?;
            self.asm.create_closure(callee, f);
            self.asm.call(r, callee, ctor_reg, callee, Count(0));
            self.free(r);
            self.free(callee);
        }
        self.leave_scope(pushed);
        self.asm.mov(dst, ctor_reg);
        self.free(proto_reg);
        self.free(ctor_reg);
        Ok(())
    }

    /// Defines method, getter or setter `m` on `target` (the prototype or
    /// the constructor).
    fn class_method(&mut self, m: &MethodDefinition<'_>, cx: ClassCtx, target: Reg) -> CResult<()> {
        let mut kind = match m.kind {
            MethodDefinitionKind::Get => KIND_GETTER,
            MethodDefinitionKind::Set => KIND_SETTER,
            _ => 0,
        };
        let k = self.temp()?;
        let name = if m.computed {
            let e = m.key.as_expression().expect("a computed key");
            self.expr_to(e, k)?;
            kind |= KIND_NAME_FROM_KEY;
            String::new()
        } else {
            let n = self.literal_key(&m.key)?;
            let c = self.string_const(&n)?;
            self.asm.load_const(k, c);
            match kind {
                KIND_GETTER => format!("get {n}"),
                KIND_SETTER => format!("set {n}"),
                _ => n,
            }
        };
        let mut f = FnLike::function(&m.value)?;
        f.name = name;
        f.constructor = false;
        f.class = Some(ClassCtx {
            is_static: m.r#static,
            ctor: false,
            ..cx
        });
        let func = self.nested(&f)?;
        let v = self.temp()?;
        self.asm.create_closure(v, func);
        self.asm.define_method(target, k, v, Imm(kind));
        self.free(v);
        self.free(k);
        Ok(())
    }

    /// A synthetic method that defines `fields` on `this`, in order
    /// (DefineField for each).
    fn field_function(
        &mut self,
        cx: ClassCtx,
        fields: &[(&PropertyDefinition<'_>, FieldKey)],
    ) -> CResult<Func> {
        let mut g = self.class_gen(cx);
        let this = g.temp()?;
        g.asm.load_this(this);
        for (p, key) in fields {
            let k = g.temp()?;
            let v = g.temp()?;
            let mut kind = KIND_FIELD;
            match key {
                FieldKey::Name(n) => {
                    let c = g.string_const(n)?;
                    g.asm.load_const(k, c);
                }
                FieldKey::Slot(slot) => g.asm.load_env(
                    k,
                    EnvSlot {
                        depth: 0,
                        slot: *slot,
                    },
                ),
            }
            match &p.value {
                Some(e) => {
                    let name = match key {
                        FieldKey::Name(n) => Some(n.as_str()),
                        FieldKey::Slot(_) => {
                            if is_anonymous_function(e) {
                                kind |= KIND_NAME_FROM_KEY;
                            }
                            None
                        }
                    };
                    g.property_value(e, name, false, v)?;
                }
                None => g.asm.load_undefined(v),
            }
            g.asm.define_method(this, k, v, Imm(kind));
            g.free(v);
            g.free(k);
        }
        g.asm.load_undefined(this);
        g.asm.ret(this);
        g.free(this);
        let compiled = g.finish(String::new(), 0, 0, true)?;
        self.push_function(compiled)
    }

    /// A static block as a method called with `this` = the class.
    fn static_block(&mut self, b: &StaticBlock<'_>, cx: ClassCtx) -> CResult<Func> {
        let scope = b.scope_id.get().expect("semantic analysis ran");
        let mut g = Gen::new(self.an, scope);
        g.class = Some(cx);
        g.this_ok = true;
        g.strict_this = true;
        g.claim_locals(0);
        g.find_early_references_in(&b.body);
        let pushed = g.enter_scope(scope)?;
        if let Some(slot) = self.an.fn_synth(scope).and_then(|i| i.this_slot) {
            // Arrows in the block use its `this`, bound once here.
            let t = g.temp()?;
            g.asm.load_this(t);
            g.asm.store_env(EnvSlot { depth: 0, slot }, t);
            g.free(t);
        }
        g.enter_lexical(b.body.iter());
        g.hoist_functions(&b.body)?;
        g.statements(&b.body)?;
        let r = g.temp()?;
        g.asm.load_undefined(r);
        g.asm.ret(r);
        g.free(r);
        let _ = pushed;
        let compiled = g.finish(String::new(), 0, 0, true)?;
        self.push_function(compiled)
    }

    /// The implicit constructor of a class without one (ECMA-262
    /// §15.7.14 step 14.a): a base one only initializes the fields, a
    /// derived one is `constructor(...args) { super(...args); }`, done
    /// without iterating the arguments.
    fn default_constructor(&mut self, cx: ClassCtx, name: &str) -> CResult<Func> {
        let mut g = self.class_gen(cx);
        let r = g.temp()?;
        if cx.derived {
            let f = g.temp()?;
            g.asm.load_closure(f);
            g.asm.get_prototype_of(f, f);
            g.asm.super_construct_forward(r, f);
            g.free(f);
            g.asm.bind_this(r);
            if cx.has_fields {
                g.init_fields(r)?;
            }
        } else {
            if cx.has_fields {
                g.asm.load_this(r);
                g.init_fields(r)?;
            }
            g.asm.load_undefined(r);
        }
        g.asm.ret(r);
        g.free(r);
        let mut compiled = g.finish(name.to_owned(), 0, 0, true)?;
        compiled.constructor = true;
        compiled.class_kind = if cx.derived {
            ClassKind::Derived
        } else {
            ClassKind::Base
        };
        self.push_function(compiled)
    }

    /// A generator for a synthetic function whose code runs in the class
    /// scope (no scope of its own; its closure environment is the class
    /// environment).
    fn class_gen(&self, cx: ClassCtx) -> Gen<'_> {
        let mut g = Gen::new(self.an, cx.scope);
        g.virtual_fn = true;
        g.class = Some(cx);
        g.this_ok = true;
        g.strict_this = true;
        g
    }

    fn push_function(&mut self, compiled: CompiledFunction) -> CResult<Func> {
        let i = u32::try_from(self.functions.len())
            .map_err(|_| CompileError::TooLarge("nested functions".into()))?;
        self.functions.push(compiled);
        Ok(Func(i))
    }

    /// Calls the class's instance field initializer with `this` (in a
    /// constructor of a class with fields).
    fn init_fields(&mut self, this: Reg) -> CResult<()> {
        let cx = self.class.expect("inside a class");
        let slot = self.layout(cx.scope).init;
        let depth = self.depth_to(self.current_scope(), cx.scope, oxc_span::Span::default())?;
        let f = self.temp()?;
        let r = self.temp()?;
        self.asm.load_env(f, EnvSlot { depth, slot });
        self.asm.call(r, f, this, f, Count(0));
        self.free(r);
        self.free(f);
        Ok(())
    }

    /// At the start of a base class constructor with fields: initializes
    /// them on `this` (\[\[Construct\]\] step 6.b, before the parameters).
    pub(super) fn class_prologue(&mut self) -> CResult<()> {
        let t = self.temp()?;
        self.asm.load_this(t);
        self.init_fields(t)?;
        self.free(t);
        Ok(())
    }

    /// Whether `this` may be uninitialized here (a derived constructor).
    pub(super) fn this_needs_check(&self) -> bool {
        self.class.is_some_and(|c| c.ctor && c.derived)
    }

    /// `this` into `dst`, checked in a derived constructor.
    fn this_checked(&mut self, dst: Reg) {
        self.asm.load_this(dst);
        if self.this_needs_check() {
            self.asm.check_initialized(dst);
        }
    }

    /// Refuses `super` where this compiler has no home object.
    fn super_ok(&self, span: oxc_span::Span) -> CResult<()> {
        if self.class.is_some() && self.this_ok {
            Ok(())
        } else {
            unsupported("super outside class methods", span)
        }
    }

    /// The super base (GetSuperBase: the prototype, now, of the running
    /// method's home object) into `dst`.
    fn super_base(&mut self, dst: Reg, span: oxc_span::Span) -> CResult<()> {
        let Some(cx) = self.class.filter(|_| self.this_ok) else {
            return unsupported("super outside class methods", span);
        };
        let layout = self.layout(cx.scope);
        let slot = if cx.is_static {
            layout.home_ctor
        } else {
            layout.home_proto
        };
        let depth = self.depth_to(self.current_scope(), cx.scope, span)?;
        self.asm.load_env(dst, EnvSlot { depth, slot });
        self.asm.get_prototype_of(dst, dst);
        Ok(())
    }

    /// `super(args)` in a derived constructor: Construct the parent with
    /// this `new.target`, bind `this`, initialize the fields.
    pub(super) fn super_call(&mut self, c: &CallExpression<'_>, dst: Reg) -> CResult<()> {
        let Some(cx) = self.class.filter(|c| c.ctor && c.derived && self.this_ok) else {
            return unsupported("super calls outside a derived class constructor", c.span);
        };
        // GetSuperConstructor before the arguments.
        let f = self.temp()?;
        self.asm.load_closure(f);
        self.asm.get_prototype_of(f, f);
        let mut args = Vec::with_capacity(c.arguments.len());
        for a in &c.arguments {
            let Some(e) = a.as_expression() else {
                return unsupported("spread arguments", a.span());
            };
            let r = self.temp()?;
            self.expr_to(e, r)?;
            args.push(r);
        }
        let argc =
            u32::try_from(args.len()).map_err(|_| CompileError::TooLarge("arguments".into()))?;
        let r = self.temp()?;
        self.asm
            .super_construct(r, f, args.first().copied().unwrap_or(f), Count(argc));
        self.asm.bind_this(r);
        if let Some(slot) = self.an.fn_synth(self.scope).and_then(|i| i.this_slot) {
            // Arrows read `this` from its slot, which held the TDZ marker.
            let slot = self.env_slot_in(self.scope, slot, self.current_scope(), c.span)?;
            self.asm.store_env(slot, r);
        }
        if cx.has_fields {
            self.init_fields(r)?;
        }
        self.asm.mov(dst, r);
        self.free(r);
        for &a in args.iter().rev() {
            self.free(a);
        }
        self.free(f);
        Ok(())
    }

    /// The key of a `super` member into a fresh temporary.
    fn super_key(&mut self, m: &MemberExpression<'_>) -> CResult<Reg> {
        let k = self.temp()?;
        match m {
            MemberExpression::StaticMemberExpression(s) => {
                let c = self.string_const(s.property.name.as_str())?;
                self.asm.load_const(k, c);
            }
            MemberExpression::ComputedMemberExpression(c) => self.expr_to(&c.expression, k)?,
            MemberExpression::PrivateFieldExpression(p) => {
                return unsupported("private fields", p.span)
            }
        }
        Ok(k)
    }

    /// `super.x` / `super[k]` into `dst`.
    pub(super) fn super_get(&mut self, m: &MemberExpression<'_>, dst: Reg) -> CResult<()> {
        if m.optional() {
            return unsupported("optional chaining", m.span());
        }
        self.super_ok(m.span())?;
        let this = self.temp()?;
        self.this_checked(this);
        let key = self.super_key(m)?;
        let base = self.temp()?;
        self.super_base(base, m.span())?;
        self.asm.get_super(dst, base, key, this);
        self.free(base);
        self.free(key);
        self.free(this);
        Ok(())
    }

    /// A `super.m(...)` callee: `this` gets the running `this`, `callee`
    /// the method.
    pub(super) fn super_callee(
        &mut self,
        m: &MemberExpression<'_>,
        callee: Reg,
        this: Reg,
    ) -> CResult<()> {
        if m.optional() {
            return unsupported("optional chaining", m.span());
        }
        self.super_ok(m.span())?;
        self.this_checked(this);
        let key = self.super_key(m)?;
        let base = self.temp()?;
        self.super_base(base, m.span())?;
        self.asm.get_super(callee, base, key, this);
        self.free(base);
        self.free(key);
        Ok(())
    }

    /// `super.x = e`, `super[k] op= e`, `super.x ||= e`.
    pub(super) fn super_assign(
        &mut self,
        a: &AssignmentExpression<'_>,
        m: &MemberExpression<'_>,
        dst: Reg,
    ) -> CResult<()> {
        if m.optional() {
            return unsupported("optional chaining", m.span());
        }
        self.super_ok(m.span())?;
        let this = self.temp()?;
        self.this_checked(this);
        let key = self.super_key(m)?;
        let base = self.temp()?;
        self.super_base(base, m.span())?;
        if a.operator != AssignmentOperator::Assign && m.is_computed() {
            // Read and written under the same key, converted once.
            self.asm.to_property_key(key, key);
        }
        match a.operator {
            AssignmentOperator::Assign => {
                self.expr_to(&a.right, dst)?;
                self.asm.set_super(base, key, dst, this);
            }
            op if op.is_logical() => {
                self.asm.get_super(dst, base, key, this);
                let end = self.asm.new_label();
                match op {
                    AssignmentOperator::LogicalAnd => self.asm.jump_if_false(dst, end),
                    AssignmentOperator::LogicalOr => self.asm.jump_if_true(dst, end),
                    _ => self.asm.jump_if_not_nullish(dst, end),
                }
                self.expr_to(&a.right, dst)?;
                self.asm.set_super(base, key, dst, this);
                self.asm.bind(end);
            }
            op => {
                let bop = op.to_binary_operator().expect("arithmetic assignment");
                self.asm.get_super(dst, base, key, this);
                let rhs = self.expr_any(&a.right)?;
                self.binary_op(bop, dst, dst, rhs.reg)?;
                self.release(rhs);
                self.asm.set_super(base, key, dst, this);
            }
        }
        self.free(base);
        self.free(key);
        self.free(this);
        Ok(())
    }
}

/// Whether `e` is an anonymous function definition (named after its
/// field's key at run time).
pub(super) fn is_anonymous_function(e: &Expression<'_>) -> bool {
    match e.without_parentheses() {
        Expression::FunctionExpression(f) => f.id.is_none(),
        Expression::ArrowFunctionExpression(_) => true,
        Expression::ClassExpression(c) => c.id.is_none(),
        _ => false,
    }
}
