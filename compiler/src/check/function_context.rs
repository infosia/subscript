//! Maintains function scopes and synthetic owners (compiler.md §241 and §378).
use super::*;
impl<'p> FnCtx<'p> {
    pub(crate) fn new(
        ret: Type,
        is_generator: bool,
        this_ty: Option<Type>,
        evaluation: Evaluation,
        diagnostics: DiagnosticSink,
    ) -> Self {
        FnCtx {
            lambda_initializer: None,
            lexical_class: None,
            lexical_template: None,
            parameter_decisions: HashSet::new().into(),
            parameter_default: false,
            constructor_body: false,
            field_initializer: None,
            descriptor_default: None,
            descriptor_numeric_operand: false,
            arithmetic_write: false,
            frames: vec![Frame {
                null_exits: Default::default(),
                ret,
                result_kind: crate::check::expr::ContextKind::Contextual,
                is_generator,
                is_async: false,
                yield_ty: None,
                yield_annotated: false,
                is_lambda: false,
                contextual_void: false,
                inferred_void: None,
                rejects_return_operand: false,
                void_split: None,
                deferred: evaluation == Evaluation::Deferred,
                lambda_id: None,
                start: 0,
                captures: Vec::new().into(),
                this_ty: this_ty.clone(),
                missing_this_site: None,
                static_this_class: None,
                super_call_available: false,
            }]
            .into(),
            scopes: vec![{
                let mut scope = Scope::default();
                if let Some(ty) = this_ty {
                    scope.insert_local(
                        "this".to_string(),
                        Local {
                            annotated: false,
                            ty,
                            mutable: false,
                            async_origins: Default::default(),
                            caught: false,
                            function_value_required: None,
                            assignment: Default::default(),
                        },
                        false,
                    );
                }
                scope
            }]
            .into(),
            narrowed: Default::default(),
            never_values: Default::default(),
            shadowed_narrowing_scopes: Default::default(),
            ended_shared_narrowing: Default::default(),
            finally_ended_narrowing: Default::default(),
            failed_loop_finally_causes: Default::default(),
            loop_ended_narrowing: Default::default(),
            loop_depth: 0,
            adoptions: Vec::new(),
            switch_depth: 0,
            switch_break_facts: Vec::new().into(),
            loop_break_facts: Vec::new().into(),
            failed_loop_assumptions: Default::default(),
            flow_reachable: true,
            async_origins: Vec::new().into(),
            group_origins: HashSet::new(),
            async_operand_origins: Default::default(),
            synthetic_owners: Vec::new().into(),
            synthetic_owner_kinds: Vec::new().into(),
            diagnostics,
        }
    }

    /// Runs one owner and returns its body result and prefix, including after an early return.
    ///
    /// Place `Statement` before its statement and `Declarator` before its own `Let`.
    /// Place `ForInit` before the loop, `ForCond` at the loop-body head, and `ForUpdate` in the step.
    /// Place `ArrowBody` at the body head. `Initializer` and `SwitchCase` reject prefixes and return an empty prefix.
    #[must_use = "use the body result and place the returned prefix in its owner's statement list"]
    pub(super) fn with_synthetic_owner<R: SyntheticOwnerResult>(
        &mut self,
        kind: SyntheticOwnerKind,
        body: impl FnOnce(&mut Self) -> R,
    ) -> (R, SyntheticPrefix) {
        self.synthetic_owners.push(SyntheticPrefix::default());
        self.synthetic_owner_kinds.push(kind.clone());
        let mut result = body(self);
        let pos = result
            .expression_mut()
            .map(|expression| expression.pos.clone())
            .unwrap_or_else(|| kind.pos().clone());
        let rejects_prefix = matches!(
            kind,
            SyntheticOwnerKind::Initializer(_) | SyntheticOwnerKind::SwitchCase(_)
        );
        let mut prefix = self.synthetic_owners.pop().unwrap_or_default();
        self.synthetic_owner_kinds.pop();
        if rejects_prefix && !prefix.is_empty() {
            let (site, message) = match prefix.1 {
                Some(operand) => operand.initializer_rejection(),
                None => (
                    RejectionSite::InitializerNonPlaceOptionalReceiver,
                    "a non-place receiver of `??` or `?.` cannot be used in an initializer"
                        .to_owned(),
                ),
            };
            let diagnostic = diagnostic(site, message, pos.clone());
            self.diagnostics.push(diagnostic);
            prefix = SyntheticPrefix::default();
            if let Some(expression) = result.expression_mut() {
                expression.kind = hir::ExprKind::Null;
                expression.ty = Type::Error;
            }
        }
        (result, prefix)
    }

    /// Pushes a prefix statement that the operand `operand` needs.
    pub(super) fn push_logical_synthetic_prefix(
        &mut self,
        statement: hir::Stmt,
        operand: SyntheticUse,
    ) {
        let owner = self
            .synthetic_owners
            .last_mut()
            .expect("a synthetic prefix must have an owner");
        owner.1.get_or_insert(operand);
        owner.push(statement);
    }

    pub(super) fn push_synthetic_prefix(&mut self, statement: hir::Stmt) {
        self.synthetic_owners
            .last_mut()
            .expect("a synthetic prefix must have an owner")
            .push(statement);
    }

    /// Returns true if a local scope owns the name.
    pub(crate) fn owns_local_name(&self, name: &str) -> bool {
        self.scopes.iter().rev().any(|scope| {
            scope.vars.contains_key(name)
                || scope.pending.contains(name)
                || scope.switch_declarations.contains_key(name)
        })
    }

    /// Declares a local. Returns false if the current scope already contains the name.
    pub(crate) fn declare(&mut self, name: &str, local: Local, rejected: bool) -> bool {
        if let Some(scope) = self.scopes.last_mut() {
            if scope.vars.contains_key(name) {
                return false;
            }
            scope.pending.remove(name);
            scope.insert_local(name.to_string(), local, rejected);
            let prefix = format!("{name}.");
            // compiler.md §378 rule 1: the null fact of a place belongs to
            // the binding at the root of the place.
            let hidden = |key: &NarrowingFact| {
                key.key == name
                    || key.starts_with(&prefix)
                    || key.null_place().is_some_and(|place| place.rooted_at(name))
            };
            scope
                .shadowed_narrowing
                .extend_facts(self.narrowed.iter().filter(|key| hidden(key)).cloned());
            self.narrowed.retain(|key| !hidden(key));
            scope.shadowed_ended_shared.extend_facts(
                self.ended_shared_narrowing
                    .iter()
                    .filter(|key| *key == name || key.starts_with(&prefix))
                    .cloned(),
            );
            self.ended_shared_narrowing
                .retain(|key| key != name && !key.starts_with(&prefix));
            if !scope.shadowed_narrowing.is_empty() || !scope.shadowed_ended_shared.is_empty() {
                self.shadowed_narrowing_scopes.insert(self.scopes.len() - 1);
            }
        }
        true
    }

    /// Exits a scope and restores the facts hidden by its declarations.
    pub(crate) fn pop_scope(&mut self) {
        if let Some(scope) = self.scopes.pop() {
            self.finally_ended_narrowing
                .retain(|(_, scope)| *scope != Some(self.scopes.len()));
            self.shadowed_narrowing_scopes.remove(&self.scopes.len());
            if !scope.vars.is_empty() {
                self.narrowed.retain(|key| {
                    !scope.vars.contains_key(stmt::root_of(key))
                        && !key.leaves_const_scope(&scope.const_keys)
                });
            }
            if !scope.shadowed_narrowing.is_empty() {
                self.narrowed.extend_facts(scope.shadowed_narrowing);
            }
            if !scope.shadowed_ended_shared.is_empty() {
                self.ended_shared_narrowing
                    .extend_facts(scope.shadowed_ended_shared);
            }
        }
    }

    /// Removes a declaration reservation after the declaration fails.
    pub(crate) fn discard_pending(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.pending.remove(name);
        }
    }
}
