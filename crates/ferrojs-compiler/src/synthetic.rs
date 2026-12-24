//! The arguments object and lexical `this` (task 1.12d, D-095): which
//! functions make an arguments object, whether it is mapped, and which of
//! these two implicit bindings arrow functions reach in an enclosing
//! function's environment.
//!
//! Neither binding has a symbol: oxc leaves `arguments` unresolved when
//! no declaration named `arguments` is in reach, and `this` is not a
//! reference at all. So one walk over the AST finds, for every non-arrow
//! function, whether `arguments` is used (directly, or from an arrow
//! nested in it) and whether an arrow uses `this`. A binding used from an
//! arrow gets an environment slot in the function's own scope, after the
//! slots of its captured symbols.
//!
//! A function's arguments object is *mapped* (ECMA-262 §10.2.11 step 22)
//! when the function is sloppy and its parameter list is simple. Its
//! parameters then have no storage of their own: every use reads or
//! writes the arguments object (`LoadMappedParam` / `StoreMappedParam`),
//! so a closure that uses one reaches the arguments object instead.

use std::collections::{HashMap, HashSet};

use oxc_ast::ast::*;
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{ScopeFlags, ScopeId, Scoping, SymbolId};

/// What one non-arrow function needs.
#[derive(Clone, Debug, Default)]
pub(crate) struct FnSynth {
    /// `arguments` refers to this function's arguments object somewhere.
    pub(crate) uses_args: bool,
    /// From an arrow function (or a closure uses a mapped parameter): the
    /// arguments object lives in an environment slot.
    pub(crate) args_captured: bool,
    /// An arrow function uses `this`: it lives in an environment slot.
    pub(crate) this_captured: bool,
    /// Sloppy with a simple parameter list.
    pub(crate) mapped: bool,
    /// A mapped function with a repeated parameter name (not supported:
    /// only the last parameter of a name is mapped).
    pub(crate) duplicate_params: bool,
    /// The parameters, in order (simple parameter lists only).
    pub(crate) params: Vec<SymbolId>,
    /// Environment slot of the arguments object, if captured: an index
    /// after the scope's symbol slots ([`Synthetic::assign_slots`]).
    pub(crate) args_slot: Option<u32>,
    /// Environment slot of `this`, if captured.
    pub(crate) this_slot: Option<u32>,
    /// A `var` named `arguments` in the function: it starts out holding
    /// the arguments object (§10.2.11 steps 18, 22 and 27).
    pub(crate) var_args: Option<SymbolId>,
    /// A parameter is named `arguments` (then there is no object).
    param_named_arguments: bool,
}

impl FnSynth {
    fn extra_slots(&self) -> u32 {
        u32::from(self.args_slot.is_some()) + u32::from(self.this_slot.is_some())
    }

    /// Whether its parameters are mapped to its arguments object.
    pub(crate) fn maps_params(&self) -> bool {
        self.uses_args && self.mapped && !self.duplicate_params
    }
}

/// The implicit bindings of every function in a compilation unit.
#[derive(Debug, Default)]
pub(crate) struct Synthetic {
    pub(crate) fns: HashMap<ScopeId, FnSynth>,
    /// Each mapped parameter: its function's scope and its index.
    pub(crate) mapped_params: HashMap<SymbolId, (ScopeId, u32)>,
}

impl Synthetic {
    /// Walks with `visit` (which calls the [`Finder`]'s `visit_program`
    /// or `visit_function`), then settles mapping and slots: `captured`
    /// are the symbols used from another function, `symbol_slots` the
    /// number of symbol slots of a scope's environment.
    pub(crate) fn find(
        scoping: &Scoping,
        visit: impl FnOnce(&mut Finder<'_>),
        captured: &HashSet<SymbolId>,
        symbol_slots: impl Fn(ScopeId) -> u32,
    ) -> Synthetic {
        let mut finder = Finder {
            scoping,
            stack: Vec::new(),
            fns: HashMap::new(),
        };
        visit(&mut finder);
        let mut syn = Synthetic {
            fns: finder.fns,
            mapped_params: HashMap::new(),
        };
        for (&scope, f) in &mut syn.fns {
            if !f.param_named_arguments {
                let var = scoping.iter_bindings_in(scope).find(|&b| {
                    let flags = scoping.symbol_flags(b);
                    scoping.symbol_ident(b).as_str() == "arguments"
                        && flags.is_function_scoped_declaration()
                        && !flags.intersects(oxc_semantic::SymbolFlags::Function)
                });
                if var.is_some() {
                    f.var_args = var;
                    f.uses_args = true;
                }
            }
            if f.maps_params() {
                for (i, &p) in f.params.iter().enumerate() {
                    syn.mapped_params.insert(p, (scope, i as u32));
                    // A closure that uses the parameter reaches it through
                    // the arguments object.
                    if captured.contains(&p) {
                        f.args_captured = true;
                    }
                }
            }
            let mut next = symbol_slots(scope);
            if f.uses_args && f.args_captured {
                f.args_slot = Some(next);
                next += 1;
            }
            if f.this_captured {
                f.this_slot = Some(next);
            }
        }
        syn
    }

    /// Environment slots `scope` needs beyond its captured symbols'.
    pub(crate) fn extra_slots(&self, scope: ScopeId) -> u32 {
        self.fns.get(&scope).map_or(0, FnSynth::extra_slots)
    }
}

#[derive(Clone, Copy)]
enum Frame {
    /// A non-arrow function, or a class static block (its own `this`).
    Function(ScopeId),
    Arrow,
    /// A class field initializer: its `this` belongs to a function
    /// without a scope, so nothing in it reaches an outer function's.
    FieldInit,
}

/// The AST walk of [`Synthetic::find`].
pub(crate) struct Finder<'s> {
    scoping: &'s Scoping,
    stack: Vec<Frame>,
    fns: HashMap<ScopeId, FnSynth>,
}

impl Finder<'_> {
    /// The innermost non-arrow function, and whether the code is inside
    /// an arrow nested in it.
    fn owner(&self) -> Option<(ScopeId, bool)> {
        let mut in_arrow = false;
        for frame in self.stack.iter().rev() {
            match *frame {
                Frame::Arrow => in_arrow = true,
                Frame::Function(s) => return Some((s, in_arrow)),
                Frame::FieldInit => return None,
            }
        }
        None
    }
}

impl<'a> Visit<'a> for Finder<'_> {
    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        let Some(scope) = it.scope_id.get() else {
            return;
        };
        let simple = it.params.rest.is_none()
            && it.params.items.iter().all(|p| {
                p.initializer.is_none() && matches!(p.pattern, BindingPattern::BindingIdentifier(_))
            });
        let mut info = FnSynth {
            mapped: simple && !self.scoping.scope_flags(scope).is_strict_mode(),
            ..FnSynth::default()
        };
        for p in &it.params.items {
            if let BindingPattern::BindingIdentifier(id) = &p.pattern {
                info.param_named_arguments |= id.name == "arguments";
            }
        }
        if let Some(rest) = &it.params.rest {
            if let BindingPattern::BindingIdentifier(id) = &rest.rest.argument {
                info.param_named_arguments |= id.name == "arguments";
            }
        }
        if simple {
            let mut names = HashSet::new();
            for p in &it.params.items {
                if let BindingPattern::BindingIdentifier(id) = &p.pattern {
                    if !names.insert(id.name.as_str()) {
                        info.duplicate_params = true;
                    }
                    if let Some(sym) = id.symbol_id.get() {
                        info.params.push(sym);
                    }
                }
            }
        }
        self.fns.insert(scope, info);
        self.stack.push(Frame::Function(scope));
        walk::walk_function(self, it, flags);
        self.stack.pop();
    }

    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        self.stack.push(Frame::Arrow);
        walk::walk_arrow_function_expression(self, it);
        self.stack.pop();
    }

    fn visit_static_block(&mut self, it: &StaticBlock<'a>) {
        let Some(scope) = it.scope_id.get() else {
            return;
        };
        self.fns.insert(scope, FnSynth::default());
        self.stack.push(Frame::Function(scope));
        walk::walk_static_block(self, it);
        self.stack.pop();
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        // A computed key runs in the surrounding function.
        self.visit_property_key(&it.key);
        if let Some(v) = &it.value {
            self.stack.push(Frame::FieldInit);
            self.visit_expression(v);
            self.stack.pop();
        }
    }

    fn visit_this_expression(&mut self, _: &ThisExpression) {
        if let Some((scope, true)) = self.owner() {
            if let Some(f) = self.fns.get_mut(&scope) {
                f.this_captured = true;
            }
        }
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        if it.name != "arguments" {
            return;
        }
        let unresolved = it
            .reference_id
            .get()
            .is_some_and(|r| self.scoping.get_reference(r).symbol_id().is_none());
        if !unresolved {
            return;
        }
        if let Some((scope, in_arrow)) = self.owner() {
            if let Some(f) = self.fns.get_mut(&scope) {
                f.uses_args = true;
                f.args_captured |= in_arrow;
            }
        }
    }
}
