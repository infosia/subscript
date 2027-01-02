//! Checks calls on checked receivers (compiler.md §82.4).
use super::*;
use crate::check::FnCtx;
use crate::check::{rejection::RejectionSite, ParamSig};
use crate::hir::{AsyncCallee, WorkerFn};
impl<'p> Checker<'p> {
    /// Checks `receiver.name(...)` from an already-checked receiver.
    pub(in crate::check) fn check_method_call_on(
        &mut self,
        recv: hir::Expr,
        property: &ast::IdentifierName,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        self.with_expression_work(|checker| {

        if let Type::GenericUnion(members) = &recv.ty {
            let members = members.clone();
            let mut result: Option<hir::Expr> = None;
            for member in members.iter() {
                let mut value = recv.clone();
                value.ty = member.clone();
                let checked = checker.check_method_call_on(value, property, c, fx, pos.clone());
                if let Some(result) = &mut result {
                    result.ty = checker.generic_union(&result.ty, &checked.ty);
                } else {
                    result = Some(checked);
                }
            }
            return result.unwrap_or_else(|| checker.err_expr(pos));
        }
        if let Some(value) = checker.check_constrained_method_call(&recv, property, c, fx, &pos, false) {
            return value;
        }
        let mut recv = checker.apparent_expr(recv);
        checker.convert_string_operand(&mut recv, crate::check::string_operand::StringOperand::Member);
        // §231 rule 1: a user class or an interface constraint has user methods.
        if matches!(checker.apparent_type(&recv.ty), Type::Class(id) if id != checker.error_class)
            || matches!(checker.apparent_type(&recv.ty), Type::Interface(_))
        {
            checker.mark_user_call(c, true);
        }
        let mut name = property.name.to_string();
        let mut inferred = None;
        let mut result_type = None;
        let prop_pos = checker.pos(property.span);
        // §143 rule 1a: a method call on a type parameter with
        // no constraint is an error for every type argument (`tsc` TS2339).
        if checker.is_unconstrained_type_parameter(&recv.ty) {
            let type_name = checker.type_name(&recv.ty);
            checker.reject_subset(
                RejectionSite::ValueClassMethodMissing,
                format!("`{type_name}` has no method `{name}`"),
                prop_pos,
            );
            checker.check_poisoned_arguments(&c.arguments, fx);
            return checker.err_expr(pos);
        }
        // §82.4 rule 3: the call names the instance, not the template.
        if let Type::Class(class) = &checker.apparent_type(&recv.ty) {
            let class = *class;
            if checker.reject_member_access(class, &name, false, false, fx, prop_pos.clone()) {
                return checker.err_expr(pos);
            }
            if checker.class_sigs[class.0].has_generic_method(&name, false) {
                let Some(instance) = checker.instantiate_generic_method_call(
                    class,
                    &name,
                    c,
                    false,
                    fx,
                    prop_pos.clone(),
                ) else {
                    return checker.err_expr(pos);
                };
                name = instance.name;
                inferred = instance.arguments;
                result_type = Some(instance.result);
            }
        }
        if checker.is_error_type(&recv.ty) && name == "toString" {
            checker.check_args(
                RejectionSite::ScalarToStringArgumentCount,
                &[],
                &c.arguments,
                fx,
                &pos,
                &name,
            );
            if c.type_arguments.is_some() {
                checker.reject_subset(
                    RejectionSite::ToStringTypeArguments,
                    "`toString` is not generic",
                    pos.clone(),
                );
            }
            return checker.error_to_string(recv, pos);
        }
        let name = name;
        let mk = |recv: hir::Expr, args: Vec<hir::Expr>, ty: Type, pos: Pos| hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Call { reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: Callee::Method {
                    recv: Box::new(recv),
                    name: hir::Symbol::from_full_text(name.clone()),
                },
                args,
            },
            ty,
            pos,
        };
        checker.note_staying_callback(&recv.ty, &name, c);
        match checker.apparent_type(&recv.ty.clone()) {
            Type::Error => checker.err_expr(pos),
            ty if checker.apparent_type(&ty).is_numeric() => {
                checker.check_number_method(recv, &name, c, fx, pos, prop_pos)
            }
            Type::TaskGroup => checker.check_task_group_method(recv, &name, c, fx, pos),
            Type::Interface(interface) => {
                checker.check_interface_method_call(recv, &interface, property, c, fx, pos)
            }
            Type::Date => checker.check_date_method(recv, &name, c, fx, pos, prop_pos),
            Type::Map(key, value) => {
                checker.check_map_method(recv, *key, *value, &name, c, fx, pos, prop_pos)
            }
            Type::Set(key) => checker.check_set_method(recv, *key, &name, c, fx, pos, prop_pos),
            Type::Worker(input, output) => {
                let (function, params, ret) = match name.as_str() {
                    "post" => (
                        WorkerFn::Post,
                        vec![ParamSig {
                            annotated: false,
                            name: "message".to_string(),
                            state: crate::check::initializer::TypeState::decided((*input).clone()),
                            initializer: None,
                            optional: false,
                            has_default: false,
                        }],
                        Type::Void,
                    ),
                    "poll" => (
                        WorkerFn::Poll,
                        Vec::new(),
                        Type::Nullable(
                            output.clone(),
                            crate::ambient::nullable_result("Worker", "poll"),
                        ),
                    ),
                    "close" => (WorkerFn::Close, Vec::new(), Type::Void),
                    "join" => (WorkerFn::Join, Vec::new(), Type::Void),
                    // compiler.md §349 rule 1: an ordinary handle.
                    "receive" => (
                        WorkerFn::Receive,
                        Vec::new(),
                        Type::async_handle(Type::Nullable(
                            output.clone(),
                            crate::ambient::nullable_result("Worker", "receive"),
                        )),
                    ),
                    _ => {
                        let type_name = checker.type_name(&Type::Worker(input, output));
                        checker.reject_subset(
                            if super::is_object_member(&name) {
                                RejectionSite::WorkerObjectMethod
                            } else {
                                RejectionSite::WorkerUnknownMethod
                            },
                            format!("`{type_name}` has no method `{name}`"),
                            prop_pos,
                        );
                        return checker.err_expr(pos);
                    }
                };
                let mut args = vec![recv];
                args.extend(checker.check_args(
                    RejectionSite::InboxWaitArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    &name,
                ));
                let value = hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Call { reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                        callee: Callee::Worker(function),
                        args,
                    },
                    ty: ret,
                    pos,
                };
                checker.track_async_call_result(value, fx)
            }
            Type::Inbox(message) => {
                let function = match name.as_str() {
                    "wait" => WorkerFn::InboxWait,
                    "poll" => WorkerFn::InboxPoll,
                    _ => {
                        let type_name = checker.type_name(&Type::Inbox(message));
                        checker.reject_subset(
                            if super::is_object_member(&name) {
                                RejectionSite::InboxObjectMethod
                            } else {
                                RejectionSite::InboxUnknownMethod
                            },
                            format!("`{type_name}` has no method `{name}`"),
                            prop_pos,
                        );
                        return checker.err_expr(pos);
                    }
                };
                let mut args = vec![recv];
                args.extend(checker.check_args(
                    RejectionSite::OutboxPostArgumentCount,
                    &[],
                    &c.arguments,
                    fx,
                    &pos,
                    &name,
                ));
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Call { reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                        callee: Callee::Worker(function),
                        args,
                    },
                    ty: Type::nullable_spelled(
                        *message,
                        crate::ambient::nullable_result("Inbox", &name),
                    ),
                    pos,
                }
            }
            Type::Outbox(message) => {
                if name != "post" {
                    let type_name = checker.type_name(&Type::Outbox(message));
                    checker.reject_subset(
                        if super::is_object_member(&name) {
                            RejectionSite::OutboxObjectMethod
                        } else {
                            RejectionSite::OutboxUnknownMethod
                        },
                        format!("`{type_name}` has no method `{name}`"),
                        prop_pos,
                    );
                    return checker.err_expr(pos);
                }
                let params = [ParamSig {
                    annotated: false,
                    name: "message".to_string(),
                    state: crate::check::initializer::TypeState::decided((*message).clone()),
                    initializer: None,
                    optional: false,
                    has_default: false,
                }];
                let mut args = vec![recv];
                args.extend(checker.check_args(
                    RejectionSite::FixedArrayPushArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    &name,
                ));
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Call { reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                        callee: Callee::Worker(WorkerFn::OutboxPost),
                        args,
                    },
                    ty: Type::Void,
                    pos,
                }
            }
            Type::Array(elem) => match name.as_str() {
                "push" => checker.check_array_push(recv, (*elem).clone(), c, fx, pos),
                "pop" => {
                    let args = checker.check_args(
                        RejectionSite::ArrayPopArgumentCount,
                        &[],
                        &c.arguments,
                        fx,
                        &pos,
                        "pop",
                    );
                    let ty = checker.removal_result((*elem).clone(), "pop");
                    let mut call = mk(recv, args, ty, pos);
                    if let ExprKind::Call { empty_removal, .. } = &mut call.kind {
                        *empty_removal = checker.empty_removal(&elem);
                    }
                    call
                }
                other => {
                    // The §9 method intrinsics (stdlib.md §9, Q22).
                    if other == "toString" && !c.arguments.is_empty() {
                        checker.reject_subset(
                            RejectionSite::ToStringArgumentCount,
                            "`toString` expects no arguments",
                            pos.clone(),
                        );
                        return checker.err_expr(pos);
                    }
                    if let Some(f) = crate::ambient::arr_method(other) {
                        return checker.check_array_method(
                            recv,
                            (*elem).clone(),
                            (f, &name),
                            c,
                            fx,
                            pos,
                        );
                    }
                    if !checker.arr_subset_rejection(other, prop_pos.clone()) {
                        checker.arr_surface_error(other, prop_pos.clone());
                    }
                    checker.err_expr(pos)
                }
            },
            // Q27 accepts the closure-taking `every` family on the
            // in-place fixed buffer. Other checker-owned Array methods
            // retain a named S014; `push`/`pop` are not in that table and
            // keep the standing "no method" diagnostic.
            Type::FixedArray(elem, n) => {
                if let Some(f) = crate::ambient::arr_method(&name) {
                    if f.on_fixed_array() {
                        return checker.check_array_method(
                            recv,
                            (*elem).clone(),
                            (f, &name),
                            c,
                            fx,
                            pos,
                        );
                    }
                    checker.reject_api_form(
                        "FixedArray<T, N>",
                        "non-callback T[] methods",
                        &name,
                        prop_pos.clone(),
                    );
                    return checker.err_expr(pos);
                }
                let type_name = checker.type_name(&Type::FixedArray(elem, n));
                checker.reject_subset(
                    if super::is_object_member(&name) {
                        RejectionSite::FixedArrayObjectMethod
                    } else {
                        RejectionSite::FixedArrayUnknownMethod
                    },
                    format!("`{type_name}` has no method `{name}`"),
                    prop_pos,
                );
                checker.err_expr(pos)
            }
            Type::Str => match name.as_str() {
                "search" | "replace" | "replaceAll" | "split" => {
                    checker.check_string_pattern_method(recv, &name, c, fx, pos, prop_pos)
                }
                "normalize" => checker.check_normalize(recv, c, pos, prop_pos),
                other => {
                    // The §8 method intrinsics (stdlib.md §8, Q21).
                    if let Some(f) = crate::ambient::str_method(other) {
                        return checker.check_str_method(recv, (f, &name), c, fx, pos);
                    }
                    if !checker.str_subset_rejection(other, prop_pos.clone()) {
                        checker.str_surface_error(other, prop_pos.clone());
                    }
                    checker.err_expr(pos)
                }
            },
            Type::RegExp => checker.check_regex_method(recv, &name, c, fx, pos, prop_pos),
            Type::Generator(y) => match name.as_str() {
                "next" => {
                    let args = checker.check_args(
                        RejectionSite::GeneratorNextArgumentCount,
                        &[],
                        &c.arguments,
                        fx,
                        &pos,
                        "next",
                    );
                    let step = Type::iter_result((*y).clone());
                    match crate::check::layout::class_independent_layout(&step) {
                        crate::check::layout::IndependentLayout::Fits => mk(recv, args, step, pos),
                        crate::check::layout::IndependentLayout::TooLarge => {
                            checker.reject_subset(
                                RejectionSite::CoroutineStepLayoutLimit,
                                format!(
                                    "coroutine step-result layout exceeds the supported \
                                     aggregate limit of {} bytes",
                                    crate::types::MAX_AGGREGATE_BYTES
                                ),
                                prop_pos,
                            );
                            checker.err_expr(pos)
                        }
                        crate::check::layout::IndependentLayout::DependsOnClass => {
                            checker.pending_layouts.push((
                                step.clone(),
                                prop_pos,
                                "coroutine step-result layout",
                            ));
                            mk(recv, args, step, pos)
                        }
                    }
                }
                other => {
                    checker.reject_subset(
                        RejectionSite::CoroutineReturnOrThrowCall,
                        format!("`{}` is outside the coroutine surface (next)", other),
                        prop_pos.clone(),
                    );
                    checker.err_expr(pos)
                }
            },
            Type::Class(id) => {
                // compiler.md §381 rule 1: a getter call calls the value of the getter.
                if checker.class_sigs[id.0].has_accessor(&name) {
                    return checker.check_getter_call(id, recv, &name, c, fx, (pos, prop_pos));
                }
                if checker.callable_field(id, &name) {
                    let mut field = checker.member_on(recv, &name, prop_pos, None, fx);
                    checker.apply_narrowing(&mut field, fx);
                    // compiler.md §378 rule 8: a callee is a typed use.
                    checker.reject_null_fact_read(
                        &field,
                        Some(crate::check::staying::TypedUse::Member),
                        fx,
                    );
                    return checker.check_indirect_call(field, c, fx, pos);
                }
                let generic = checker.class_sigs[id.0].methods.get(&name).is_some_and(|sig| sig.generic);
                if !checker.defers_call_arguments(generic) {
                    checker.decide_method_parameters(id, &name, false);
                }
                let sig = checker.class_sigs[id.0].methods.get(&name).cloned();
                match sig {
                    Some(mut sig) => {
                        sig.ret = result_type.clone().unwrap_or(sig.ret);
                        sig = checker.member_signature(id, sig, fx);
                        if sig.is_async {
                            let args = checker.check_args_with_arguments(
                                RejectionSite::AsyncMethodArgumentCount,
                                &sig.params,
                                &c.arguments,
                                fx,
                                &pos,
                                &name,
                                                        inferred.take(),
                            sig.generic,
                            );
                            let origin = fx.register_async_origin(pos.clone());
                            return hir::Expr {
                                source_end: 0,
                                pending_work: None,
                                kind: ExprKind::AsyncHandleCreate {
                                    callee: AsyncCallee::Method {
                                        class: id,
                                        receiver: Box::new(recv),
                                        name: hir::Symbol::from_full_text(name),
                                    },
                                    args,
                                    origin,
                                },
                                ty: Type::async_handle(sig.ret),
                                pos,
                            };
                        }
                        let args = checker.check_args_with_arguments(
                            RejectionSite::InstanceMethodArgumentCount,
                            &sig.params,
                            &c.arguments,
                            fx,
                            &pos,
                            &name,
                                                inferred.take(),
                        sig.generic,
                        );
                        let value = mk(recv, args, sig.ret, pos);
                        checker.track_async_call_result(value, fx)
                    }
                    None => {
                        let class_name = checker.classes[id.0].name.clone();
                        if checker.class_sigs[id.0].has_static_member(&name) {
                            checker.reject_subset(RejectionSite::InstanceStaticMethodCall, format!(
                                    "`{class_name}.{name}` is static and must be accessed through the class name"
                                ), prop_pos.clone());
                            return checker.err_expr(pos);
                        }
                        checker.reject_subset(
                            if super::is_object_member(&name) {
                                RejectionSite::ClassObjectMethodCall
                            } else {
                                RejectionSite::ClassUndeclaredMethodCall
                            },
                            format!("`{}` has no method `{}`", class_name, name),
                            prop_pos.clone(),
                        );
                        checker.err_expr(pos)
                    }
                }
            }
            other => {
                let type_name = checker.type_name(&other);
                checker.reject_subset(
                    match checker.apparent_type(&other) {
                        Type::Bool => RejectionSite::BooleanMethod,
                        Type::Func(_) => RejectionSite::FunctionMethod,
                        Type::Generator(_) => RejectionSite::GeneratorMethod,
                        Type::Enum(_) => RejectionSite::EnumMethod,
                        _ => RejectionSite::InvalidReceiverMethod,
                    },
                    format!("`{}` has no method `{}`", type_name, name),
                    prop_pos.clone(),
                );
                checker.err_expr(pos)
            }
        }

        })
    }
}
