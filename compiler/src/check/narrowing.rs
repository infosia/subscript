//! Shared-location narrowing effects (compiler.md §124).

use super::expr::path_key;
use super::{Checker, FactSet, FnCtx, NarrowingFact};
use crate::check::rejection::RejectionSite;
use crate::hir::{BinOp, ExprKind};
use crate::types::Type;
use crate::{diag::Pos, hir};

impl Checker<'_> {
    pub(super) fn narrowing_paths(
        &self,
        cond: &hir::Expr,
        fx: &mut FnCtx,
    ) -> (Vec<NarrowingFact>, Vec<NarrowingFact>) {
        if let hir::ExprKind::Unary {
            op: hir::UnOp::Not,
            operand,
        } = &cond.kind
        {
            let (yes, no) = self.narrowing_paths(operand, fx);
            return (no, yes);
        }
        if let hir::ExprKind::Binary {
            op: op @ (hir::BinOp::And | hir::BinOp::Or),
            left,
            right,
        } = &cond.kind
        {
            // `a && b` is true, and `a || b` is false, when both operands
            // are; a kill in `b` ends a fact of `a` (compiler.md §124).
            let and = matches!(op, hir::BinOp::And);
            let split = |(yes, no): (Vec<NarrowingFact>, Vec<NarrowingFact>)| {
                if and {
                    (yes, no)
                } else {
                    (no, yes)
                }
            };
            let (mut first, left_decides) = split(self.narrowing_paths(left, fx));
            self.end_facts_at(&mut first, right, fx);
            let (second, right_decides) = split(self.narrowing_paths(right, fx));
            first.extend(second);
            // `a || b` is true, and `a && b` is false, when either operand
            // decides. `b` does not run when `a` decides, so a kill in `b`
            // does not end the fact of `a` (compiler.md §227.1 rules 1 to 4).
            let either = facts_on_both_arms(left_decides, &right_decides);
            if and {
                (first, either)
            } else {
                (either, first)
            }
        } else {
            // compiler.md §395 rule 1a: a never operand gives no equality fact.
            if let ExprKind::Binary { op, left, right } = &cond.kind {
                if matches!(op, BinOp::Eq | BinOp::Ne | BinOp::StrEq | BinOp::StrNe)
                    && [left, right].into_iter().any(|value| {
                        path_key(value).is_some_and(|path| {
                            null_copy_line(value, fx).is_some()
                                && fx
                                    .narrowed
                                    .get(path.as_str())
                                    .is_some_and(NarrowingFact::narrows_type)
                        })
                    })
                {
                    return (Vec::new(), Vec::new());
                }
            }
            let (mut yes, mut no) =
                leaf_paths(cond, |ty| self.apparent_type(ty), self.narrowing_classes());
            if let hir::ExprKind::Binary { left, right, .. } = &cond.kind {
                // The read of the left operand comes before the right operand
                // runs, so a kill there ends the fact (compiler.md §219.1 rule 4).
                let read = path_key(assignment_target(left));
                if yes
                    .iter()
                    .chain(&no)
                    .all(|fact| Some(&fact.key) == read.as_ref())
                {
                    self.end_facts_at(&mut yes, right, fx);
                    self.end_facts_at(&mut no, right, fx);
                }
            }
            (yes, no)
        }
    }

    /// Removes each fact of `facts` that a kill in `later` ends. The later
    /// expression runs after the facts are true (compiler.md §124).
    fn end_facts_at(&self, facts: &mut Vec<NarrowingFact>, later: &hir::Expr, fx: &mut FnCtx) {
        if facts.is_empty() {
            return;
        }
        let effects = later.narrowing_effects(
            self.narrowing_classes(),
            self.narrowing_helpers(),
            hir::StoreTypes::Checked(&|ty| self.apparent_type(ty)),
        );
        facts.retain(|key| {
            let (shared, local) = path_kills(key, &effects);
            if shared && !local {
                fx.ended_shared_narrowing.insert_fact(key.clone());
            }
            !shared && !local
        });
    }

    pub(super) fn end_shared_narrowing(&self, expression: &hir::Expr, fx: &mut FnCtx) {
        fx.replace_finally_causes_at_facts();
        // compiler.md §378 rule 2: the source of a store is read before the
        // store, so its null fact is read before the effects of the store
        // end the fact of the target.
        let null_line = match &expression.kind {
            hir::ExprKind::Assign {
                op: None, value, ..
            } => null_value_line(value, expression.pos.line, fx),
            _ => None,
        };
        self.apply_operation_effects(expression, fx);
        if fx
            .loop_ended_narrowing
            .iter()
            .any(|notes| !notes.is_empty())
        {
            let (yes, no) = leaf_paths(
                expression,
                |ty| self.apparent_type(ty),
                self.narrowing_classes(),
            );
            for fact in yes.iter().chain(&no) {
                fx.end_loop_note_at_test(&fact.key);
            }
        }
        if let hir::ExprKind::Assign {
            op: None,
            target,
            value,
            ..
        } = &expression.kind
        {
            if matches!(
                self.apparent_type(&target.ty),
                crate::types::Type::Nullable(_, _)
            ) && !matches!(
                self.apparent_type(&value.ty),
                crate::types::Type::Null
                    | crate::types::Type::Nullable(_, _)
                    | crate::types::Type::Error
            ) {
                if let Some(key) =
                    path_key(target).filter(|_| !matches!(target.kind, ExprKind::Index { .. }))
                {
                    fx.narrowed.replace_fact(NarrowingFact {
                        kind: crate::check::narrowing_fact::FactKind::Narrowing,
                        key: key.clone(),
                        shared: target.is_shared_location(self.narrowing_classes()),
                    });
                    fx.ended_shared_narrowing.remove(&key);
                }
            }
            // compiler.md §378 rule 2: a store of the `null` literal, or of a
            // place that has the null fact, to a place gives the null fact;
            // the effects above end the old one.
            if matches!(
                target.kind,
                ExprKind::Local(..) | ExprKind::Field { .. } | ExprKind::Global(..)
            ) && matches!(
                self.apparent_type(&target.ty),
                crate::types::Type::Nullable(_, _)
            ) {
                if let (Some(key), Some(line)) = (path_key(target), null_line) {
                    fx.narrowed.replace_fact(NarrowingFact::null(&key, line));
                }
            }
        }
    }

    /// Ends each null fact of a field path, a global, or a static field
    /// that the body of a lambda that the program calls at once stores to
    /// (compiler.md §378 rule 6). The fact of a local ends at the capture
    /// of the lambda.
    pub(super) fn end_null_facts_after_called_lambda(&self, body: &[hir::Stmt], fx: &mut FnCtx) {
        if !fx
            .narrowed
            .iter()
            .any(|fact| fact.null_place().is_some_and(|place| !place.is_local()))
        {
            return;
        }
        let effects = hir::NarrowingEffects::body(
            body,
            self.narrowing_classes(),
            self.narrowing_helpers(),
            hir::StoreTypes::Checked(&|ty| self.apparent_type(ty)),
        );
        fx.narrowed.retain(|fact| {
            fact.null_place()
                .is_none_or(|place| place.is_local() || !place.stored_by(&effects))
        });
    }

    /// The declaration of the module global with the path key `key`, the
    /// declared type `declared`, and the initializer `init` at the top level
    /// of a module (compiler.md §379 rule 2, §380 rule 2): a store or a call
    /// in `init` ends a fact. The `null` literal (`literal_null`), or a
    /// place that has the null fact, gives the null fact of the global at
    /// `line`. A value that cannot be null gives the non-null fact, as for
    /// a local; the fact is shared when the global is a `let` (`shared`).
    pub(super) fn declare_top_level_global(
        &self,
        (key, declared, shared): (&str, &Type, bool),
        (literal_null, line): (bool, u32),
        init: &hir::Expr,
        fx: &mut FnCtx,
    ) {
        let nullable = matches!(self.apparent_type(declared), Type::Nullable(_, _));
        let null_line = if literal_null {
            Some(line)
        } else {
            null_copy_line(init, fx)
        };
        if fx.has_narrowing_facts() {
            self.apply_narrowing_effects(
                &init.narrowing_effects(
                    self.narrowing_classes(),
                    self.narrowing_helpers(),
                    hir::StoreTypes::Checked(&|ty| self.apparent_type(ty)),
                ),
                fx,
            );
        }
        if self.initializer_gives_non_null(declared, init) {
            fx.narrowed.replace_fact(NarrowingFact {
                kind: crate::check::narrowing_fact::FactKind::Narrowing,
                key: key.to_string(),
                shared,
            });
            fx.ended_shared_narrowing.remove(key);
        }
        if let Some(line) = null_line.filter(|_| nullable) {
            fx.narrowed.replace_fact(NarrowingFact::null(key, line));
        }
    }

    /// Applies the effects that the operation of `expression` owns, and adds no fact.
    pub(super) fn apply_operation_effects(&self, expression: &hir::Expr, fx: &mut FnCtx) {
        if fx.has_narrowing_facts() {
            self.apply_narrowing_effects(
                &expression.operation_narrowing_effects(
                    self.narrowing_classes(),
                    self.narrowing_helpers(),
                    hir::StoreTypes::Checked(&|ty| self.apparent_type(ty)),
                ),
                fx,
            );
        }
    }

    /// An element check selects C24 row 32 without changing the value type.
    pub(super) fn indexed_nullable_error(
        &mut self,
        expression: &hir::Expr,
        fx: &FnCtx,
        use_site: RejectionSite,
        pos: Pos,
    ) -> bool {
        if !matches!(expression.kind, ExprKind::Index { .. }) {
            return false;
        }
        let checked = path_key(expression).is_some_and(|key| {
            fx.narrowed
                .get(&key)
                .is_some_and(|fact| !fact.narrows_type())
        });
        let site = match (use_site, checked) {
            (RejectionSite::NullableMember, true) => RejectionSite::IndexedMemberChecked,
            (RejectionSite::NullableMember, false) => RejectionSite::IndexedMemberUnchecked,
            (RejectionSite::NullableCall, true) => RejectionSite::IndexedCallChecked,
            (RejectionSite::NullableCall, false) => RejectionSite::IndexedCallUnchecked,
            (_, true) => RejectionSite::IndexedAssignmentChecked,
            (_, false) => RejectionSite::IndexedAssignmentUnchecked,
        };
        self.reject_subset(site, format!(
            "`{}` may be null here; copy the element to a `const` local and test the local\nnote: const v = xs[i]; if (v !== null) {{ v.x }}",
            self.type_name(&expression.ty),
        ), pos);
        true
    }

    pub(super) fn nullable_use_error(
        &mut self,
        expression: &hir::Expr,
        fx: &FnCtx,
        sites: (RejectionSite, RejectionSite),
        message: String,
        pos: Pos,
    ) {
        let nullable_function = matches!(self.apparent_type(&expression.ty), crate::types::Type::Nullable(inner, _) if matches!(self.apparent_type(&inner), crate::types::Type::Func(_)));
        if (sites.0 != RejectionSite::NullableCall || nullable_function)
            && self.indexed_nullable_error(expression, fx, sites.0, pos.clone())
        {
            return;
        }
        if (sites.0 != RejectionSite::NullableCall || nullable_function)
            && path_key(expression).is_some_and(|key| fx.finally_ended_path(&key))
        {
            let site = match sites.0 {
                RejectionSite::NullableMember => RejectionSite::NullableMemberFinallyJump,
                RejectionSite::NullableCall => RejectionSite::NullableCallFinallyJump,
                _ => sites.0,
            };
            self.reject_subset(site, message, pos);
        } else if (sites.0 != RejectionSite::NullableCall || nullable_function)
            && path_key(expression).is_some_and(|key| fx.ended_shared_narrowing.contains(&key))
        {
            self.reject_subset(sites.1, message, pos);
        } else if (sites.0 != RejectionSite::NullableCall || nullable_function)
            && fx.loop_ended_fact(expression)
        {
            // §308 refines the ordinary nullable sites; C17 owns shared effects.
            let site = match sites.0 {
                RejectionSite::NullableMember => RejectionSite::NullableMemberLoopHead,
                RejectionSite::NullableCall => RejectionSite::NullableCallLoopHead,
                _ => sites.0,
            };
            self.reject_subset(site, message, pos);
        } else {
            self.reject_subset(sites.0, message, pos);
        }
    }
}

/// HIR effects available before flow checks reach a loop head (compiler.md §124).
#[derive(Default)]
pub(super) struct Analysis {
    classes: Vec<hir::ClassDef>,
    sources: hir::LoopValueSources,
    const_scopes: Vec<std::collections::HashMap<String, bool>>,
    needs_const_pass: bool,
    helpers: std::collections::HashSet<hir::Symbol>,
    loops: std::collections::HashMap<(String, u32, u32), hir::NarrowingEffects>,
    /// The test of each `do…while`, by loop position (compiler.md §203.1 rule 4).
    do_while_tests: std::collections::HashMap<(String, u32, u32), hir::Expr>,
}

fn position_key(pos: &Pos) -> (String, u32, u32) {
    (pos.file.clone(), pos.line, pos.col)
}

impl Analysis {
    pub(super) fn from_module(module: &mut hir::Module) -> Self {
        let classes = module.classes.clone();
        let mut analysis = Self {
            helpers: module.synthesized_helpers.clone(),
            sources: hir::LoopValueSources {
                globals: module
                    .globals
                    .iter()
                    .map(|global| (global.symbol.clone(), global.ty.clone()))
                    .collect(),
                ..Default::default()
            },
            ..Default::default()
        };
        for owner in module.expression_owners_mut() {
            match owner {
                hir::ExpressionOwnerMut::Expr(expression) => {
                    analysis.owner(|analysis| analysis.expression(expression, &classes))
                }
                hir::ExpressionOwnerMut::Body(body) => {
                    analysis.owner(|analysis| analysis.body(body, &classes));
                }
            }
        }
        analysis.classes = classes;
        analysis
    }

    /// Adds the loop effects of `other` (compiler.md §135.1 rule 1).
    pub(super) fn merge_loops(&mut self, other: Self) {
        for (key, effects) in other.loops {
            self.loops.entry(key).or_default().merge(effects);
        }
        for (key, test) in other.do_while_tests {
            self.do_while_tests.entry(key).or_insert(test);
        }
    }

    /// Derive const proofs only when the first source summary needs them (§304 rule 4).
    /// Both visits derive summaries; neither visit checks a body again.
    fn owner(&mut self, visit: impl Fn(&mut Self)) {
        let prior_loops = std::mem::take(&mut self.loops);
        let prior_need = std::mem::replace(&mut self.needs_const_pass, false);
        visit(self);
        if self.needs_const_pass {
            self.loops.clear();
            self.const_scopes.push(Default::default());
            visit(self);
            self.const_scopes.pop();
        }
        let loops = std::mem::replace(&mut self.loops, prior_loops);
        for (key, effects) in loops {
            self.loops.entry(key).or_default().merge(effects);
        }
        self.needs_const_pass = prior_need;
    }

    fn function(&mut self, function: &hir::Function, classes: &[hir::ClassDef]) {
        self.owner(|analysis| {
            let track = !analysis.const_scopes.is_empty();
            if track {
                analysis.const_scopes.push(
                    function
                        .params
                        .iter()
                        .map(|param| (param.name.clone(), false))
                        .collect(),
                );
            }
            for default in function
                .params
                .iter()
                .filter_map(|parameter| parameter.default.as_ref())
            {
                analysis.expression(default, classes);
            }
            analysis.body(&function.body, classes);
            if track {
                analysis.const_scopes.pop();
            }
        });
    }

    fn expression(&mut self, expression: &hir::Expr, classes: &[hir::ClassDef]) {
        if let ExprKind::Local(name, ..) = &expression.kind {
            if self
                .const_scopes
                .iter()
                .rev()
                .find_map(|scope| scope.get(name))
                .copied()
                == Some(true)
            {
                self.sources
                    .const_reads
                    .insert(position_key(&expression.pos));
            }
        }
        if let ExprKind::Lambda { params, body, .. } = &expression.kind {
            let track = !self.const_scopes.is_empty();
            if track {
                self.const_scopes.push(
                    params
                        .iter()
                        .map(|param| (param.name.clone(), false))
                        .collect(),
                );
            }
            for default in params.iter().filter_map(|param| param.default.as_ref()) {
                self.expression(default, classes);
            }
            self.body(body, classes);
            if track {
                self.const_scopes.pop();
            }
        } else {
            for child in expression.children() {
                self.child(child, classes);
            }
        }
    }

    fn body(&mut self, body: &[hir::Stmt], classes: &[hir::ClassDef]) {
        // Reserve all names before initializers, so a shadow never reads an outer proof (§304 rule 1a).
        let track = !self.const_scopes.is_empty();
        if track {
            self.const_scopes.push(
                body.iter()
                    .filter_map(|statement| match statement {
                        hir::Stmt::Let { name, .. } => Some((name.clone(), false)),
                        _ => None,
                    })
                    .collect(),
            );
        }
        for statement in body {
            self.statement(statement, classes);
        }
        if track {
            self.const_scopes.pop();
        }
    }

    fn statement(&mut self, statement: &hir::Stmt, classes: &[hir::ClassDef]) {
        let for_scope = matches!(statement, hir::Stmt::For { .. }) && !self.const_scopes.is_empty();
        if for_scope {
            self.const_scopes.push(Default::default());
        }
        if let hir::Stmt::For {
            init: Some(init), ..
        } = statement
        {
            self.statement(init, classes);
        }
        for child in statement.children() {
            if let hir::HirChild::Expr(expression) = child {
                self.expression(expression, classes);
            }
        }
        match statement {
            hir::Stmt::Let {
                name,
                mutable,
                init,
                ..
            } => {
                if self.const_scopes.is_empty() {
                    return;
                }
                let non_null = !mutable && init.non_null_without_facts(classes, &self.sources);
                if let Some(scope) = self.const_scopes.last_mut() {
                    scope.insert(name.clone(), non_null);
                }
            }
            hir::Stmt::If { then, els, .. } => {
                self.body(then, classes);
                if let Some(els) = els {
                    self.body(els, classes);
                }
            }
            hir::Stmt::While { body, .. }
            | hir::Stmt::DoWhile { body, .. }
            | hir::Stmt::Block(body) => self.body(body, classes),
            hir::Stmt::For { body, step, .. } => {
                self.body(body, classes);
                self.body(step, classes);
            }
            hir::Stmt::ForOf { name, body, .. } | hir::Stmt::GeneratorForOf { name, body, .. } => {
                self.const_scopes.push([(name.clone(), false)].into());
                self.body(body, classes);
                self.const_scopes.pop();
            }
            hir::Stmt::Switch { cases, .. } => {
                self.const_scopes.push(
                    cases
                        .iter()
                        .flat_map(|case| &case.body)
                        .filter_map(|statement| match statement {
                            hir::Stmt::Let { name, .. } => Some((name.clone(), false)),
                            _ => None,
                        })
                        .collect(),
                );
                for case in cases {
                    self.body(&case.body, classes);
                }
                self.const_scopes.pop();
            }
            hir::Stmt::Try {
                body,
                binding,
                handler,
                ..
            } => {
                self.body(body, classes);
                self.const_scopes.push(
                    binding
                        .iter()
                        .map(|(name, _)| (name.clone(), false))
                        .collect(),
                );
                self.body(handler, classes);
                self.const_scopes.pop();
            }
            hir::Stmt::Using {
                bindings,
                body,
                finalizer,
                ..
            } => {
                self.const_scopes.push(
                    bindings
                        .iter()
                        .map(|binding| (binding.name.clone(), false))
                        .collect(),
                );
                self.body(body, classes);
                if let Some(finalizer) = finalizer {
                    self.body(finalizer, classes);
                }
                self.const_scopes.pop();
            }
            hir::Stmt::Expr(_)
            | hir::Stmt::Return { .. }
            | hir::Stmt::Break(_)
            | hir::Stmt::Continue(_)
            | hir::Stmt::Throw { .. } => {}
        }
        if let hir::Stmt::While {
            pos,
            cond: _,
            body: _,
        }
        | hir::Stmt::DoWhile {
            pos,
            body: _,
            cond: _,
        }
        | hir::Stmt::For {
            pos,
            init: _,
            cond: _,
            step: _,
            body: _,
        }
        | hir::Stmt::ForOf {
            pos,
            name: _,
            ty: _,
            subject: _,
            kind: _,
            body: _,
        }
        | hir::Stmt::GeneratorForOf {
            pos,
            name: _,
            ty: _,
            mutable: _,
            subject: _,
            body: _,
        } = statement
        {
            let effects = statement.narrowing_effects(
                classes,
                &self.helpers,
                hir::StoreTypes::Source(&self.sources),
            );
            self.needs_const_pass |= effects.const_sources;
            self.loops
                .entry(position_key(pos))
                .or_default()
                .merge(effects);
        }
        if let hir::Stmt::DoWhile { cond, pos, body: _ } = statement {
            self.do_while_tests.insert(position_key(pos), cond.clone());
        }
        if for_scope {
            self.const_scopes.pop();
        }
    }

    fn child(&mut self, child: hir::HirChild<'_>, classes: &[hir::ClassDef]) {
        match child {
            hir::HirChild::Expr(expression) => self.expression(expression, classes),
            hir::HirChild::Stmt(statement) => self.statement(statement, classes),
        }
    }
}

impl Checker<'_> {
    /// The loop effects of the bodies that the opaque check added after
    /// `functions` functions, `classes` classes, and `methods[i]` methods
    /// of each earlier class (compiler.md §135.1 rule 1).
    pub(super) fn opaque_body_loop_effects(
        &self,
        functions: usize,
        classes: usize,
        methods: &[usize],
    ) -> Analysis {
        let mut analysis = Analysis {
            helpers: self.narrowing_helpers().clone(),
            sources: hir::LoopValueSources {
                globals: self
                    .globals
                    .iter()
                    .map(|global| (global.symbol.clone(), global.ty.clone()))
                    .collect(),
                ..Default::default()
            },
            ..Default::default()
        };
        for function in self.functions.iter().skip(functions) {
            analysis.function(function, &self.classes);
        }
        for (index, class) in self.classes.iter().enumerate() {
            if index < classes {
                let first = methods.get(index).copied().unwrap_or(0);
                for method in class.methods.iter().skip(first) {
                    analysis.function(method, &self.classes);
                }
                continue;
            }
            for init in class.fields.iter().filter_map(|field| field.init.as_ref()) {
                analysis.owner(|analysis| analysis.expression(init, &self.classes));
            }
            for function in class.ctor.iter().chain(class.methods.iter()) {
                analysis.function(function, &self.classes);
            }
        }
        analysis
    }

    pub(super) fn narrowing_helpers(&self) -> &std::collections::HashSet<hir::Symbol> {
        self.narrowing_analysis
            .as_ref()
            .map_or(&self.narrowing_helper_symbols, |analysis| &analysis.helpers)
    }

    pub(super) fn narrowing_classes(&self) -> &[hir::ClassDef] {
        self.narrowing_analysis
            .as_ref()
            .map_or(&self.classes, |analysis| &analysis.classes)
    }

    pub(super) fn apply_narrowing_effects(&self, effects: &hir::NarrowingEffects, fx: &mut FnCtx) {
        self.apply_flow_effects(effects, fx, false);
    }

    fn apply_flow_effects(&self, effects: &hir::NarrowingEffects, fx: &mut FnCtx, loop_head: bool) {
        let kills = |key: &NarrowingFact| {
            if loop_head {
                loop_path_kills(key, effects)
            } else {
                path_kills(key, effects)
            }
        };
        if !loop_head {
            fx.end_loop_notes_at_stores(effects);
            fx.end_finally_causes_at_stores(effects);
        }
        if !fx.has_narrowing_facts() {
            return;
        }
        if fx.ended_shared_narrowing.iter().any(|key| kills(key).1) {
            fx.ended_shared_narrowing.retain(|key| !kills(key).1);
        }
        for index in fx.shadowed_narrowing_scopes.iter() {
            let scope = &mut fx.scopes[*index];
            scope.shadowed_narrowing.retain(|key| {
                // A shadowed path belongs to another binding, even with the same spelling.
                if kills(key).0 {
                    scope.shadowed_ended_shared.insert_fact(key.clone());
                    false
                } else {
                    true
                }
            });
        }
        // A write to a shared fact set copies the set, so the scan runs
        // first and the write runs only for a kill. The null facts are
        // found by key, not by a scan.
        let mut ended_nulls = ended_null_facts(&fx.narrowed, effects);
        if loop_head {
            // compiler.md §398 rules 3 and 3a: solve only the store summary.
            let live: std::collections::HashSet<_> = fx
                .narrowed
                .iter()
                .filter_map(|fact| fact.null_place().map(|place| place.path.to_string()))
                .collect();
            // Index both value dependencies and the facts killed by each target.
            let mut readers: std::collections::HashMap<&str, Vec<usize>> = Default::default();
            let mut killed: std::collections::HashMap<&str, Vec<&str>> = Default::default();
            for path in &live {
                for end in path
                    .match_indices('.')
                    .map(|(i, _)| i)
                    .chain(std::iter::once(path.len()))
                {
                    killed.entry(&path[..end]).or_default().push(path);
                }
            }
            let mut counts = vec![0usize; effects.store_roots.len()];
            let mut pending = Vec::new();
            for (index, (_, value)) in effects.store_roots.iter().enumerate() {
                if let Some(path) = value {
                    for end in path
                        .match_indices('.')
                        .map(|(i, _)| i)
                        .chain(std::iter::once(path.len()))
                    {
                        let prefix = &path[..end];
                        if live.contains(prefix) {
                            readers.entry(prefix).or_default().push(index);
                            counts[index] += 1;
                        }
                    }
                }
                if counts[index] == 0 {
                    pending.push(index);
                }
            }
            let mut removed = std::collections::HashSet::new();
            while let Some(index) = pending.pop() {
                #[cfg(test)]
                cost_tests::COPY_CHAIN_STEPS.with(|steps| steps.set(steps.get() + 1));
                if let Some(paths) = killed.remove(effects.store_roots[index].0.as_str()) {
                    for path in paths {
                        if !removed.insert(path) {
                            continue;
                        }
                        if let Some(dependents) = readers.get(path) {
                            for dependent in dependents {
                                counts[*dependent] -= 1;
                                if counts[*dependent] == 0 {
                                    pending.push(*dependent);
                                }
                            }
                        }
                    }
                }
            }
            ended_nulls.retain(|key| {
                let path = key
                    .strip_prefix(NarrowingFact::NULL_KEY_PREFIX)
                    .unwrap_or(key);
                !live.contains(path) || removed.contains(path)
            });
        }
        if ended_nulls.is_empty()
            && !non_null_facts(&fx.narrowed).any(|key| {
                let (shared_kill, local_kill) = kills(key);
                shared_kill || local_kill
            })
        {
            return;
        }
        let mut loop_ended = Vec::new();
        fx.narrowed.retain(|key| {
            let (shared_kill, local_kill) = if key.null_place().is_some() {
                (false, ended_nulls.contains(&key.key))
            } else {
                kills(key)
            };
            if loop_head && key.narrows_type() && (local_kill || shared_kill) {
                loop_ended.push(key.clone());
            }
            if shared_kill {
                fx.ended_shared_narrowing.insert_fact(key.clone());
            }
            if local_kill {
                fx.ended_shared_narrowing.remove(key);
            }
            !shared_kill && !local_kill
        });
        for fact in loop_ended {
            fx.record_loop_ended_fact(&fact);
        }
    }

    pub(super) fn end_loop_narrowing(&self, pos: &Pos, fx: &mut FnCtx) {
        fx.loop_ended_narrowing.push(Default::default());
        if !fx.has_narrowing_facts() {
            return;
        }
        if let Some(effects) = self
            .narrowing_analysis
            .as_ref()
            .and_then(|analysis| analysis.loops.get(&position_key(pos)))
        {
            if effects.dependent_stores.is_empty() {
                self.apply_flow_effects(effects, fx, true);
                return;
            }
            let mut resolved = effects.clone();
            let mut remaining: Vec<_> = resolved.dependent_stores.drain(..).collect();
            loop {
                self.apply_flow_effects(&resolved, fx, true);
                let mut changed = false;
                remaining.retain(|(path, field, sources)| {
                    if sources.iter().all(|source| {
                        fx.narrowed
                            .get(source)
                            .is_some_and(NarrowingFact::narrows_type)
                    }) {
                        return true;
                    }
                    resolved.nullable_stores.insert(path.clone());
                    if let Some(field) = field {
                        resolved.fields.insert(field.clone());
                    }
                    changed = true;
                    false
                });
                if !changed {
                    break;
                }
            }
        }
    }

    /// Adds each fact of `before` that the `do…while` test at `pos` gives
    /// on `true` (compiler.md §203.1 rule 4). The test of the resolved HIR
    /// supplies the facts, because the body is checked before the test.
    /// Such a fact holds before the loop and on the edge from the test
    /// back to the body.
    pub(super) fn enter_do_while_body(
        &self,
        pos: &Pos,
        before: &super::NarrowingFacts,
        fx: &mut FnCtx,
    ) {
        let Some(test) = self
            .narrowing_analysis
            .as_ref()
            .and_then(|analysis| analysis.do_while_tests.get(&position_key(pos)))
        else {
            return;
        };
        let notes = fx.ended_shared_narrowing.clone();
        let (on_true, _) = self.narrowing_paths(test, fx);
        fx.ended_shared_narrowing = notes;
        for fact in on_true {
            if before
                .get(fact.key.as_str())
                .is_some_and(|prior| prior.kind == fact.kind)
            {
                fx.ended_shared_narrowing.remove(&fact.key);
                fx.narrowed.replace_fact(fact);
            }
        }
    }

    pub(super) fn end_scope_narrowing(&self, fx: &mut FnCtx) {
        if !fx.has_narrowing_facts() {
            return;
        }
        if fx.scopes.last().is_some_and(|scope| scope.dispose_on_exit) {
            self.apply_narrowing_effects(
                &hir::NarrowingEffects {
                    script: true,
                    ..Default::default()
                },
                fx,
            );
        }
    }
}

impl Checker<'_> {
    pub(super) fn body_narrowing_effects(
        &self,
        body: &[hir::Stmt],
        fx: &FnCtx,
        incoming: &super::NarrowingFacts,
        notes: &super::NarrowingFacts,
    ) -> Option<hir::NarrowingEffects> {
        (fx.has_narrowing_facts() || !incoming.is_empty() || !notes.is_empty()).then(|| {
            hir::NarrowingEffects::body(
                body,
                self.narrowing_classes(),
                self.narrowing_helpers(),
                hir::StoreTypes::Checked(&|ty| self.apparent_type(ty)),
            )
        })
    }
}

impl<'p> Checker<'p> {
    /// compiler.md §394 rules 1, 2, and 4: intersect executed and skipped facts.
    pub(super) fn join_skipped_operand(fx: &mut FnCtx<'p>, skipped: super::LoopEdge) {
        let executed = Self::flow_edge_leaving_scopes(fx, fx.scopes.len());
        Self::join_flow_edges(fx, vec![skipped, executed]);
    }
}

impl<'p> FnCtx<'p> {
    pub(super) fn has_narrowing_facts(&self) -> bool {
        !self.finally_ended_narrowing.is_empty()
            || !self.narrowed.is_empty()
            || self
                .loop_ended_narrowing
                .iter()
                .any(|notes| !notes.is_empty())
            || !self.ended_shared_narrowing.is_empty()
            || !self.shadowed_narrowing_scopes.is_empty()
    }

    pub(super) fn narrowing_note_paths(&self) -> std::collections::HashSet<NarrowingFact> {
        self.narrowed
            .union(&self.ended_shared_narrowing)
            .cloned()
            .collect()
    }

    pub(super) fn finish_narrowing_join(
        &mut self,
        eligible: &std::collections::HashSet<NarrowingFact>,
    ) {
        self.ended_shared_narrowing
            .retain(|key| eligible.contains(key) && !self.narrowed.contains(key));
    }

    /// [`Self::finish_narrowing_join`] with a test in place of a set. A
    /// write to a shared set copies the set, so the write runs only for
    /// a removal.
    pub(super) fn finish_narrowing_join_where(&mut self, eligible: impl Fn(&str) -> bool) {
        let keep = |key: &NarrowingFact| eligible(key) && !self.narrowed.contains(key);
        if self.ended_shared_narrowing.iter().all(keep) {
            return;
        }
        let narrowed = &self.narrowed;
        self.ended_shared_narrowing
            .retain(|key| eligible(key) && !narrowed.contains(key));
    }

    /// Removes each fact and each note of the path `key` and of each path
    /// under it. A set is written only if it holds such a key, and the
    /// test is a lookup by key, not a scan.
    pub(super) fn end_path_facts(&mut self, key: &str) {
        use std::ops::Bound;
        // Each key with the prefix `key.` is in the range from `key.` to
        // `key/`: `/` follows `.`.
        let (prefix, end) = (format!("{key}."), format!("{key}/"));
        let held = |facts: &std::collections::BTreeSet<NarrowingFact>| {
            facts.contains(key)
                || facts
                    .range::<str, _>((
                        Bound::Included(prefix.as_str()),
                        Bound::Excluded(end.as_str()),
                    ))
                    .next()
                    .is_some()
        };
        let ends = |path: &NarrowingFact| path == key || path.starts_with(&prefix);
        if held(&self.ended_shared_narrowing) {
            self.ended_shared_narrowing.retain(|path| !ends(path));
        }
        if held(&self.narrowed) {
            self.narrowed.retain(|path| !ends(path));
        }
    }

    /// Removes each fact of `facts` from the flow facts. The set is not
    /// written when it holds none of them.
    pub(super) fn remove_facts(&mut self, facts: &[NarrowingFact]) {
        if facts.iter().any(|fact| self.narrowed.contains(fact)) {
            self.narrowed.retain(|key| !facts.contains(key));
        }
    }

    /// Adds each fact of `facts` to the flow facts. The set is not written
    /// when `facts` is empty.
    pub(super) fn add_facts(&mut self, facts: &[NarrowingFact]) {
        if !facts.is_empty() {
            self.narrowed.extend_facts(facts.iter().cloned());
        }
    }

    /// The facts that hold on each of two paths (compiler.md §162). A fact
    /// comes from `left`, as `BTreeSet::intersection` gives it. If one set
    /// holds the other, the result shares that set and copies no fact.
    pub(super) fn joined_facts(
        left: &super::NarrowingFacts,
        right: &super::NarrowingFacts,
    ) -> super::NarrowingFacts {
        // One walk over the two sorted sets: `left_in` is true while each
        // key of `left` is in `right`, and `right_in` while each fact of
        // `right` is in `left` with the same class and kind.
        let (mut left_in, mut right_in) = (true, true);
        let (mut lefts, mut rights) = (left.iter(), right.iter());
        let (mut fact, mut other) = (lefts.next(), rights.next());
        while left_in || right_in {
            match (fact, other) {
                (None, None) => break,
                (Some(_), None) => left_in = false,
                (None, Some(_)) => right_in = false,
                (Some(next), Some(next_other)) => match next.key.cmp(&next_other.key) {
                    std::cmp::Ordering::Less => {
                        left_in = false;
                        fact = lefts.next();
                        continue;
                    }
                    std::cmp::Ordering::Greater => {
                        right_in = false;
                        other = rights.next();
                        continue;
                    }
                    std::cmp::Ordering::Equal => {
                        right_in &=
                            next.shared == next_other.shared && next.kind == next_other.kind;
                        fact = lefts.next();
                        other = rights.next();
                        continue;
                    }
                },
            }
            break;
        }
        if left_in {
            return left.clone();
        }
        if right_in {
            return right.clone();
        }
        left.intersection(right).cloned().collect()
    }
}

fn path_kills(key: &NarrowingFact, effects: &hir::NarrowingEffects) -> (bool, bool) {
    if let crate::check::narrowing_fact::FactKind::ElementCheck {
        receiver,
        key: element,
        ..
    } = &key.kind
    {
        let killed = effects
            .stores
            .iter()
            .any(|stored| receiver == stored || receiver.starts_with(&format!("{stored}.")))
            || effects
                .indexed_stores
                .contains(&(receiver.clone(), Some(element.clone())));
        return (false, killed);
    }
    // compiler.md §378 rules 4 and 5: a store to the place or to a prefix
    // of its path in the flow of the function ends its null fact. A call
    // and a store in a lambda do not, and C17 does not apply.
    if let Some(place) = key.null_place() {
        return (false, place.stored_by(effects));
    }
    let root = super::stmt::root_of(key);
    let global = root.starts_with("[[global]]");
    let shared_kill = shared_path_kills(key, effects);
    let local_kill = effects.nullable_store_ends(key)
        || !global
            && effects
                .locals
                .iter()
                .chain(&effects.reference_stores)
                .any(|stored| {
                    key.key == *stored && !stored.contains('.')
                        || key.starts_with(&format!("{stored}."))
                });
    (shared_kill, local_kill)
}

fn shared_path_kills(key: &NarrowingFact, effects: &hir::NarrowingEffects) -> bool {
    effects
        .called_stores
        .iter()
        .any(|stored| key.key == *stored || key.starts_with(&format!("{stored}.")))
        || key.shared
            && (effects.script
                || key.split('.').skip(1).enumerate().any(|(index, field)| {
                    effects.fields.contains(field)
                        || index + 2 < key.split('.').count()
                            && effects.replaced_fields.contains(field)
                }))
        || effects.globals.iter().any(|name| {
            let stored = format!("[[global]]{}", name.full_text());
            key.key == *stored || key.starts_with(&format!("{stored}."))
        })
}

/// The first key after each key with the prefix
/// [`NarrowingFact::NULL_KEY_PREFIX`]: `]` is followed by `^`.
const NULL_KEYS_END: &str = "[[null]^";

/// The facts of `facts` that are not null facts. The null facts have one
/// key prefix, so they are one range of the sorted set.
fn non_null_facts(
    facts: &std::collections::BTreeSet<NarrowingFact>,
) -> impl Iterator<Item = &NarrowingFact> {
    use std::ops::Bound;
    facts
        .range::<str, _>((
            Bound::Unbounded,
            Bound::Excluded(NarrowingFact::NULL_KEY_PREFIX),
        ))
        .chain(facts.range::<str, _>((Bound::Included(NULL_KEYS_END), Bound::Unbounded)))
}

/// The keys of the null facts of `facts` that a store in `effects` ends
/// (compiler.md §378 rule 4), as [`path_kills`] gives them. Each store is
/// a lookup by key, so the cost does not grow with the count of facts.
fn ended_null_facts(
    facts: &std::collections::BTreeSet<NarrowingFact>,
    effects: &hir::NarrowingEffects,
) -> Vec<String> {
    use std::ops::Bound;
    let mut ended = Vec::new();
    for local in &effects.locals {
        let key = NarrowingFact::null_key(local);
        if facts
            .get(key.as_str())
            .and_then(NarrowingFact::null_place)
            .is_some_and(|place| place.is_local())
        {
            ended.push(key);
        }
    }
    for stored in &effects.stores {
        let key = NarrowingFact::null_key(stored);
        if facts
            .get(key.as_str())
            .and_then(NarrowingFact::null_place)
            .is_some_and(|place| !place.is_local())
        {
            ended.push(key.clone());
        }
        // Each key with the prefix `key.` is in the range from `key.` to
        // `key/`: `/` follows `.`.
        let (low, high) = (format!("{key}."), format!("{key}/"));
        ended.extend(
            facts
                .range::<str, _>((
                    Bound::Included(low.as_str()),
                    Bound::Excluded(high.as_str()),
                ))
                .filter(|fact| fact.null_place().is_some())
                .map(|fact| fact.key.clone()),
        );
    }
    ended
}

/// The line of the store of `null` that `value` holds: the `null` literal,
/// stored at `line`, or a place that has the null fact (compiler.md §378
/// rule 2).
fn null_value_line(value: &hir::Expr, line: u32, fx: &FnCtx) -> Option<u32> {
    if matches!(value.kind, ExprKind::Null) {
        return Some(line);
    }
    if let Some(line) = null_copy_line(value, fx) {
        return Some(line);
    }
    // compiler.md §398 rule 2: a member path of a never read stays never.
    let mut root = value;
    while let ExprKind::Field { obj, .. } = &root.kind {
        root = obj;
        if path_key(root).is_some_and(|path| {
            fx.narrowed
                .get(path.as_str())
                .is_some_and(NarrowingFact::narrows_type)
        }) {
            if let Some(line) = null_copy_line(root, fx) {
                return Some(line);
            }
        }
    }
    None
}

/// The line of the store of `null` of the place `value`, if the place has
/// the null fact (compiler.md §378 rule 2).
pub(super) fn null_copy_line(value: &hir::Expr, fx: &FnCtx) -> Option<u32> {
    // compiler.md §402 rules 1 and 2: a never operand adds no fact.
    if let Some(line) = fx.never_values.get(&value.pos) {
        return Some(*line);
    }
    if let ExprKind::Cond { then, els, .. } = &value.kind {
        let left = null_copy_line(then, fx);
        let right = null_copy_line(els, fx);
        return match (
            fx.never_values.contains_key(&then.pos),
            fx.never_values.contains_key(&els.pos),
        ) {
            (true, false) => right,
            (false, true) => left,
            _ => left.and(right),
        };
    }
    let source = path_key(value)?;
    fx.narrowed
        .get(NarrowingFact::null_key(&source).as_str())
        .and_then(NarrowingFact::null_place)
        .map(|place| place.line)
}

/// compiler.md §162 rule 3 keeps a whole-local fact through a non-null store.
fn loop_path_kills(key: &NarrowingFact, effects: &hir::NarrowingEffects) -> (bool, bool) {
    if !key.narrows_type() {
        return path_kills(key, effects);
    }
    let shared_kill = shared_path_kills(key, effects);
    let local_kill = effects.nullable_store_ends(key)
        || !super::stmt::root_of(key).starts_with("[[global]]")
            && effects
                .locals
                .iter()
                .chain(&effects.reference_stores)
                .any(|stored| key.starts_with(&format!("{stored}.")));
    (shared_kill, local_kill)
}

/// The location that a condition operand tests: the target of an assignment
/// expression, else the operand (compiler.md §159 rule 1a).
fn assignment_target(operand: &hir::Expr) -> &hir::Expr {
    match &operand.kind {
        ExprKind::Assign {
            op: None, target, ..
        } => target,
        _ => operand,
    }
}

/// True when a value of type `ty` is never absent. A type parameter with no
/// constraint can be a nullable type, and the poison type states nothing, so
/// neither counts (compiler.md §219.1 rule 4). The match names each type, so
/// a new type must state its absence. `check_expr` makes a `void` operand
/// the poison expression, so an operand never has the type `Void`.
fn has_no_absence(ty: &Type, apparent_type: &impl Fn(&Type) -> Type) -> bool {
    match apparent_type(ty) {
        Type::ConstrainedInstance(instance) => has_no_absence(&instance.instance, apparent_type),
        Type::Null | Type::Nullable(_, _) | Type::TypeParameter(_) | Type::Error | Type::Void => {
            false
        }
        Type::GenericUnion(members) => members
            .iter()
            .all(|member| has_no_absence(member, apparent_type)),
        Type::I8
        | Type::U8
        | Type::I16
        | Type::U16
        | Type::I32
        | Type::U32
        | Type::I64
        | Type::U64
        | Type::F32
        | Type::F64
        | Type::F16
        | Type::Bool
        | Type::Str
        | Type::Date
        | Type::RegExp
        | Type::TaskGroup
        | Type::Object
        | Type::Class(_)
        | Type::Interface(_)
        | Type::GenericNumber
        | Type::Enum(_)
        | Type::StringAlias(_)
        | Type::FixedArray(_, _)
        | Type::Array(_)
        | Type::Map(_, _)
        | Type::Set(_)
        | Type::Worker(_, _)
        | Type::Inbox(_)
        | Type::Outbox(_)
        | Type::Func(_)
        | Type::Generator(_)
        | Type::AsyncHandle(_)
        | Type::IterResult(_) => true,
    }
}

/// The facts that both arms give: the same path with the same kind. The
/// result is shared if either fact is shared (compiler.md §227.1 rule 3).
fn facts_on_both_arms(left: Vec<NarrowingFact>, right: &[NarrowingFact]) -> Vec<NarrowingFact> {
    left.into_iter()
        .filter_map(|mut fact| {
            let other = right
                .iter()
                .find(|other| other.key == fact.key && other.kind == fact.kind)?;
            fact.shared |= other.shared;
            Some(fact)
        })
        .collect()
}

/// Narrowing facts derived from a checked leaf condition: paths known
/// non-null or known present when the condition is true / false.
/// `Checker::narrowing_paths` splits `&&` and `||` and applies the kills
/// of compiler.md §124 before it reaches a leaf.
pub(super) fn leaf_paths(
    cond: &hir::Expr,
    apparent_type: impl Fn(&Type) -> Type,
    classes: &[hir::ClassDef],
) -> (Vec<NarrowingFact>, Vec<NarrowingFact>) {
    fn const_bindings(value: &hir::Expr) -> Vec<(String, String)> {
        let mut bindings = Vec::new();
        let mut receiver = value;
        loop {
            match &receiver.kind {
                ExprKind::Index {
                    obj,
                    index,
                    element_key,
                    ..
                } => {
                    if let (ExprKind::Local(name, _, _), Some(identity)) =
                        (&index.kind, element_key)
                    {
                        if identity.starts_with("const:") {
                            bindings.push((name.clone(), identity.clone()));
                        }
                    }
                    receiver = obj;
                }
                ExprKind::Field { obj, .. } => receiver = obj,
                _ => break,
            }
        }
        bindings
    }
    let fact = |value: &hir::Expr| {
        let key = path_key(value)?;
        let kind = match &value.kind {
            ExprKind::Index {
                obj,
                element_key: Some(element),
                ..
            } => crate::check::narrowing_fact::FactKind::ElementCheck {
                receiver: path_key(obj)?,
                key: element.clone(),
                const_bindings: const_bindings(value),
            },
            _ => crate::check::narrowing_fact::FactKind::Narrowing,
        };
        Some(NarrowingFact {
            key,
            kind,
            shared: value.is_shared_location(classes),
        })
    };
    if let Some(value) = super::exception::instanceof_narrowed_value(cond) {
        return (fact(value).into_iter().collect(), Vec::new());
    }
    if let ExprKind::AbsenceTest { value, negated } = &cond.kind {
        if let Some(key) = fact(value) {
            return if *negated {
                (vec![key], Vec::new())
            } else {
                (Vec::new(), vec![key])
            };
        }
        return (Vec::new(), Vec::new());
    }
    if let ExprKind::Binary { op, left, right } = &cond.kind {
        // The fact of `operand` when `operand` can be absent.
        let nullable_fact = |operand: &hir::Expr| {
            let target = assignment_target(operand);
            let compared_type = if matches!(target.kind, ExprKind::Index { .. }) {
                &target.ty
            } else {
                &operand.ty
            };
            matches!(apparent_type(compared_type), Type::Nullable(_, _))
                .then(|| fact(target))
                .flatten()
        };
        let equal = matches!(op, BinOp::Eq | BinOp::StrEq);
        match op {
            BinOp::Eq | BinOp::Ne | BinOp::StrEq | BinOp::StrNe => {
                let null_test = if matches!(left.kind, ExprKind::Null) {
                    Some(right)
                } else if matches!(right.kind, ExprKind::Null) {
                    Some(left)
                } else {
                    None
                };
                if let Some(tested) = null_test {
                    return match nullable_fact(tested) {
                        // `p === null` → p is non-null when false.
                        Some(key) if equal => (Vec::new(), vec![key]),
                        // `p !== null` → p is non-null when true.
                        Some(key) => (vec![key], Vec::new()),
                        None => (Vec::new(), Vec::new()),
                    };
                }
                // §219.1 rule 4: equality with a value that has no absence
                // shows that the other operand is present.
                let present = |value: &hir::Expr| has_no_absence(&value.ty, &apparent_type);
                let tested = if present(right) {
                    nullable_fact(left)
                } else if present(left) {
                    nullable_fact(right)
                } else {
                    None
                };
                match tested {
                    Some(key) if equal => (vec![key], Vec::new()),
                    Some(key) => (Vec::new(), vec![key]),
                    None => (Vec::new(), Vec::new()),
                }
            }
            _ => (Vec::new(), Vec::new()),
        }
    } else {
        (Vec::new(), Vec::new())
    }
}

impl Checker<'_> {
    /// Records each synthesized helper once, when the checker creates it.
    pub(super) fn push_narrowing_helper(&mut self, helper: hir::Function) {
        self.narrowing_helper_symbols.insert(helper.symbol.clone());
        self.functions.push(helper);
    }
}

impl Checker<'_> {
    /// Compares retained entry facts with stores from the final checked body (§162 rule 3b).
    pub(super) fn check_loop_stores<'a>(
        &mut self,
        body: &[hir::Stmt],
        expressions: impl Iterator<Item = &'a hir::Expr>,
        kept: &super::NarrowingFacts,
    ) {
        if self.narrowing_analysis.is_none() || kept.is_empty() {
            return;
        }
        let mut effects = hir::NarrowingEffects::body(
            body,
            &self.classes,
            self.narrowing_helpers(),
            hir::StoreTypes::Checked(&|ty| self.apparent_type(ty)),
        );
        for expression in expressions {
            effects.merge(expression.narrowing_effects(
                &self.classes,
                self.narrowing_helpers(),
                hir::StoreTypes::Checked(&|ty| self.apparent_type(ty)),
            ));
        }
        for diagnostic in checked_loop_store_diagnostics(effects, kept) {
            self.reject_subset(
                RejectionSite::NullableMember,
                diagnostic.message,
                diagnostic.pos,
            );
        }
    }
}

/// The checked store type and the retained entry fact have separate derivations.
fn checked_loop_store_diagnostics(
    effects: hir::NarrowingEffects,
    kept: &super::NarrowingFacts,
) -> Vec<crate::diag::Diagnostic> {
    let mut errors = Vec::new();
    for (path, pos) in effects.nullable_store_sites {
        if let Some(fact) = kept.iter().find(|fact| {
            fact.narrows_type() && (fact.key == path || fact.starts_with(&format!("{path}.")))
        }) {
            errors.push(loop_store_diagnostic(&fact.key, pos));
        }
    }
    for (field, pos) in effects.nullable_field_store_sites {
        if errors.iter().any(|error| error.pos == pos) {
            continue;
        }
        if let Some(fact) = kept.iter().find(|fact| {
            fact.narrows_type()
                && fact.shared
                && fact.split('.').skip(1).any(|segment| segment == field)
        }) {
            errors.push(loop_store_diagnostic(&fact.key, pos));
        }
    }
    errors
}

fn loop_store_diagnostic(path: &str, pos: Pos) -> crate::diag::Diagnostic {
    let path = hir::source_name(path.strip_prefix("[[global]]").unwrap_or(path));
    super::rejection::diagnostic(
        RejectionSite::NullableMember,
        format!("`{path}` may be null at the loop head: this store can set it to null\nnote: the loop keeps the null check of `{path}` made before the loop"),
        pos,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lookup by key of `ended_null_facts` gives the null facts that
    /// `path_kills` ends, for each store and each local write; the facts
    /// that are not null facts are not in its result and are each in
    /// `non_null_facts`.
    /// Cost: less than 0.01 seconds; no compiler or engine subprocess.
    #[test]
    fn the_null_fact_lookup_agrees_with_path_kills() {
        let paths = [
            "x",
            "xy",
            "this.a",
            "this.a.b",
            "this.ab",
            "this.a$",
            "h.a",
            "[[global]]g",
            "[[global]]g.f",
        ];
        let mut facts: std::collections::BTreeSet<NarrowingFact> = paths
            .iter()
            .map(|path| NarrowingFact::null(path, 1))
            .collect();
        for path in ["this.a", "x", "[[global]]g", "[[null]", "[[null]^z"] {
            facts.insert(NarrowingFact {
                key: path.into(),
                shared: false,
                kind: crate::check::narrowing_fact::FactKind::Narrowing,
            });
        }
        let mut ended_any = 0;
        for name in ["x", "this", "this.a", "this.a.b", "h", "[[global]]g", "y"] {
            for local in [false, true] {
                let mut effects = hir::NarrowingEffects::default();
                if local {
                    effects.locals.insert(name.into());
                } else {
                    effects.stores.insert(name.into());
                }
                let mut found = ended_null_facts(&facts, &effects);
                found.sort();
                let expected: Vec<String> = facts
                    .iter()
                    .filter(|fact| fact.null_place().is_some() && path_kills(fact, &effects).1)
                    .map(|fact| fact.key.clone())
                    .collect();
                assert_eq!(found, expected, "{name} local {local}");
                ended_any += found.len();
            }
        }
        assert!(ended_any > 0);
        let others: Vec<_> = non_null_facts(&facts)
            .map(|fact| fact.key.as_str())
            .collect();
        assert_eq!(
            others,
            ["[[global]]g", "[[null]", "[[null]^z", "this.a", "x"]
        );
    }

    /// Cost: less than 0.01 seconds for four HIR bodies; no compiler or engine subprocess.
    #[test]
    fn checked_field_store_closes_retained_facts_through_any_receiver() {
        for receiver in ["h", "k"] {
            for nullable in [false, true] {
                let ty = Type::Nullable(
                    Box::new(Type::Class(crate::types::ClassId(0))),
                    crate::types::Absence::Null,
                );
                let pos = Pos::new("field.ts", 4, 3);
                let expression = |kind, ty| hir::Expr {
                    pending_work: None,
                    kind,
                    ty,
                    pos: pos.clone(),
                };
                let target = expression(
                    ExprKind::Field {
                        obj: Box::new(expression(
                            ExprKind::Local(
                                receiver.into(),
                                Type::Class(crate::types::ClassId(1)),
                                true,
                            ),
                            Type::Class(crate::types::ClassId(1)),
                        )),
                        name: "f".into(),
                    },
                    ty.clone(),
                );
                let value = expression(
                    ExprKind::Local("p".into(), ty.clone(), true),
                    if nullable {
                        ty
                    } else {
                        Type::Class(crate::types::ClassId(0))
                    },
                );
                let store = expression(
                    ExprKind::Assign {
                        update: None,
                        op: None,
                        target: Box::new(target),
                        value: Box::new(value),
                    },
                    Type::Void,
                );
                let body = [hir::Stmt::Expr(store)];
                let kept = [NarrowingFact {
                    key: "h.f".into(),
                    shared: true,
                    kind: super::super::narrowing_fact::FactKind::Narrowing,
                }]
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
                .into();
                // The nullable body violates the entry invariant. No derived summary record changes.
                let effects = hir::NarrowingEffects::body(
                    &body,
                    &[],
                    &Default::default(),
                    hir::StoreTypes::Checked(&Type::clone),
                );
                let errors = checked_loop_store_diagnostics(effects, &kept);
                assert_eq!(errors.len(), usize::from(nullable));
                if nullable {
                    assert_eq!(errors[0].code, crate::diag::RuleCode::S011);
                    assert_eq!(errors[0].pos, pos);
                    assert_eq!(errors[0].divergence, None);
                    assert!(errors[0]
                        .message
                        .contains("loop keeps the null check of `h.f`"));
                }
            }
        }
    }

    // compiler.md §398 rule 2: test the value fact without a rejected member use.
    // Cost: six HIR reads; no compiler or native subprocess.
    #[test]
    fn never_value_stores_keep_the_null_fact() {
        for non_null in [false, true] {
            let mut fx = FnCtx::new(
                Type::Void,
                false,
                None,
                crate::check::Evaluation::AtOnce,
                Default::default(),
            );
            fx.narrowed.insert(NarrowingFact::null("cur", 7));
            if non_null {
                fx.narrowed.insert(NarrowingFact {
                    key: "cur".into(),
                    shared: false,
                    kind: crate::check::narrowing_fact::FactKind::Narrowing,
                });
            }
            let mut value = hir::Expr {
                pending_work: None,
                kind: ExprKind::Local("cur".into(), Type::Null, true),
                ty: Type::Null,
                pos: Pos::new("test.ts", 9, 1),
            };
            assert_eq!(null_value_line(&value, 9, &fx), Some(7));
            for field in ["next", "next"] {
                value = hir::Expr {
                    pending_work: None,
                    kind: ExprKind::Field {
                        obj: Box::new(value),
                        name: field.into(),
                    },
                    ty: Type::Null,
                    pos: Pos::new("test.ts", 9, 1),
                };
                assert_eq!(null_value_line(&value, 9, &fx), non_null.then_some(7));
            }
        }
    }

    #[test]
    fn scope_exit_discards_only_facts_that_need_its_const_binding() {
        use crate::check::narrowing_fact::FactKind;
        for nested in [false, true] {
            let mut fx = FnCtx::new(
                Type::Void,
                false,
                None,
                crate::check::Evaluation::AtOnce,
                Default::default(),
            );
            let mut scope = super::super::Scope::default();
            scope.const_keys.insert("i".into(), "inner-i".into());
            scope.vars.insert(
                "i".into(),
                super::super::Local {
                    annotated: false,
                    ty: Type::I32,
                    mutable: false,
                    async_origins: Default::default(),
                    caught: false,
                    function_value_required: None,
                    assignment: Default::default(),
                },
            );
            fx.scopes.push(scope);
            let mut keys = Vec::new();
            for identity in ["inner-i", "outer-i"] {
                let receiver = if nested {
                    format!("xs.[[element:{identity}]]")
                } else {
                    "xs".into()
                };
                let element = if nested { "int:0" } else { identity };
                let key = format!("{receiver}.[[element:{element}]]");
                keys.push(key.clone());
                fx.narrowed.insert_fact(NarrowingFact {
                    key,
                    shared: false,
                    kind: FactKind::ElementCheck {
                        receiver,
                        key: if nested {
                            "int:0".into()
                        } else {
                            identity.into()
                        },
                        const_bindings: vec![("i".into(), identity.into())],
                    },
                });
            }
            fx.pop_scope();
            assert!(!fx.narrowed.contains(&keys[0]));
            assert!(fx.narrowed.contains(&keys[1]));
        }
    }

    #[test]
    fn final_checked_body_must_preserve_the_retained_loop_fact() {
        for path in ["a", "[[global]][[identity:module:00]]a"] {
            let kept = super::super::NarrowingFacts::from(std::collections::BTreeSet::from([
                NarrowingFact {
                    kind: crate::check::narrowing_fact::FactKind::Narrowing,
                    key: path.into(),
                    shared: false,
                },
            ]));
            for (ty, rejected) in [
                (Type::Null, true),
                (Type::Class(crate::types::ClassId(0)), false),
            ] {
                let pos = Pos::new("test.ts", 3, 5);
                let value = hir::Expr {
                    pending_work: None,
                    kind: ExprKind::Local("p".into(), ty.clone(), false),
                    ty,
                    pos: pos.clone(),
                };
                let target = hir::Expr {
                    pending_work: None,
                    kind: if let Some(symbol) = path.strip_prefix("[[global]]") {
                        ExprKind::Global(hir::Symbol::from_full_text(symbol), true)
                    } else {
                        ExprKind::Local(
                            path.into(),
                            Type::Nullable(
                                Box::new(Type::Class(crate::types::ClassId(0))),
                                crate::types::Absence::Null,
                            ),
                            true,
                        )
                    },
                    ty: Type::Nullable(
                        Box::new(Type::Class(crate::types::ClassId(0))),
                        crate::types::Absence::Null,
                    ),
                    pos: pos.clone(),
                };
                let store = hir::Expr {
                    pending_work: None,
                    kind: ExprKind::Assign {
                        update: None,
                        op: None,
                        target: Box::new(target),
                        value: Box::new(value),
                    },
                    ty: Type::Class(crate::types::ClassId(0)),
                    pos: pos.clone(),
                };
                // Build the violating body. Do not alter a summary record after its derivation.
                let body = [hir::Stmt::Expr(store)];
                let effects = hir::NarrowingEffects::body(
                    &body,
                    &[],
                    &Default::default(),
                    hir::StoreTypes::Checked(&Type::clone),
                );
                let errors = checked_loop_store_diagnostics(effects, &kept);
                assert_eq!(!errors.is_empty(), rejected);
                if rejected {
                    assert_eq!(errors[0].code, crate::diag::RuleCode::S011);
                    assert_eq!(errors[0].divergence, None);
                    assert_eq!(errors[0].pos, pos);
                    assert_eq!(
                        errors[0].message,
                        "`a` may be null at the loop head: this store can set it to null\nnote: the loop keeps the null check of `a` made before the loop"
                    );
                }
            }
        }
    }

    fn fact(
        key: &str,
        kind: crate::check::narrowing_fact::FactKind,
        shared: bool,
    ) -> NarrowingFact {
        NarrowingFact {
            key: key.into(),
            shared,
            kind,
        }
    }

    #[test]
    fn both_arms_match_on_path_and_kind_and_join_shared() {
        use crate::check::narrowing_fact::FactKind;
        let element = FactKind::ElementCheck {
            receiver: "xs".into(),
            key: "int:0".into(),
            const_bindings: Vec::new(),
        };
        let left = vec![
            fact("a", FactKind::Narrowing, false),
            fact("b", FactKind::Narrowing, false),
            fact("c", FactKind::Narrowing, false),
        ];
        let right = vec![
            fact("a", FactKind::Narrowing, true),
            fact("c", element.clone(), false),
            fact("d", FactKind::Narrowing, false),
        ];
        let both = facts_on_both_arms(left, &right);
        // Rule 1: only `a` is on both arms. Rule 3: `c` has two kinds, so it
        // gives no fact, and the fact of `a` is shared because one arm is.
        assert_eq!(both.len(), 1);
        assert_eq!(both[0].key, "a");
        assert_eq!(both[0].kind, FactKind::Narrowing);
        assert!(both[0].shared);
        let same = facts_on_both_arms(
            vec![fact("c", element.clone(), false)],
            &[fact("c", element.clone(), false)],
        );
        assert_eq!(same.len(), 1);
        assert_eq!(same[0].kind, element);
        assert!(!same[0].shared);
    }

    fn checks(body: &str) -> Result<(), Vec<crate::Diagnostic>> {
        let source = format!(
            "class H {{ f: string | null = null; }}\n\
             let g: string | null = null;\n\
             function call(): boolean {{ return true; }}\n\
             function body(a: string | null, b: string | null, h: H, xs: (string | null)[]): i32 {{\n\
             {body}\n\
             return 0;\n\
             }}\n\
             export function main(): void {{ print(`${{body(null, null, new H(), [null])}}`); }}\n"
        );
        crate::check_program(&[crate::SourceFile::entry("or.ts", &source)]).map(|_| ())
    }

    fn rejects_s011(body: &str) -> Vec<crate::Diagnostic> {
        let errors = checks(body).expect_err(body);
        assert_eq!(errors.len(), 1, "{body}: {errors:?}");
        assert_eq!(errors[0].code, crate::diag::RuleCode::S011, "{body}");
        errors
    }

    #[test]
    fn a_fact_on_both_arms_of_or_narrows() {
        for body in [
            // Rule 1.
            r#"if (a === "x" || a === "y") { return a.length; }"#,
            r#"if (a === "x" || a === "y" || a === "z") { return a.length; }"#,
            r#"if (a !== null || a === "y") { return a.length; }"#,
            r#"return a === "x" || a === "y" ? a.length : 0;"#,
            r#"if (h.f === "x" || h.f === "y") { return h.f.length; }"#,
            // Rule 2.
            r#"if (a !== "x" && a !== "y") { return 0; } return a.length;"#,
            r#"if (!(a === "x" || a === "y")) { return 0; } return a.length;"#,
            // Rule 4: a call in `b` does not end the fact of `a`, because
            // `b` does not run when `a` decides; `b` tests after the call.
            r#"if (g === "x" || (call() && g === "y")) { return g.length; }"#,
            // Rule 4: a local fact stays through a call in `b`.
            r#"if (a === "x" || (a === "y" && call())) { return a.length; }"#,
        ] {
            assert!(checks(body).is_ok(), "{body}: {:?}", checks(body));
        }
    }

    #[test]
    fn a_fact_on_one_arm_or_ended_in_b_gives_no_narrowing() {
        for body in [
            // Rule 6: a fact on one arm only.
            r#"if (a === "x" || b === "y") { return a.length; }"#,
            r#"if (a === "x" || a === null) { return a.length; }"#,
            r#"if (a === "x" && b === "y") { return 0; } return a.length;"#,
            // Rule 4: a call in `b` after its test ends the shared fact of `b`.
            r#"if (g === "x" || (g === "y" && call())) { return g.length; }"#,
            r#"if (h.f === "x" || (h.f === "y" && call())) { return h.f.length; }"#,
            // Rule 3: the joined fact is shared, so a later call ends it.
            r#"if (h.f === "x" || h.f === "y") { call(); return h.f.length; }"#,
        ] {
            rejects_s011(body);
        }
    }

    #[test]
    fn an_element_check_on_both_arms_selects_the_checked_diagnostic() {
        let checked = rejects_s011(
            r#"const i: i32 = 0; if (xs[i] === "x" || xs[i] === "y") { return xs[i].length; }"#,
        );
        assert_eq!(
            checked[0].divergence,
            Some(crate::divergence::Divergence::IndexedReadNullCheck)
        );
        let unchecked = rejects_s011(
            r#"const i: i32 = 0; if (xs[i] === "x" || b === "y") { return xs[i].length; }"#,
        );
        assert_eq!(unchecked[0].divergence, None);
    }
}

#[cfg(test)]
mod cost_tests;
