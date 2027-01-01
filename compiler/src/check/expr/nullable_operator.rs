//! Checks optional chains and nullish operands (compiler.md §195.4 and §237).
use super::*;
use crate::check::narrowing_fact::FactSet;
use crate::check::{rejection::RejectionSite, FnCtx};
use oxc_span::GetSpan;
impl<'p> Checker<'p> {
    pub(super) fn restore_nullable_storage(&self, expression: &mut hir::Expr) {
        let target = match &expression.kind {
            ExprKind::Assign {
                op: None, target, ..
            } => target.as_ref(),
            _ => expression,
        };
        let storage = if let ExprKind::Global(name, _) = &target.kind {
            self.globals
                .iter()
                .find(|global| global.symbol == *name)
                .map(|global| &global.ty)
        } else {
            Some(target.storage_type(&self.classes))
        };
        if let Some(storage) =
            storage.filter(|ty| matches!(self.apparent_type(ty), Type::Nullable(_, _)))
        {
            expression.ty = storage.clone();
        }
    }

    pub(super) fn check_optional_chain_value(
        &mut self,
        chain: &ast::ChainExpression,
        fx: &mut FnCtx<'p>,
        ctx: Option<&Type>,
        pos: Pos,
    ) -> hir::Expr {
        self.optional_chain_context = ctx.cloned();
        let plan = self.check_optional_plan(chain, fx);
        if self.apparent_type(&(plan.value.ty)) == Type::Error {
            return self.err_expr(pos);
        }
        // §456.1: only a representable undefined result is a chain value.
        let apparent = self.apparent_type(&plan.value.ty);
        let inner = match &apparent {
            Type::Nullable(inner, crate::types::Absence::Undefined) => (**inner).clone(),
            _ => apparent.clone(),
        };
        let excluded = matches!(apparent, Type::Nullable(_, crate::types::Absence::Null))
            || self.involves_type_parameter(&inner)
            || matches!(self.apparent_type(&inner), Type::StringAlias(_))
            || (matches!(self.apparent_type(&inner), Type::Class(id) if self.classes[id.0].is_value)
                && !matches!(
                    apparent,
                    Type::Nullable(_, crate::types::Absence::Undefined)
                ))
            || self.is_absence_capable_member_expr(&plan.value)
            || self.defaulted_descriptor_read(&plan.value);
        if !excluded && self.allows_nullable(&inner) {
            let ty = Type::nullable_spelled(inner, crate::types::Absence::Undefined);
            let absent = hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Null,
                ty: ty.clone(),
                pos: pos.clone(),
            };
            return self.render_nullish_cond(plan.tests, plan.value, absent, ty, pos);
        }
        let name = if matches!(
            apparent,
            Type::Nullable(_, crate::types::Absence::Undefined)
        ) {
            self.type_name(&inner)
        } else {
            self.type_name(&plan.value.ty)
        };
        self.reject_subset(RejectionSite::OptionalCallValueWithoutFallback, format!(
                "an optional chain has type `{name} | undefined` in TypeScript; give it a fallback with `??` or use it as a statement"
            ), pos.clone());
        self.err_expr(pos)
    }

    /// The statements of an optional chain, and the type of its member or
    /// its call (compiler.md §237 rule 2).
    pub(super) fn check_optional_chain_operand(
        &mut self,
        chain: &ast::ChainExpression,
        fx: &mut FnCtx<'p>,
    ) -> (Vec<hir::Stmt>, Type) {
        let pos = self.pos(chain.span);
        let plan = self.check_optional_plan(chain, fx);
        let ty = plan.value.ty.clone();
        if self.apparent_type(&ty) == Type::Error {
            return (vec![hir::Stmt::Expr(self.err_expr(pos))], ty);
        }
        (Self::optional_chain_statements(plan, &pos), ty)
    }

    pub(super) fn check_optional_chain_statement(
        &mut self,
        chain: &ast::ChainExpression,
        fx: &mut FnCtx<'p>,
    ) -> Vec<hir::Stmt> {
        let leaf = self.check_optional_chain_leaf(chain, fx);
        self.void_leaf_statements(leaf)
    }

    /// compiler.md §339 rule 7: null tests guard a discarded call leaf.
    pub(super) fn check_optional_chain_leaf(
        &mut self,
        chain: &ast::ChainExpression,
        fx: &mut FnCtx<'p>,
    ) -> hir::Expr {
        let pos = self.pos(chain.span);
        let plan = self.check_optional_plan(chain, fx);
        if self.apparent_type(&plan.value.ty) == Type::Error {
            return self.err_expr(pos);
        }
        if !plan.ends_in_call {
            let name = self.type_name(&plan.value.ty);
            self.reject_subset(RejectionSite::OptionalMemberValueWithoutFallback, format!(
                    "an optional chain has type `{name} | undefined` in TypeScript; give it a fallback with `??` or use it as a statement"
                ), pos.clone());
            return self.err_expr(pos);
        }
        let mut leaf = plan.value;
        for test in plan.tests.into_iter().rev() {
            leaf = hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Binary {
                    op: BinOp::And,
                    left: Box::new(test),
                    right: Box::new(leaf),
                },
                ty: Type::Void,
                pos: pos.clone(),
            };
        }
        leaf
    }

    /// The value of `plan` under each null test of the chain.
    fn optional_chain_statements(plan: OptionalPlan, pos: &Pos) -> Vec<hir::Stmt> {
        let mut body = vec![hir::Stmt::Expr(plan.value)];
        for test in plan.tests.into_iter().rev() {
            body = vec![hir::Stmt::If {
                cond: test,
                then: body,
                els: None,
                pos: pos.clone(),
            }];
        }
        body
    }

    fn check_optional_plan(
        &mut self,
        chain: &ast::ChainExpression,
        fx: &mut FnCtx<'p>,
    ) -> OptionalPlan {
        let call_context = self.optional_chain_context.take();
        let mut steps = Vec::new();
        let root = match flatten_optional_chain(chain, &mut steps) {
            Ok(root) => root,
            Err(span) => {
                let pos = self.pos(span);
                self.reject_subset(
                    RejectionSite::NonNullAssertionExpression,
                    "the `!` assertion is not in the decided surface; narrow with a null check",
                    pos.clone(),
                );
                return OptionalPlan {
                    tests: Vec::new(),
                    value: self.err_expr(pos),
                    ends_in_call: false,
                };
            }
        };
        if matches!(steps.first(), Some(OptionalStep::Member { .. }))
            && self.reject_caught_property(root, fx)
        {
            return OptionalPlan {
                tests: Vec::new(),
                value: self.err_expr(self.pos(root.span())),
                ends_in_call: false,
            };
        }
        // compiler.md §374 rule 17: the tested receiver of an optional
        // chain is a typed use, and the null fact alone gives `never`.
        if matches!(
            steps.first(),
            Some(OptionalStep::Member { tested: true, .. })
        ) {
            self.mark_typed_use(root, crate::check::staying::TypedUse::Optional);
        }
        let mut current = self.check_expr(root, None, fx);
        self.clear_typed_use(root);
        let mut skipped_paths = Vec::new();
        let mut tests = Vec::new();
        let mut ends_in_call = false;
        let mut index = 0;

        if self.apparent_type(&(current.ty)) == Type::Error {
            return OptionalPlan {
                tests,
                value: current,
                ends_in_call,
            };
        }

        while index < steps.len() {
            match &steps[index] {
                OptionalStep::Member { member, tested } => {
                    let view = super::member_view(member);
                    let member = &view;
                    if *tested && matches!(member.prop, super::MemberKey::Computed(_)) {
                        self.reject_subset(RejectionSite::OptionalComputedMember, "an optional chain cannot use `?.[i]`; narrow the receiver and use `[i]`", self.pos(member.span));
                        return OptionalPlan {
                            tests,
                            value: self.err_expr(self.pos(member.span)),
                            ends_in_call: false,
                        };
                    }
                    if *tested {
                        skipped_paths.push(Self::flow_edge_leaving_scopes(fx, fx.scopes.len()));
                        self.restore_nullable_storage(&mut current);
                        let Some(inner) = self.require_nullable_operand(
                            &current,
                            "the tested receiver",
                            RejectionSite::OptionalReceiverNonNullable,
                        ) else {
                            return OptionalPlan {
                                tests,
                                value: self.err_expr(current.pos.clone()),
                                ends_in_call: false,
                            };
                        };
                        let (test, value) = self.stabilize_nullable_operand(current, inner, fx);
                        tests.push(test);
                        current = value;
                    }

                    if let Some(OptionalStep::Call {
                        call,
                        tested: call_tested,
                    }) = steps.get(index + 1)
                    {
                        if *call_tested {
                            self.reject_subset(
                                RejectionSite::OptionalMethodCall,
                                "an optional call through `?.()` is not in the decided surface",
                                self.pos(call.span),
                            );
                            return OptionalPlan {
                                tests,
                                value: self.err_expr(self.pos(call.span)),
                                ends_in_call: false,
                            };
                        }
                        let super::MemberKey::Ident(property) = &member.prop else {
                            current = self.check_optional_member(current, member, fx);
                            index += 1;
                            ends_in_call = false;
                            continue;
                        };
                        let call = opt_call_as_call(call);
                        let call_pos = self.pos(call.span);
                        let ctx = call_context.as_ref().filter(|_| index + 2 == steps.len());
                        current = self.with_optional_call_context(call, ctx, |checker| {
                            checker.checked_call(call, Self::poisoned_call, |checker| {
                                checker.check_method_call_on(current, property, call, fx, call_pos)
                            })
                        });
                        index += 2;
                        self.end_shared_narrowing(&current, fx);
                        ends_in_call = true;
                        continue;
                    }

                    current = self.check_optional_member(current, member, fx);
                    let present = path_key(&current).is_some_and(|key| {
                        fx.narrowed
                            .get(&key)
                            .is_some_and(|fact| fact.narrows_type())
                    });
                    if index + 1 < steps.len()
                        && self.is_absence_capable_member_expr(&current)
                        && !present
                    {
                        self.reject_subset(
                            RejectionSite::DescriptorAbsentMemberRead,
                            "an absence-capable descriptor member needs a fallback before the next link; use `(q?.rs ?? \"none\").toUpperCase()`",
                            current.pos.clone(),
                        );
                        current.ty = Type::Error;
                    }
                    index += 1;
                    ends_in_call = false;
                }
                OptionalStep::Call { call, tested } => {
                    if *tested {
                        self.reject_subset(
                            RejectionSite::OptionalFunctionCall,
                            "an optional call through `?.()` is not in the decided surface",
                            self.pos(call.span),
                        );
                        return OptionalPlan {
                            tests,
                            value: self.err_expr(self.pos(call.span)),
                            ends_in_call: false,
                        };
                    }
                    let call = opt_call_as_call(call);
                    let call_pos = self.pos(call.span);
                    current = self.checked_call(call, Self::poisoned_call, |checker| {
                        checker.check_indirect_call(current, call, fx, call_pos)
                    });
                    self.end_shared_narrowing(&current, fx);
                    index += 1;
                    ends_in_call = true;
                }
            }
        }

        for skipped in skipped_paths {
            Self::join_skipped_operand(fx, skipped);
        }
        OptionalPlan {
            tests,
            value: current,
            ends_in_call,
        }
    }

    fn check_optional_member(
        &mut self,
        receiver: hir::Expr,
        member: &ast::MemberExpression,
        fx: &mut FnCtx<'p>,
    ) -> hir::Expr {
        let view = super::member_view(member);
        let member = &view;
        match &member.prop {
            super::MemberKey::Ident(property) => self.member_on(
                receiver,
                property.name.as_ref(),
                self.pos(property.span),
                None,
                fx,
            ),
            super::MemberKey::Computed(property) => {
                let index_context = match &self.apparent_type(&receiver.ty) {
                    Type::Class(id) => self.classes[id.0]
                        .index_signature
                        .as_ref()
                        .map(|signature| signature.index_ty.clone())
                        .unwrap_or(Type::I32),
                    _ => Type::I32,
                };
                self.mark_operand_calls(&property.expression);
                let index = self.check_expr(&property.expression, Some(&index_context), fx);
                self.check_index(receiver, index, self.pos(member.span), fx)
            }
            super::MemberKey::PrivateName(_) => {
                let pos = self.pos(member.span);
                self.reject_subset(
                    RejectionSite::OptionalPrivateMember,
                    "an optional chain cannot contain a private name",
                    pos.clone(),
                );
                self.err_expr(pos)
            }
        }
    }

    pub(super) fn check_nullish(
        &mut self,
        binary: &ast::LogicalExpression,
        ctx: Option<&Type>,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        if let Some(value) = self.optional_nullish(binary, fx, pos.clone()) {
            return value;
        }
        // §232 rule 1: the left operand of `??` keeps the context.
        let left_ctx = self.operand_context(&binary.left, ctx);
        let left_ast = unparen_expr(&binary.left);
        self.permit_descriptor(
            &binary.left,
            crate::check::descriptor_read::Permit::Fallback,
        );
        if let ast::Expression::ChainExpression(chain) = left_ast {
            self.optional_chain_context = left_ctx;
            let plan = self.check_optional_plan(chain, fx);
            return self.finish_nullish_plan(plan, &binary.right, fx, pos);
        }
        let left_ctx = self.nullish_left_context(left_ctx.as_ref());
        self.mark_typed_use(&binary.left, crate::check::staying::TypedUse::Join);
        let mut left = self.check_expr(&binary.left, left_ctx.as_ref(), fx);
        self.clear_typed_use(&binary.left);
        self.restore_nullable_storage(&mut left);
        if matches!(left_ast, ast::Expression::LogicalExpression(binary) if binary.operator == ast::LogicalOperator::Coalesce)
            && !matches!(self.apparent_type(&left.ty), Type::Nullable(_, _))
            && self.allows_nullable(&left.ty)
        {
            // A preceding fallback can have a narrowed result type.
            left.ty = Type::nullable(left.ty);
        }
        if self.apparent_type(&(left.ty)) == Type::Error {
            return self.err_expr(pos);
        }
        // §442 rules 3 and 4: absence selects the fallback before a value read.
        if self.is_absence_capable_member_expr(&left) {
            let plan = OptionalPlan {
                tests: Vec::new(),
                value: left,
                ends_in_call: false,
            };
            return self.finish_nullish_plan(plan, &binary.right, fx, pos);
        }
        if self.defaulted_descriptor_read(&left)
            && !matches!(self.apparent_type(&left.ty), Type::Nullable(_, _))
        {
            let skipped = self.nullish_skipped_edge(&left, fx);
            let mut right = self.check_expr(&binary.right, Some(&left.ty), fx);
            self.require_expr_assignable(&mut right, &left.ty, fx, "the right operand of `??`");
            Self::join_skipped_operand(fx, skipped);
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                ty: left.ty.clone(),
                pos,
                kind: ExprKind::Seq {
                    effects: Vec::new(),
                    value: Box::new(left),
                },
            };
        }
        if self.involves_type_parameter(&left.ty) {
            // §319: only an empty array or a call with missing candidates
            // takes context. Inference checks arguments once before that choice.
            let fallback = unparen_expr(&binary.right);
            let saved = self.nullish_fallback_call.take();
            self.nullish_fallback_call = match fallback {
                ast::Expression::CallExpression(call) if call.type_arguments.is_none() => {
                    ctx.cloned().map(|context| (call.span, context))
                }
                _ => None,
            };
            let right_ctx = match fallback {
                ast::Expression::ArrayExpression(array) if array.elements.is_empty() => ctx,
                _ => None,
            };
            let skipped = self.nullish_skipped_edge(&left, fx);
            let right = self
                .undefined_value_at(&binary.right, &left.ty, true, fx)
                .unwrap_or_else(|| self.check_expr(&binary.right, right_ctx, fx));
            Self::join_skipped_operand(fx, skipped);
            self.nullish_fallback_call = saved;
            let inner = self.non_null_type(&left.ty);
            let ty = if self.is_undefined_token(&binary.right, fx) && right.ty == Type::Null {
                Type::nullable_spelled(inner.clone(), crate::types::Absence::Undefined)
            } else if self.joins_null_and_undefined(&inner, &right.ty) {
                // §195.11 rule 5: the join holds both spellings.
                self.reject_both_spellings(pos.clone());
                Type::Error
            } else if matches!(self.apparent_type(&left.ty), Type::Nullable(_, _))
                && self.apparent_type(&right.ty) == Type::Null
            {
                // §195.4 rule 1: the `null` literal gives `T | null`.
                Type::nullable(inner)
            } else if matches!(self.apparent_type(&left.ty), Type::Nullable(_, _))
                || self.is_unconstrained_type_parameter(&left.ty)
            {
                self.generic_union(&inner, &right.ty)
            } else {
                left.ty.clone()
            };
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Binary {
                    op: BinOp::Or,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                ty,
                pos,
            };
        }
        let Some(inner) = self.require_nullable_operand(
            &left,
            "the left operand of `??`",
            RejectionSite::NullishReceiverNonNullable,
        ) else {
            return self.err_expr(pos);
        };
        let never_line = fx.never_values.get(&left.never_key()).copied();
        let never_left = left.clone();
        let skipped = self.nullish_skipped_edge(&left, fx);
        let declared = left.ty.clone();
        let (test, mut value) = self.stabilize_nullable_operand(left, inner.clone(), fx);
        self.mark_typed_use(&binary.right, crate::check::staying::TypedUse::Join);
        let mut right = self
            .undefined_value_at(&binary.right, &declared, true, fx)
            .unwrap_or_else(|| self.check_expr(&binary.right, Some(&inner), fx));
        self.clear_typed_use(&binary.right);
        Self::join_skipped_operand(fx, skipped);
        if never_line.is_none() {
            self.reject_never_null_join(&never_left, &right, fx);
        }
        let mut result_ty =
            self.nullish_result_type(&mut value, &mut right, fx, "the right operand");
        if self.is_undefined_token(&binary.right, fx) {
            if let Type::Nullable(inner, _) = result_ty {
                result_ty = Type::nullable_spelled(*inner, crate::types::Absence::Undefined);
            }
        }
        self.preserve_nullish_reference(&mut value, &declared, &result_ty);
        let mut result = self.render_nullish_cond(vec![test], value, right, result_ty, pos);
        result.source_end = binary.span.end;
        // compiler.md §402 rule 1: a never left operand makes the result never.
        if let Some(line) = never_line {
            fx.never_values.insert(result.never_key(), line);
        }
        result
    }

    // compiler.md §394 rule 1a: the skipped path knows the left place is non-null.
    fn nullish_skipped_edge(&self, left: &hir::Expr, fx: &mut FnCtx<'p>) -> crate::check::LoopEdge {
        let test = self.null_test(left.clone(), left.pos.clone());
        let (facts, _) = self.narrowing_paths(&test, fx);
        let mut skipped = Self::flow_edge_leaving_scopes(fx, fx.scopes.len());
        for fact in &facts {
            let null_key = crate::check::narrowing_fact::NarrowingFact::null_key(&fact.key);
            skipped.facts.retain(|old| old.key != null_key);
        }
        skipped.facts.extend_facts(facts);
        skipped
    }

    fn finish_nullish_plan(
        &mut self,
        mut plan: OptionalPlan,
        right_ast: &ast::Expression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        if self.apparent_type(&(plan.value.ty)) == Type::Error {
            return self.err_expr(pos);
        }
        if self.is_absence_capable_member_expr(&plan.value) {
            let ty = plan.value.ty.clone();
            let id = self.next_compound_local_id;
            self.next_compound_local_id += 1;
            let name = format!("[[compound#{id}.present]]");
            let local = hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Local(name.clone(), ty.clone(), false),
                ty: ty.clone(),
                pos: pos.clone(),
            };
            fx.push_synthetic_prefix(hir::Stmt::Let {
                name,
                ty: ty.clone(),
                mutable: true,
                dispose: false,
                init: hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Zero,
                    ty: ty.clone(),
                    pos: pos.clone(),
                },
                pos: pos.clone(),
            });
            let assigned = hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Assign {
                    update: None,
                    op: None,
                    target: Box::new(local.clone()),
                    value: Box::new(plan.value),
                },
                ty,
                pos: pos.clone(),
            };
            plan.tests.push(hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::AbsenceTest {
                    value: Box::new(assigned),
                    negated: true,
                },
                ty: Type::Bool,
                pos: pos.clone(),
            });
            plan.value = local;
            let skipped = Self::flow_edge_leaving_scopes(fx, fx.scopes.len());
            let ty = plan.value.ty.clone();
            let mut fallback = self.check_expr(right_ast, Some(&ty), fx);
            Self::join_skipped_operand(fx, skipped);
            let result =
                self.nullish_result_type(&mut plan.value, &mut fallback, fx, "the right operand");
            return self.render_nullish_cond(plan.tests, plan.value, fallback, result, pos);
        }
        let skipped = self.nullish_skipped_edge(&plan.value, fx);
        let value_ty = plan.value.ty.clone();
        match self.apparent_type(&value_ty) {
            Type::Nullable(inner, _) => {
                let (test, mut value) =
                    self.stabilize_nullable_operand(plan.value, (*inner).clone(), fx);
                plan.tests.push(test);
                let mut right = self
                    .undefined_value_at(right_ast, &value_ty, true, fx)
                    .unwrap_or_else(|| self.check_expr(right_ast, Some(&inner), fx));
                Self::join_skipped_operand(fx, skipped);
                let mut result_ty =
                    self.nullish_result_type(&mut value, &mut right, fx, "the right operand");
                if self.is_undefined_token(right_ast, fx) {
                    if let Type::Nullable(inner, _) = result_ty {
                        result_ty =
                            Type::nullable_spelled(*inner, crate::types::Absence::Undefined);
                    }
                }
                self.preserve_nullish_reference(&mut value, &value_ty, &result_ty);
                self.render_nullish_cond(plan.tests, value, right, result_ty, pos)
            }
            value_ty => {
                if self.is_undefined_token(right_ast, fx)
                    && !self.allows_nullable(&value_ty)
                    && self.apparent_type(&value_ty) != Type::Error
                {
                    self.reject_subset(
                        RejectionSite::ConditionalJoinGeneralUnionAndUndefined,
                        format!(
                            "`??` operands have no common type: `{}` and `undefined`",
                            self.type_name(&value_ty)
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let mut right = self
                    .undefined_value_at(right_ast, &value_ty, true, fx)
                    .unwrap_or_else(|| self.check_expr(right_ast, Some(&value_ty), fx));
                Self::join_skipped_operand(fx, skipped);
                let mut result_ty =
                    self.nullish_result_type(&mut plan.value, &mut right, fx, "the right operand");
                if self.is_undefined_token(right_ast, fx) {
                    if let Type::Nullable(inner, _) = result_ty {
                        result_ty =
                            Type::nullable_spelled(*inner, crate::types::Absence::Undefined);
                    }
                }
                self.render_nullish_cond(plan.tests, plan.value, right, result_ty, pos)
            }
        }
    }

    fn nullish_result_type(
        &mut self,
        left: &mut hir::Expr,
        right: &mut hir::Expr,
        fx: &FnCtx<'p>,
        what: &str,
    ) -> Type {
        let inner = &left.ty.clone();
        if let Some(join) = self.join_value_operands(left, right) {
            return join;
        }
        if right.ty == *inner {
            return inner.clone();
        }
        // §195.4 rule 1: a nullable right operand gives its own type, with
        // its own absence spelling.
        if matches!(self.apparent_type(&right.ty), Type::Nullable(right_inner, _) if *right_inner == *inner)
        {
            return right.ty.clone();
        }
        // §195.4 rule 1: the `null` literal gives `T | null`, as `tsc` gives.
        if self.apparent_type(&right.ty) == Type::Null && self.allows_nullable(inner) {
            return Type::nullable(inner.clone());
        }
        // compiler.md §235 rule 5a and §240 rule 2a: a fitting right operand
        // takes the type of the place, by the check that takes the value,
        // and the result has that type.
        if self.apparent_type(&right.ty) != Type::Error && self.place_value(right, inner, fx) {
            return inner.clone();
        }
        if self.apparent_type(&(right.ty)) != Type::Error {
            self.require_expr_assignable(right, inner, fx, what);
        }
        Type::Error
    }

    pub(super) fn require_nullable_operand(
        &mut self,
        operand: &hir::Expr,
        what: &str,
        site: RejectionSite,
    ) -> Option<Type> {
        if let Type::Nullable(_, _) = self.apparent_type(&operand.ty) {
            return Some(self.non_null_type(&operand.ty));
        }
        let name = self.type_name(&operand.ty);
        self.reject_subset(
            site,
            format!("{what} has type `{name}`, which is not nullable"),
            operand.pos.clone(),
        );
        None
    }

    fn stabilize_nullable_operand(
        &mut self,
        operand: hir::Expr,
        inner: Type,
        fx: &mut FnCtx<'p>,
    ) -> (hir::Expr, hir::Expr) {
        let pos = operand.pos.clone();
        if is_place_expr(&operand) {
            let mut value = operand.clone();
            value.ty = inner;
            return (self.null_test(operand, pos), value);
        }

        let id = self.next_compound_local_id;
        self.next_compound_local_id += 1;
        let name = format!("[[compound#{id}.nullish]]");
        let nullable = operand.ty.clone();
        let origins = self.expr_async_origins(&operand, fx);
        fx.async_operand_origins.insert(name.clone(), origins);
        self.declare_in_context(
            &name,
            crate::check::Local {
                annotated: false,
                ty: nullable.clone(),
                mutable: true,
                async_origins: Default::default(),
                caught: false,
                function_value_required: None,
                assignment: Default::default(),
            },
            fx,
        );
        fx.push_synthetic_prefix(hir::Stmt::Let {
            name: name.clone(),
            ty: nullable.clone(),
            mutable: true,
            dispose: false,
            init: hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Null,
                ty: Type::Null,
                pos: pos.clone(),
            },
            pos: pos.clone(),
        });
        let target = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Local(name.clone(), nullable.clone(), false),
            ty: nullable.clone(),
            pos: pos.clone(),
        };
        let assigned = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Assign {
                update: None,
                op: None,
                target: Box::new(target),
                value: Box::new(operand),
            },
            ty: nullable.clone(),
            pos: pos.clone(),
        };
        let value = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Local(name, nullable, false),
            ty: inner,
            pos: pos.clone(),
        };
        (self.null_test(assigned, pos), value)
    }

    pub(super) fn null_test(&self, value: hir::Expr, pos: Pos) -> hir::Expr {
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Binary {
                op: BinOp::Ne,
                left: Box::new(value),
                right: Box::new(hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Null,
                    ty: Type::Null,
                    pos: pos.clone(),
                }),
            },
            ty: Type::Bool,
            pos,
        }
    }

    // §409 rule 8: a synthesized null test preserves a nullable box reference.
    pub(super) fn preserve_nullish_reference(
        &self,
        value: &mut hir::Expr,
        declared: &Type,
        result: &Type,
    ) {
        if matches!(self.apparent_type(result), Type::Nullable(inner, _)
            if matches!(self.apparent_type(&inner), Type::Class(id) if self.classes.get(id.0).is_some_and(|c| c.is_value)))
            && matches!(self.apparent_type(declared), Type::Nullable(_, _))
        {
            value.ty = declared.clone();
        }
    }

    fn render_nullish_cond(
        &self,
        tests: Vec<hir::Expr>,
        value: hir::Expr,
        fallback: hir::Expr,
        ty: Type,
        pos: Pos,
    ) -> hir::Expr {
        // §442 rule 7: short-circuit tests share one fallback expression.
        let mut tests = tests.into_iter();
        let Some(first) = tests.next() else {
            return value;
        };
        let cond = tests.fold(first, |left, right| hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Binary {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
            },
            ty: Type::Bool,
            pos: pos.clone(),
        });
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Cond {
                cond: Box::new(cond),
                then: Box::new(value),
                els: Box::new(fallback),
            },
            ty,
            pos,
        }
    }
}
