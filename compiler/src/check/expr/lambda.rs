//! Checks arrow function expressions (C5).

use crate::check::rejection::RejectionSite;

use oxc_allocator::CloneIn;
use oxc_ast::ast;
use oxc_span::GetSpan;

use super::entry::ContextKind;
use crate::check::{Checker, FactSet, FnCtx, Frame, Local, NarrowingFact, ParamSig, Scope};
use crate::diag::Pos;
use crate::hir::{self, ExprKind};
use crate::types::Type;

impl<'p> Checker<'p> {
    /// compiler.md §286 rule 3: each operand has type void, without context.
    /// §287 rule 1: an async lambda also accepts a Promise<void> operand.
    pub(in crate::check) fn check_inferred_void_return(
        &mut self,
        arg: &ast::Expression,
        fx: &mut FnCtx<'p>,
        pos: &Pos,
        out: &mut Vec<hir::Stmt>,
    ) {
        // compiler.md §286 rule 3b: reuse §237's return leaf split.
        if matches!(
            super::unparen_expr(arg),
            ast::Expression::ConditionalExpression(_)
        ) {
            self.split_return(arg, fx, out);
            return;
        }
        let result_operand = matches!(
            super::unparen_expr(arg),
            ast::Expression::CallExpression(_) | ast::Expression::AwaitExpression(_)
        );
        let saved_operand = std::mem::replace(&mut self.inferring_result_operand, result_operand);
        let (mut statements, ty) = self.check_void_operand(arg, fx);
        self.inferring_result_operand = saved_operand;
        // compiler.md §287 rule 1: reuse annotated async return adoption.
        if fx.frames.last().is_some_and(|frame| frame.is_async)
            && matches!(self.apparent_type(&ty), Type::AsyncHandle(inner) if self.apparent_type(&inner) == Type::Void)
            && matches!(statements.last(), Some(hir::Stmt::Expr(_)))
        {
            if let Some(hir::Stmt::Expr(checked)) = statements.pop() {
                out.extend(statements);
                let _ = self.adopt_returned_handle(checked, &Type::Void, fx, pos, out);
                return;
            }
        }
        if !matches!(self.apparent_type(&ty), Type::Void | Type::Error) {
            let diagnostic_pos = fx.frames.last_mut().and_then(|frame| {
                let (pos, reported) = frame.inferred_void.as_mut()?;
                if *reported {
                    return None;
                }
                *reported = true;
                Some(pos.clone())
            });
            if let Some(pos) = diagnostic_pos {
                self.reject_subset(
                    RejectionSite::BlockLambdaReturnAnnotationMissing,
                    "a lambda with a block body requires a return type annotation",
                    pos,
                );
            }
            self.read_statement_handles(&statements, fx);
        }
        out.extend(statements);
        out.push(hir::Stmt::Return {
            value: None,
            pos: pos.clone(),
        });
    }

    pub(super) fn check_lambda(
        &mut self,
        a: &ast::ArrowFunctionExpression,
        (ctx, kind): (Option<&Type>, ContextKind),
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        if ctx.is_some_and(|ty| self.apparent_type(ty) == Type::Error) {
            return self.err_expr(pos);
        }
        let ctx_fn = ctx.and_then(|ty| self.lambda_context(ty));
        let (param_ctx, ret_ctx) = match &ctx_fn {
            Some(ft) => (Some(ft.params.as_slice()), Some(&ft.ret)),
            None => (None, None),
        };
        // compiler.md §249 rule 1: a hint gives no parameter types, and the
        // result context that it gives is a hint too.
        let param_ctx = param_ctx.filter(|_| kind == ContextKind::Contextual);
        self.check_lambda_with(a, param_ctx, (ret_ctx, kind), None, fx, pos)
    }

    /// The function type that the contextual type `ctx` gives a lambda: a
    /// function type, or `F` of `F | null` or `F | undefined`
    /// (compiler.md §318 rule 1). Another type gives no function type.
    pub(crate) fn lambda_context(&self, ctx: &Type) -> Option<crate::types::FuncType> {
        match self.apparent_type(ctx) {
            Type::Func(function) => Some(*function),
            Type::Nullable(inner, _) => match self.apparent_type(&inner) {
                Type::Func(function) => Some(*function),
                _ => None,
            },
            _ => None,
        }
    }

    /// [`Self::check_lambda`] with the contextual function type split
    /// into its two halves, so a caller can supply parameter context
    /// while leaving the return type to be inferred from the body (the
    /// `map` callback, stdlib.md §9: `U` comes from the closure).
    pub(super) fn check_lambda_with(
        &mut self,
        a: &ast::ArrowFunctionExpression,
        param_ctx: Option<&[Type]>,
        (ret_ctx, ret_kind): (Option<&Type>, ContextKind),
        resolved_first: Option<&Type>,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let generic_context = self.generic_callback_context;
        let result_hint = self.lambda_result_hint.take();
        let void_context = std::mem::take(&mut self.lambda_void_context);
        let called_at_once = std::mem::take(&mut self.lambda_called_at_once);
        let reaction_parameter = self.reaction_lambda == Some(a.span);
        let value = self.with_expression_work(|checker| {
            if a.r#async && a.type_parameters.is_some() {
                checker.reject_subset(
                    RejectionSite::AsyncArrowFunction,
                    "generic async arrows are not in the decided surface",
                    pos.clone(),
                );
                return checker.err_expr(pos);
            }
            let saved_group_parameters = checker.task_group_parameters;
            checker.task_group_parameters =
                !a.r#async && !fx.frames.iter().any(|frame| frame.is_generator);
            let prepared_member = checker.prepare_lambda_group(a.span, false, fx);
            let mut params = Vec::new();
            for (i, pat) in a.params.items.iter().enumerate() {
                // An un-annotated lambda parameter takes its type from the
                // contextual function type (tsc-style contextual typing);
                // only a parameter with neither annotation nor context is an
                // error. This is how a boundary callback (e.g. a `void*`
                // `object | null` userdata slot) is typed without the program
                // spelling the boundary type itself.
                let unannotated_ident = match &pat.pattern {
                    ast::BindingPattern::BindingIdentifier(b)
                        if pat.type_annotation.is_none()
                            && !pat.optional
                            && pat.initializer.is_none() =>
                    {
                        Some(b)
                    }
                    _ => None,
                };
                let sig =
                    if let Some(param) = prepared_member.as_ref().and_then(|m| m.params.get(i)) {
                        param.clone()
                    } else if let (
                        0,
                        Some(resolved),
                        ast::BindingPattern::BindingIdentifier(binding),
                        true,
                    ) = (i, resolved_first, &pat.pattern, pat.initializer.is_none())
                    {
                        ParamSig {
                            annotated: pat
                                .type_annotation
                                .as_ref()
                                .is_some_and(|ann| checker.written_type(&ann.type_annotation)),
                            name: binding.name.to_string(),
                            state: crate::check::initializer::TypeState::decided(resolved.clone()),
                            initializer: None,
                            optional: false,
                            has_default: false,
                        }
                    } else if let Some(b) = unannotated_ident {
                        if let Some(t) = param_ctx.and_then(|p| p.get(i)) {
                            ParamSig {
                                annotated: false,
                                name: b.name.to_string(),
                                state: crate::check::initializer::TypeState::decided(t.clone()),
                                initializer: None,
                                optional: false,
                                has_default: false,
                            }
                        } else {
                            checker.resolve_param_pat(pat)
                        }
                    } else {
                        checker.resolve_param_pat(pat)
                    };
                params.push(sig);
            }
            if let Some(rest) = &a.params.rest {
                checker.reject_subset(
                    RejectionSite::RestParameter,
                    "parameter pattern outside the decided surface",
                    checker.pos(rest.span),
                );
                params.push(ParamSig {
                    annotated: false,
                    name: String::new(),
                    state: crate::check::initializer::TypeState::Rejected,
                    initializer: None,
                    optional: false,
                    has_default: false,
                });
            }
            checker.task_group_parameters = saved_group_parameters;
            let mut ret = a
                .return_type
                .as_ref()
                .map(|ann| {
                    prepared_member
                        .as_ref()
                        .and_then(|m| m.signature.as_ref())
                        .map(|s| s.ret.clone())
                        .unwrap_or_else(|| checker.resolve_result_type(&ann.type_annotation))
                })
                .or_else(|| {
                    ret_ctx
                        .filter(|ty| {
                            !a.r#async
                                || matches!(
                                    checker.apparent_type(ty),
                                    Type::AsyncHandle(_) | Type::Error
                                )
                        })
                        .cloned()
                })
                // compiler.md §238 rule 2: a `void` result of the parameter
                // type of a generic call is the context of the result.
                .or_else(|| (void_context && !a.r#async).then_some(Type::Void));

            if a.r#async
                && ret.as_ref().is_some_and(|ty| {
                    !matches!(
                        checker.apparent_type(ty),
                        Type::AsyncHandle(_) | Type::Error
                    )
                })
            {
                checker.reject_subset(
                    RejectionSite::AsyncArrowResultAnnotation,
                    "an async arrow result annotation must be Promise<T>",
                    pos.clone(),
                );
                return checker.err_expr(pos);
            }
            // compiler.md §286 rules 1 to 3: decide a block result before
            // checking its operands without context.
            let mut void_block =
                ret.is_none() && matches!(&a.body, ast::ArrowFunctionBody::FunctionBody(_));
            // compiler.md §286 rule 3a: reject before publishing a result,
            // including when the body would otherwise be deferred.
            if void_block {
                if let ast::ArrowFunctionBody::FunctionBody(block) = &a.body {
                    if returns_matching(&block.statements, nonvoid_return_syntax) {
                        checker.reject_subset(
                            RejectionSite::BlockLambdaReturnAnnotationMissing,
                            "a lambda with a block body requires a return type annotation",
                            pos.clone(),
                        );
                        ret = Some(Type::Error);
                        void_block = false;
                    }
                }
            }
            // compiler.md §239 rule 1, §290 rule 1: a block with no return
            // operand has a decided result; §286 operands still need inference.
            let needs_void_inference = void_block
                && matches!(&a.body, ast::ArrowFunctionBody::FunctionBody(block)
                    if returns_matching(&block.statements, |_| true));
            let decided_from_syntax =
                a.return_type.is_some() || (void_block && !needs_void_inference);
            if void_block {
                ret = Some(if a.r#async {
                    Type::async_handle(Type::Void)
                } else {
                    Type::Void
                });
            }
            checker.generic_callback_context = false;
            let record = if let Some(member) = &prepared_member {
                member.record.clone()
            } else {
                let id = hir::LambdaId(checker.next_lambda_id);
                checker.next_lambda_id += 1;
                checker.lambda_frame(a, id, called_at_once, fx)
            };
            let record = if checker.deciding_type && decided_from_syntax {
                checker.decide_lambda_parameters(
                    &mut params,
                    record,
                    &a.params,
                    pos.clone(),
                    reaction_parameter,
                    fx,
                )
            } else {
                record
            };
            if checker.deciding_type
                && decided_from_syntax
                && ret.as_ref().is_some_and(|t| *t != Type::Error)
            {
                let result = ret.clone().unwrap_or(Type::Error);
                let ty = Type::func(
                    params.iter().map(|p| p.ty().clone()).collect(),
                    result.clone(),
                );
                checker.defer_work(
                    crate::check::initializer::DeferredWork::Lambda {
                        source: std::rc::Rc::new(a.clone_in(checker.prog.allocator)),
                        inferred_void: void_block,
                        params,
                        record: Box::new(record.clone()),
                        result: result.clone(),
                        called_at_once,
                        reaction_parameter,
                    },
                    fx,
                );
                let id = record.id;
                checker.next_lambda_ordinal += 1;
                return hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Lambda {
                        called: self.prog.paths.called.established.contains(&a.span),
                        group: None,
                        id,
                        params: Vec::new(),
                        is_async: a.r#async,
                        owns_environment: a.r#async,
                        ret: if a.r#async {
                            match checker.apparent_type(&result) {
                                Type::AsyncHandle(t) => *t,
                                _ => Type::Error,
                            }
                        } else {
                            result
                        },
                        body: Vec::new(),
                        captures: Vec::new(),
                        can_raise: false,
                    },
                    ty,
                    pos,
                };
            }
            // The body checks with the fact that the lambda is called at
            // once (compiler.md §241 rule 2).
            checker.lambda_called_at_once = called_at_once;
            // The result takes the kind of its context; an annotation or a
            // rule of the body gives a contextual type.
            let result_kind = if a.return_type.is_none() && ret.is_some() && ret.as_ref() == ret_ctx
            {
                ret_kind
            } else {
                ContextKind::Contextual
            };
            let deciding = checker.deciding_type;
            if needs_void_inference {
                checker.deciding_type = false;
            }
            let value = checker.check_lambda_body(
                a,
                (params, record),
                (ret, result_kind, void_block, reaction_parameter),
                result_hint.as_ref(),
                fx,
                pos,
            );
            checker.deciding_type = deciding;
            value
        });
        self.generic_callback_context = generic_context;
        value
    }

    pub(in crate::check) fn lambda_frame(
        &mut self,
        a: &ast::ArrowFunctionExpression,
        id: hir::LambdaId,
        called_at_once: bool,
        fx: &FnCtx<'p>,
    ) -> crate::check::lambda_group::LambdaFrame<'p> {
        self.note_staying_lambda(a, called_at_once, id);
        let frame = Frame {
            null_exits: crate::check::null_exits::NullExits::new(
                called_at_once && !a.r#async,
                fx.scopes.len(),
            ),
            ret: Type::Error,
            result_kind: ContextKind::Contextual,
            is_generator: false,
            is_async: a.r#async,
            yield_ty: None,
            yield_annotated: false,
            is_lambda: true,
            contextual_void: false,
            inferred_void: None,
            rejects_return_operand: false,
            void_split: None,
            deferred: evaluation_of(called_at_once) == crate::check::Evaluation::Deferred,
            lambda_id: Some(id),
            start: a.span.start,
            captures: Default::default(),
            this_ty: None,
            missing_this_site: fx.frames.last().and_then(|frame| frame.missing_this_site),
            static_this_class: fx.frames.last().and_then(|frame| frame.static_this_class),
            super_call_available: false,
        };
        crate::check::lambda_group::LambdaFrame {
            id,
            frame,
            defaults: None,
            origin_start: fx.async_origins.len(),
            origins: None,
            suspended: None,
            shadowed: false,
            parameters: Scope {
                fn_boundary: true,
                ..Default::default()
            },
        }
    }

    /// Sets the body entry state for defaults and the body (§443.1a).
    pub(in crate::check) fn enter_lambda(
        &self,
        record: Frame,
        parameters: Scope<'p>,
        called_at_once: bool,
        fx: &mut FnCtx<'p>,
    ) -> crate::check::lambda_group::LambdaFlow {
        let is_async = record.is_async;
        let saved = crate::check::lambda_group::LambdaFlow {
            narrowed: std::mem::take(&mut fx.narrowed),
            finally_ended_narrowing: std::mem::take(&mut fx.finally_ended_narrowing),
            ended_shared_narrowing: std::mem::take(&mut fx.ended_shared_narrowing),
            loop_break_facts: std::mem::take(&mut fx.loop_break_facts),
            loop_ended_narrowing: std::mem::take(&mut fx.loop_ended_narrowing),
            switch_break_facts: std::mem::take(&mut fx.switch_break_facts),
            loop_depth: fx.loop_depth,
            switch_depth: fx.switch_depth,
            adoptions: std::mem::take(&mut fx.adoptions),
            flow_reachable: fx.flow_reachable,
        };
        fx.frames.push(record);
        fx.scopes.push(parameters);
        // compiler.md §376 rules 9 and 10: a binding keeps its facts if it
        // has no write, or if it is stable at the lambda and `tsc` keeps
        // the fact.
        let keeps_fact = |fx: &FnCtx<'p>, key: &str| {
            crate::check::write_position::captured_binding(fx, key)
                .is_some_and(|(local, start)| local.keeps_fact_at(start))
        };
        fx.narrowed = saved
            .narrowed
            .iter()
            .filter(|fact| {
                // compiler.md §322 rule 1: only a non-async immediate callee keeps the static field fact.
                let immutable_global = !fact.shared && fact.starts_with("[[global]]");
                // compiler.md §384 rules 1 to 3: a stable local keeps its
                // null fact; an immediate callee keeps each null fact.
                let in_flow = called_at_once && !is_async;
                fact.null_place()
                    .is_some_and(|place| in_flow || place.is_local() && keeps_fact(fx, place.path))
                    || fact.narrows_type()
                        && (in_flow && immutable_global
                            || !fact.contains('.')
                                && (immutable_global || keeps_fact(fx, &fact.key)))
            })
            .cloned()
            .collect();
        // compiler.md §374 rule 15: where `tsc` keeps the fact of a binding
        // that the lambda body does not keep, a member read of that binding
        // in the body has the shared site.
        for fact in saved
            .narrowed
            .iter()
            .filter(|fact| fact.narrows_type() && !fact.contains('.'))
        {
            let kept_by_tsc = crate::check::write_position::captured_binding(fx, &fact.key)
                .is_some_and(|(local, start)| {
                    !local.assignment.sites().is_empty()
                        && !local.keeps_fact_at(start)
                        && crate::check::write_position::tsc_keeps_fact(&local.assignment, start)
                });
            if kept_by_tsc {
                fx.ended_shared_narrowing.insert_fact(fact.clone());
            }
        }
        fx.loop_break_facts = Default::default();
        fx.loop_ended_narrowing = Default::default();
        fx.switch_break_facts = Default::default();
        fx.loop_depth = 0;
        fx.adoptions = Default::default();
        fx.switch_depth = 0;
        fx.flow_reachable = true;
        saved
    }

    /// Save the flow facts without the reader scopes (§443.1a).
    pub(in crate::check) fn lambda_flow(
        &self,
        fx: &FnCtx<'p>,
    ) -> crate::check::lambda_group::LambdaFlow {
        crate::check::lambda_group::LambdaFlow {
            narrowed: fx.narrowed.clone(),
            finally_ended_narrowing: fx.finally_ended_narrowing.clone(),
            ended_shared_narrowing: fx.ended_shared_narrowing.clone(),
            loop_break_facts: fx.loop_break_facts.clone(),
            loop_ended_narrowing: fx.loop_ended_narrowing.clone(),
            switch_break_facts: fx.switch_break_facts.clone(),
            loop_depth: fx.loop_depth,
            switch_depth: fx.switch_depth,
            adoptions: fx.adoptions.clone(),
            flow_reachable: fx.flow_reachable,
        }
    }

    /// Move the suspended flow into its record (§443.1a).
    pub(in crate::check) fn take_lambda_flow(
        &self,
        fx: &mut FnCtx<'p>,
    ) -> crate::check::lambda_group::LambdaFlow {
        crate::check::lambda_group::LambdaFlow {
            narrowed: std::mem::take(&mut fx.narrowed),
            finally_ended_narrowing: std::mem::take(&mut fx.finally_ended_narrowing),
            ended_shared_narrowing: std::mem::take(&mut fx.ended_shared_narrowing),
            loop_break_facts: std::mem::take(&mut fx.loop_break_facts),
            loop_ended_narrowing: std::mem::take(&mut fx.loop_ended_narrowing),
            switch_break_facts: std::mem::take(&mut fx.switch_break_facts),
            loop_depth: fx.loop_depth,
            switch_depth: fx.switch_depth,
            adoptions: std::mem::take(&mut fx.adoptions),
            flow_reachable: fx.flow_reachable,
        }
    }

    pub(in crate::check) fn exit_lambda(
        &self,
        saved: crate::check::lambda_group::LambdaFlow,
        fx: &mut FnCtx<'p>,
    ) {
        fx.narrowed = saved.narrowed;
        fx.finally_ended_narrowing = saved.finally_ended_narrowing;
        fx.ended_shared_narrowing = saved.ended_shared_narrowing;
        fx.loop_break_facts = saved.loop_break_facts;
        fx.loop_ended_narrowing = saved.loop_ended_narrowing;
        fx.switch_break_facts = saved.switch_break_facts;
        fx.loop_depth = saved.loop_depth;
        fx.switch_depth = saved.switch_depth;
        fx.adoptions = saved.adoptions;
        fx.flow_reachable = saved.flow_reachable;
    }

    pub(in crate::check) fn check_lambda_parameter_defaults(
        &mut self,
        params: &mut [ParamSig<'p>],
        patterns: &ast::FormalParameters,
        pos: &Pos,
        fx: &mut FnCtx<'p>,
        reaction_parameter: bool,
    ) -> Vec<hir::Param> {
        let saved_default = std::mem::replace(&mut fx.parameter_default, true);
        let mut hir_params = Vec::new();
        if let Some(scope) = fx.scopes.last_mut() {
            for param in params.iter() {
                scope.pending.insert(param.name.clone());
                scope.parameter_names.insert(param.name.clone());
            }
        }
        for (p, (param_span, source)) in params.iter_mut().zip(
            patterns
                .items
                .iter()
                .map(|p| (p.pattern.span(), p.initializer.as_ref()))
                .chain(patterns.rest.iter().map(|rest| (rest.span, None))),
        ) {
            let default = source.map(|source| {
                if matches!(
                    p.state,
                    crate::check::initializer::TypeState::Undecided
                        | crate::check::initializer::TypeState::InProgress
                ) {
                    let diagnostics = self.diags.len();
                    let deciding = std::mem::replace(&mut self.deciding_type, false);
                    let value =
                        fx.with_synthetic_expression(|fx| self.check_expr(source, None, fx));
                    self.deciding_type = deciding;
                    p.state = crate::check::initializer::TypeState::decided(
                        if self.diags.len() == diagnostics {
                            value.ty.clone()
                        } else {
                            Type::Error
                        },
                    );
                    value
                } else {
                    self.check_parameter_default(source, &mut None, p.ty(), fx)
                }
            });
            let param_pos = self.pos(param_span);
            let origins = default
                .as_ref()
                .map_or_else(Default::default, |value| self.expr_async_origins(value, fx));
            let mut async_origins = fx.parameter_default_origins(origins, &hir_params);
            if reaction_parameter && self.apparent_type(p.ty()).holds_async_handle() {
                async_origins.extend(crate::check::AsyncOrigins::made(
                    fx.register_async_parameter(param_pos.clone()),
                ));
            }
            if let Some(scope) = fx.scopes.last_mut() {
                scope.pending.remove(&p.name);
            }
            let local = Local {
                annotated: p.annotated,
                ty: p.ty().clone(),
                mutable: true,
                async_origins,
                caught: false,
                function_value_required: None,
                assignment: Default::default(),
            };
            self.declare_local(&p.name, local, param_pos, fx);

            hir_params.push(hir::Param {
                optional: false,
                escape_kind: crate::hir::EscapeKind::None,
                default_can_raise: false,
                name: p.name.clone(),
                ty: p.ty().clone(),
                default,
                foreign_provenance: None,
                pos: pos.clone(),
            });
        }
        fx.parameter_default = saved_default;
        hir_params
    }

    pub(in crate::check) fn check_lambda_body(
        &mut self,
        a: &ast::ArrowFunctionExpression,
        (mut params, record): (
            Vec<ParamSig<'p>>,
            crate::check::lambda_group::LambdaFrame<'p>,
        ),
        (mut ret, result_kind, inferred_void, reaction_parameter): (
            Option<Type>,
            ContextKind,
            bool,
            bool,
        ),
        result_hint: Option<&Type>,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let crate::check::lambda_group::LambdaFrame {
            id,
            frame: mut record,
            parameters,
            defaults,
            origin_start,
            origins,
            suspended,
            shadowed,
        } = record;
        if let Some((mut origins, groups)) = origins {
            fx.async_origins.append(&mut origins);
            fx.group_origins.extend(groups);
        }
        let origin_start = if defaults.is_some() {
            origin_start
        } else {
            fx.async_origins.len()
        };
        let saved_array_depth = std::mem::replace(&mut self.array_literal_depth, 0);
        let saved_operand = std::mem::replace(&mut self.inferring_result_operand, false);
        let inferring_result = inferred_void || ret.is_none();
        if inferring_result {
            self.result_dependencies
                .register(a.span, pos.clone(), ret.is_some());
            self.lambda_result_inference
                .push(crate::check::initializer::LambdaResultInference {
                    span: a.span,
                    pos: pos.clone(),
                    signature: ret.clone().map(|ret| {
                        Type::func(params.iter().map(|p| p.ty().clone()).collect(), ret)
                    }),
                    depends_on_parent: saved_operand,
                    rejected: false,
                });
        }
        if a.r#async {
            ret = ret.map(|ty| match self.apparent_type(&ty) {
                Type::AsyncHandle(value) => *value,
                _ => Type::Error,
            });
        }
        let self_call = fx
            .lambda_initializer
            .as_ref()
            .and_then(|(span, name, named)| {
                let syntax_result = a.return_type.is_some()
                    || matches!(&a.body, ast::ArrowFunctionBody::FunctionBody(_));
                // compiler.md §285 rule 1: the const annotation also decides
                // the result before the body. A result hint does not.
                let decided_result = syntax_result || result_kind == ContextKind::Contextual;
                (*span == a.span && decided_result && ret.is_some()).then(|| {
                    let result = ret.clone().unwrap_or(Type::Error);
                    (
                        name.clone(),
                        *named,
                        crate::types::FuncType {
                            params: params.iter().map(|p| p.ty().clone()).collect(),
                            ret: if a.r#async {
                                Type::async_handle(result)
                            } else {
                                result
                            },
                            callback_typedef: None,
                        },
                    )
                })
            });
        self.next_lambda_ordinal += 1;
        let member = self.lambda_group_member(a.span, fx);
        self.note_worker_arrow_lambda(a.span, id);
        let called_at_once = std::mem::take(&mut self.lambda_called_at_once);
        record.ret = ret.clone().unwrap_or(Type::Error);
        record.result_kind = result_kind;
        record.contextual_void = !a.r#async && a.return_type.is_none() && ret == Some(Type::Void);
        record.inferred_void = inferred_void.then(|| (pos.clone(), false));
        let mut saved = if let Some(flow) = suspended {
            let saved = self.take_lambda_flow(fx);
            self.exit_lambda(*flow, fx);
            fx.frames.push(record);
            fx.scopes.push(parameters);
            if shadowed {
                fx.shadowed_narrowing_scopes.insert(fx.scopes.len() - 1);
            }
            saved
        } else {
            self.enter_lambda(record, parameters, called_at_once, fx)
        };
        let hir_params = defaults.unwrap_or_else(|| {
            // compiler.md §446: defaults do not inherit the expression state of the reader.
            let context = self.enter_independent_body();
            let defaults = self.check_lambda_parameter_defaults(
                &mut params,
                &a.params,
                &pos,
                fx,
                reaction_parameter,
            );
            self.leave_independent_body(context);
            defaults
        });
        // compiler.md §443.1a: publish the parameter decision before the body.
        if let Some(scope) = fx
            .scopes
            .iter_mut()
            .rev()
            .find(|s| s.lambda_groups.contains_key(&a.span))
        {
            let run = scope.lambda_groups[&a.span];
            if let Some(member) = scope.lambda_runs[run]
                .members
                .iter_mut()
                .find(|m| m.span == a.span)
            {
                member.ready = true;
                member.params = params.clone();
                if let Some(signature) = &mut member.signature {
                    signature.params = params.iter().map(|p| p.ty().clone()).collect();
                }
            }
        }
        #[cfg(test)]
        crate::check::lambda_decision_tests::record(self);
        // §293 rule 7: parameter defaults are outside the member body.
        if let Some(member) = &member {
            let members = fx
                .scopes
                .iter()
                .rev()
                .find_map(|s| {
                    s.lambda_groups
                        .get(&member.span)
                        .map(|index| s.lambda_runs[*index].members.clone())
                })
                .unwrap_or_default();
            if let Some(scope) = fx.scopes.last_mut() {
                scope.group_members = members.into_iter().map(|m| (m.name.clone(), m)).collect();
            }
        }
        self.cache_global_lambda_defaults(a.span, id, &hir_params);
        let parameter_patterns = params
            .iter()
            .cloned()
            .zip(
                a.params
                    .items
                    .iter()
                    .map(|parameter| parameter.pattern.clone_in(self.prog.allocator)),
            )
            .collect::<Vec<_>>();
        let entry = self.bind_parameter_patterns(parameter_patterns, a.params.rest.as_deref(), fx);
        if let Some((name, named, mut signature)) = self_call {
            signature.params = params.iter().map(|p| p.ty().clone()).collect();
            if let Some(scope) = fx.scopes.last_mut() {
                scope.self_call = Some((
                    name,
                    id,
                    signature,
                    a.r#async,
                    named.then(|| crate::check::CheckedLambdaDefaults {
                        id,
                        params: hir_params.clone(),
                    }),
                ));
            }
        }
        let (body, prefix) =
            fx.with_synthetic_owner(crate::check::SyntheticOwnerKind::ArrowBody, |fx| {
                match &a.body {
                    body if body.as_expression().is_some() => {
                        let Some(e) = body.as_expression() else {
                            return Vec::new();
                        };
                        // compiler.md §236 rule 3: an unannotated body whose
                        // leaves mix a handle and a value takes the value type
                        // of its handle leaf, and splits as a return does.
                        if a.r#async && ret.is_none() {
                            if let Some(value) = self.mixed_body_result(e, fx) {
                                if let Some(frame) = fx.frames.last_mut() {
                                    frame.ret = value.clone();
                                }
                                ret = Some(value);
                            }
                        }
                        // compiler.md §237 rules 2 and 4: a body of a `void`
                        // result is a `return` of the body.
                        let void_result = ret
                            .as_ref()
                            .is_some_and(|ty| self.apparent_type(ty) == Type::Void);
                        if (a.r#async && ret.is_some()) || void_result {
                            let mut out = Vec::new();
                            self.check_return(
                                &ast::ReturnStatement::new(
                                    e.span(),
                                    Some(e.clone_in(self.prog.allocator)),
                                    &oxc_ast::builder::AstBuilder::new(self.prog.allocator),
                                ),
                                fx,
                                &mut out,
                            );
                            // compiler.md §397 rule 1: the expression ends at this exit.
                            fx.collect_null_exit();
                            return out;
                        }
                        let diagnostics = self.diags.len();
                        // compiler.md §383 rule 1: the whole body is a return operand.
                        self.mark_typed_use(e, crate::check::staying::TypedUse::Return);
                        let mut checked = match &ret {
                            Some(ret) => self
                                .undefined_value_at(e, ret, false, fx)
                                .map(|mut value| {
                                    value.ty = ret.clone();
                                    value
                                })
                                .unwrap_or_else(|| {
                                    self.check_expr_as(e, Some(ret), result_kind, fx)
                                }),
                            None => {
                                let saved_operand =
                                    std::mem::replace(&mut self.inferring_result_operand, true);
                                let checked = self.check_expr_keeping_void(e, result_hint, fx);
                                self.inferring_result_operand = saved_operand;
                                checked
                            }
                        };
                        self.clear_typed_use(e);
                        // compiler.md §238 rule 1: a body of type `void` gives
                        // the result `void`.
                        if ret.is_none() && self.apparent_type(&checked.ty) == Type::Void {
                            ret = Some(Type::Void);
                            if let Some(frame) = fx.frames.last_mut() {
                                frame.ret = Type::Void;
                            }
                            return self.void_leaf_statements(checked);
                        }
                        if let Some(ret) = &ret {
                            self.require_expr_assignable(
                                &mut checked,
                                &ret.clone(),
                                fx,
                                "the lambda body",
                            );
                        } else {
                            ret = Some(checked.ty.clone());
                            if a.r#async {
                                let expected = match self.apparent_type(&checked.ty) {
                                    Type::AsyncHandle(inner) => *inner,
                                    _ => checked.ty.clone(),
                                };
                                ret = Some(expected.clone());
                                // compiler.md §236 rule 1: a handle body adopts
                                // the handle.
                                let mut out = Vec::new();
                                let body_pos = checked.pos.clone();
                                match self.adopt_returned_handle(
                                    checked, &expected, fx, &body_pos, &mut out,
                                ) {
                                    None => return out,
                                    Some(value) => checked = value,
                                }
                                self.require_return_assignable(&mut checked, &expected, fx);
                            }
                        }
                        // A rejected body reads its handles, so it gives no
                        // second diagnostic.
                        if self.transfers_async_origins(&checked.ty)
                            || self.diags.len() != diagnostics
                        {
                            let origins = self.expr_async_origins(&checked, fx);
                            fx.handle_return_async_origins(&origins);
                        }
                        // compiler.md §397 rule 1: the expression ends at this exit.
                        fx.collect_null_exit();
                        let value_pos = checked.pos.clone();
                        vec![hir::Stmt::Return {
                            value: Some(checked),
                            pos: value_pos,
                        }]
                    }
                    ast::ArrowFunctionBody::FunctionBody(block) => {
                        self.reserve_block_declarations(&block.statements, fx);
                        let mut out = Vec::new();
                        for s in &block.statements {
                            self.check_stmt(s, fx, &mut out);
                        }
                        if let Some(ret) = &ret {
                            self.end_tail_enum_switches(ret, &mut out);
                            if !matches!(&self.apparent_type(ret), Type::Void | Type::Error)
                                && crate::check::fallthrough::sequence_can_fall_through(&out)
                            {
                                self.reject_subset(
                                    if self.ts_return_coverage(&out) {
                                        RejectionSite::LambdaReturnCoverage
                                    } else {
                                        RejectionSite::LambdaReturnPathMissing
                                    },
                                    "not all paths return a value",
                                    pos.clone(),
                                );
                            }
                        }
                        out
                    }
                    _ => Vec::new(),
                }
            });
        let mut statements = entry;
        statements.extend(prefix.into_statements());
        statements.extend(body);
        let body = statements;
        let body = if crate::check::has_dispose_binding(&body) {
            crate::check::using_scope::structure(body, &mut self.next_using_switch_id)
        } else {
            body
        };
        let adoptions = std::mem::replace(&mut fx.adoptions, std::mem::take(&mut saved.adoptions));
        let body = self.adoption_epilogue(body, adoptions, &pos);
        if crate::check::fallthrough::sequence_can_fall_through(&body) {
            fx.collect_null_exit();
        }
        let made_null_facts = fx.frames.last().and_then(|frame| frame.null_exits.facts());
        self.exit_lambda(saved, fx);
        if called_at_once {
            self.end_null_facts_after_called_lambda(&body, fx);
        }
        fx.scopes.pop();
        fx.shadowed_narrowing_scopes.remove(&fx.scopes.len());
        let frame = fx.frames.pop();
        if frame.as_ref().is_some_and(|frame| {
            frame
                .inferred_void
                .as_ref()
                .is_some_and(|(_, reported)| *reported)
        }) {
            ret = Some(Type::Error);
        }
        if inferring_result
            && self
                .lambda_result_inference
                .pop()
                .is_some_and(|result| result.rejected)
        {
            ret = Some(Type::Error);
        }
        if self.result_dependencies.rejected.contains(&a.span) {
            ret = Some(Type::Error);
        }
        self.inferring_result_operand = saved_operand;
        let mut captures: Vec<hir::Capture> = frame
            .map(|f| f.captures.borrow().clone())
            .unwrap_or_default();
        // compiler.md §377 rule 7: the record states that the lambda holds
        // a write site of the binding. The scopes are those at the lambda,
        // so the name resolves to the captured binding.
        for capture in captures.iter_mut().filter(|capture| capture.by_reference) {
            capture.writes = crate::check::write_position::captured_binding(fx, &capture.name)
                .is_none_or(|(local, _)| {
                    crate::check::write_position::holds_write(&local.assignment, a.span)
                });
        }
        // compiler.md §387 rule 7: a staying body can call a writer
        // without capturing the written binding itself.
        if !self.prog.paths.called.established.contains(&a.span) {
            let effects = hir::NarrowingEffects::body(
                &body,
                self.narrowing_classes(),
                self.narrowing_helpers(),
                hir::StoreTypes::Checked(&|ty| self.apparent_type(ty)),
            );
            self.apply_narrowing_effects(
                &hir::NarrowingEffects {
                    called_stores: effects.called_stores,
                    ..Default::default()
                },
                fx,
            );
        }
        // compiler.md §374 rule 8 and §377 rules 1 and 5: a fact of a
        // binding that the lambda captures by reference ends at the lambda
        // if the lambda holds a write site of the binding. A fact of a
        // field path of the binding ends at each such lambda. The lambda
        // shares the binding, so a later read names the shared location
        // (C17).
        for capture in captures.iter().filter(|capture| {
            capture.by_reference && !self.prog.paths.called.established.contains(&a.span)
        }) {
            let prefix = format!("{}.", capture.name);
            let ends = |fact: &NarrowingFact| {
                capture.writes && fact.key == capture.name || fact.starts_with(&prefix)
            };
            let ended: Vec<_> = fx
                .narrowed
                .iter()
                .filter(|fact| ends(fact))
                .cloned()
                .collect();
            fx.narrowed.retain(|fact| !ends(fact));
            // compiler.md §378 rule 6: a lambda that the program calls at
            // once is in the flow of the function, so the null fact of a
            // local ends if the lambda holds a write of the local.
            if called_at_once && capture.writes {
                fx.narrowed
                    .remove(NarrowingFact::null_key(&capture.name).as_str());
            }
            for fact in ended.into_iter().filter(|fact| fact.narrows_type()) {
                fx.ended_shared_narrowing.insert_fact(fact);
            }
        }
        // compiler.md §386 rules 1 and 4: made facts follow ended facts.
        if let Some(facts) = made_null_facts {
            fx.narrowed.extend_facts(facts);
        }
        if !self.has_rejected_capture(id) {
            self.report_unhandled_async_origins(fx, origin_start);
        }
        fx.async_origins.truncate(origin_start);
        fx.group_origins.retain(|id| (*id as usize) < origin_start);
        let ret = ret.unwrap_or(Type::Error);
        let result = if a.r#async {
            Type::AsyncHandle(Box::new(ret.clone()))
        } else {
            ret.clone()
        };
        // compiler.md §290 rule 3: a rejected result gives the lambda type Error.
        let ty = if self.apparent_type(&ret) == Type::Error
            || params
                .iter()
                .any(|p| self.apparent_type(p.ty()) == Type::Error)
        {
            Type::Error
        } else {
            Type::func(params.iter().map(|p| p.ty().clone()).collect(), result)
        };
        self.array_literal_depth = saved_array_depth;
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Lambda {
                called: self.prog.paths.called.established.contains(&a.span),
                group: member.map(|member| member.group),
                id,
                params: hir_params,
                is_async: a.r#async,
                owns_environment: a.r#async,
                ret,
                body,
                captures,
                can_raise: false,
            },
            ty,
            pos,
        }
    }
}

/// The evaluation of a lambda body: at once when the lambda is the callee
/// of a call (compiler.md §241 rule 2).
fn evaluation_of(called_at_once: bool) -> crate::check::Evaluation {
    if called_at_once {
        crate::check::Evaluation::AtOnce
    } else {
        crate::check::Evaluation::Deferred
    }
}

/// compiler.md §286 rules 1 and 3a: inspect this block's returns only.
pub(in crate::check) fn returns_matching(
    statements: &[ast::Statement],
    operand: fn(&ast::Expression) -> bool,
) -> bool {
    statements.iter().any(|statement| match statement {
        ast::Statement::ReturnStatement(r) => r.argument.as_ref().is_some_and(operand),
        ast::Statement::BlockStatement(block) => returns_matching(&block.body, operand),
        ast::Statement::IfStatement(i) => {
            returns_matching(std::slice::from_ref(&i.consequent), operand)
                || i.alternate
                    .as_ref()
                    .is_some_and(|alt| returns_matching(std::slice::from_ref(alt), operand))
        }
        ast::Statement::WhileStatement(w) => {
            returns_matching(std::slice::from_ref(&w.body), operand)
        }
        ast::Statement::DoWhileStatement(d) => {
            returns_matching(std::slice::from_ref(&d.body), operand)
        }
        ast::Statement::ForStatement(f) => returns_matching(std::slice::from_ref(&f.body), operand),
        ast::Statement::ForInStatement(f) => {
            returns_matching(std::slice::from_ref(&f.body), operand)
        }
        ast::Statement::ForOfStatement(f) => {
            returns_matching(std::slice::from_ref(&f.body), operand)
        }
        ast::Statement::LabeledStatement(l) => {
            returns_matching(std::slice::from_ref(&l.body), operand)
        }
        ast::Statement::SwitchStatement(s) => s
            .cases
            .iter()
            .any(|case| returns_matching(&case.consequent, operand)),
        ast::Statement::TryStatement(t) => {
            returns_matching(&t.block.body, operand)
                || t.handler
                    .as_ref()
                    .is_some_and(|handler| returns_matching(&handler.body.body, operand))
                || t.finalizer
                    .as_ref()
                    .is_some_and(|finalizer| returns_matching(&finalizer.body, operand))
        }
        _ => false,
    })
}

/// compiler.md §286 rule 3a: parentheses and conditionals expose leaves.
fn nonvoid_return_syntax(expr: &ast::Expression) -> bool {
    match super::unparen_expr(expr) {
        ast::Expression::ConditionalExpression(c) => {
            nonvoid_return_syntax(&c.consequent) || nonvoid_return_syntax(&c.alternate)
        }
        ast::Expression::Identifier(id) => id.name == "undefined",
        ast::Expression::NumericLiteral(_)
        | ast::Expression::StringLiteral(_)
        | ast::Expression::BooleanLiteral(_)
        | ast::Expression::NullLiteral(_)
        | ast::Expression::BigIntLiteral(_)
        | ast::Expression::RegExpLiteral(_)
        | ast::Expression::TemplateLiteral(_)
        | ast::Expression::ArrayExpression(_)
        | ast::Expression::ObjectExpression(_)
        | ast::Expression::UnaryExpression(_)
        | ast::Expression::LogicalExpression(_)
        | ast::Expression::BinaryExpression(_)
        | ast::Expression::UpdateExpression(_)
        | ast::Expression::NewExpression(_)
        | ast::Expression::ThisExpression(_)
        | ast::Expression::ArrowFunctionExpression(_)
        | ast::Expression::FunctionExpression(_) => true,
        _ => false,
    }
}

#[cfg(test)]
#[path = "lambda_default_tests.rs"]
mod default_tests;
