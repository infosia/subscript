//! Checks array instance method arguments and intrinsics under stdlib.md §9 and compiler.md §171.

use super::*;

impl<'p> Checker<'p> {
    /// Checks an accepted `Array` method call (stdlib.md §9, Q22):
    /// validates the arguments against the method's fixed shape,
    /// normalizes the optional ones (`join` separator, `slice`/`fill`
    /// range), types the callbacks under C5, and emits the
    /// [`Callee::Arr`] intrinsic with the receiver first.
    pub(in crate::check::expr) fn check_array_method(
        &mut self,
        recv: hir::Expr,
        elem: Type,
        (f, name): (ArrFn, &str),
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        use ArrFn as A;
        let arr_ty = Type::array(elem.clone());
        let callback_spec = CallbackSpec {
            array_container: !matches!(self.apparent_type(&recv.ty), Type::FixedArray(..)),
            ..CallbackSpec::new(super::CallbackMethod::Array(f))
        };
        if matches!(
            f.counted_class(),
            hir::CountedArrayMethod::Callback | hir::CountedArrayMethod::Search
        ) && !self.instance_restriction(
            crate::check::opaque::InstanceRestriction::ArrayElementKind,
            &elem,
        ) && self.apparent_type(&elem).counted_type().is_some()
        {
            self.reject_subset(
                RejectionSite::ArrayElementDomain,
                counted_method_message(
                    &self.apparent_type(&elem),
                    format!("`{}` cannot carry a counted element type (§171)", f.name()),
                ),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let mk = |args: Vec<hir::Expr>, ty: Type, pos: Pos| hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: Callee::Arr(f),
                args,
            },
            ty,
            pos,
        };
        let int_default = |value: i64, pos: &Pos| hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Int(value),
            ty: Type::I32,
            pos: pos.clone(),
        };
        // §409 rule 4: equality searches must not expose box identity.
        if matches!(f, A::IndexOf | A::LastIndexOf | A::Includes)
            && matches!(self.apparent_type(&elem), Type::Nullable(inner, _) if matches!(self.apparent_type(&inner), Type::Class(id) if self.classes[id.0].is_value))
        {
            let name = self.type_name(&elem);
            let test =
                if self.apparent_type(&elem).absence() == Some(crate::types::Absence::Undefined) {
                    "a `=== undefined` test"
                } else {
                    "a null test"
                };
            let mut diagnostic = crate::check::rejection::diagnostic(
                RejectionSite::ErasedAssignableEquality,
                format!("`{}` on `{name}` elements compares box references, like `===` on two `{name}` operands; use a loop with {test} and a field comparison", f.name()),
                pos.clone(),
            );
            {
                const EXAMPLE: crate::divergence::DivergenceEntry = crate::divergence::DivergenceEntry {
                    ts: "@ValueType class V { x: i32 = 1; }\nfunction f(xs: (V | null)[], v: V): boolean { return xs.includes(v); }",
                    subscript: "@ValueType class V { x: i32 = 1; }\nfunction f(xs: (V | null)[], v: V): boolean { for (const x of xs) { if (x !== null && x.x === v.x) return true; } return false; }",
                    why: "Equality searches compare box references, like === on two nullable value operands. Use a loop with a null test and a field comparison.",
                    collision: "C24; compiler.md §409 rule 4",
                };
                const UNDEFINED_EXAMPLE: crate::divergence::DivergenceEntry = crate::divergence::DivergenceEntry {
                    ts: "@ValueType class V { x:i32=1; } function f(xs:(V|undefined)[],v:V):boolean{return xs.includes(v);}",
                    subscript: "@ValueType class V { x:i32=1; } function f(xs:(V|undefined)[],v:V):boolean{for(const x of xs){if(x===undefined)continue;if(x.x===v.x)return true;}return false;}",
                    why: "Equality searches compare box references. Use a loop with a === undefined test and a field comparison.",
                    collision: "C24; compiler.md §409 rule 4",
                };
                diagnostic.example = Some(
                    if self.apparent_type(&elem).absence() == Some(crate::types::Absence::Undefined)
                    {
                        &UNDEFINED_EXAMPLE
                    } else {
                        &EXAMPLE
                    },
                );
            }
            self.diags.push(diagnostic);
            return self.err_expr(pos);
        }
        // The callback-taking methods (and the equality searches) move
        // element values across the runtime↔script boundary; the
        // checker gates the element kinds that can (Q22).
        let needs_elem_kind =
            f.takes_callback() || matches!(f, A::IndexOf | A::LastIndexOf | A::Includes);
        if !self.instance_restriction(
            crate::check::opaque::InstanceRestriction::ArrayElementKind,
            &elem,
        ) && needs_elem_kind
            && self.arr_elem_kind(&elem).is_none()
        {
            let elem_n = self.type_name(&elem);
            self.reject_subset(
                if matches!(f, A::IndexOf | A::LastIndexOf | A::Includes)
                    && matches!(self.apparent_type(&elem), Type::Class(id) if self.classes[id.0].is_value)
                { RejectionSite::ValueArraySearch } else { RejectionSite::ArrayElementDomain },
                format!(
                    "`{}` is defined per element kind (scalars, strings, `Date`, \
                     reference classes); `{}` elements are outside that set (Q22)",
                    f.name(),
                    elem_n
                ),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        if matches!(f, A::Find | A::FindLast)
            && matches!(
                self.apparent_type(&elem),
                Type::Nullable(_, crate::types::Absence::Null)
            )
        {
            // §459.1 rule 4: the result needs both spellings.
            self.reject_nullable_search(&elem, "(T | null)[]", f.name(), pos.clone());
            return self.err_expr(pos);
        }
        if matches!(f, A::Find | A::FindLast)
            && self.apparent_type(&elem).absence() != Some(crate::types::Absence::Undefined)
            && !self.map_get_value_ok(&elem)
        {
            self.arr_subset_rejection(f.name(), pos.clone());
            return self.err_expr(pos);
        }
        match f {
            A::At => {
                let mut args = vec![recv];
                args.extend(self.check_args(
                    RejectionSite::ArrayAtArgumentCount,
                    &[ParamSig::positional(Type::I32)],
                    &c.arguments,
                    fx,
                    &pos,
                    name,
                ));
                mk(args, elem, pos)
            }
            A::IndexOf | A::LastIndexOf | A::Includes => {
                let params = [
                    ParamSig::positional(elem.clone()),
                    ParamSig {
                        annotated: false,
                        name: String::new(),
                        state: crate::check::initializer::TypeState::decided(Type::I32),
                        initializer: None,
                        optional: false,
                        has_default: true,
                    },
                ];
                let mut args = vec![recv];
                args.extend(self.check_args(
                    RejectionSite::ArraySearchArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    name,
                ));
                if args.len() == 2 {
                    args.push(int_default(
                        if f == A::LastIndexOf {
                            ArrFn::END_SENTINEL
                        } else {
                            0
                        },
                        &pos,
                    ));
                }
                let ty = if f == A::Includes {
                    Type::Bool
                } else {
                    Type::I32
                };
                mk(args, ty, pos)
            }
            A::Join => {
                let (recv, elem) = if matches!(self.apparent_type(&elem), Type::StringAlias(_)) {
                    (
                        self.string_alias_elements(recv, elem, c.span, fx, &pos),
                        Type::Str,
                    )
                } else {
                    (recv, elem)
                };
                if !self.instance_restriction(
                    crate::check::opaque::InstanceRestriction::TemplateInterpolation,
                    &elem,
                ) && hir::ArrFmtKind::of(&elem).is_none()
                {
                    let elem_n = self.type_name(&elem);
                    self.reject_subset(
                        RejectionSite::ArrayJoinDomain,
                        format!(
                            "`{name}` formats elements by the Q14 interpolation rules; \
                             `{}` elements are not interpolatable (Q22)",
                            elem_n
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let params = [ParamSig {
                    annotated: false,
                    name: String::new(),
                    state: crate::check::initializer::TypeState::decided(Type::Str),
                    initializer: None,
                    optional: false,
                    has_default: true,
                }];
                let mut checked = self.check_args(
                    RejectionSite::ArrayJoinArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    name,
                );
                if checked.is_empty() {
                    checked.push(hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Str(",".to_string()),
                        ty: Type::Str,
                        pos: pos.clone(),
                    });
                }
                let mut args = vec![recv];
                args.extend(checked);
                mk(args, Type::Str, pos)
            }
            A::Slice => {
                let params = [
                    ParamSig {
                        annotated: false,
                        name: String::new(),
                        state: crate::check::initializer::TypeState::decided(Type::I32),
                        initializer: None,
                        optional: false,
                        has_default: true,
                    },
                    ParamSig {
                        annotated: false,
                        name: String::new(),
                        state: crate::check::initializer::TypeState::decided(Type::I32),
                        initializer: None,
                        optional: false,
                        has_default: true,
                    },
                ];
                let mut checked = self.check_args(
                    RejectionSite::ArraySliceArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    "slice",
                );
                if checked.is_empty() {
                    checked.push(int_default(0, &pos));
                }
                if checked.len() == 1 {
                    checked.push(int_default(ArrFn::END_SENTINEL, &pos));
                }
                let mut args = vec![recv];
                args.extend(checked);
                mk(args, arr_ty, pos)
            }
            A::Fill => {
                let params = [
                    ParamSig::positional(elem.clone()),
                    ParamSig {
                        annotated: false,
                        name: String::new(),
                        state: crate::check::initializer::TypeState::decided(Type::I32),
                        initializer: None,
                        optional: false,
                        has_default: true,
                    },
                    ParamSig {
                        annotated: false,
                        name: String::new(),
                        state: crate::check::initializer::TypeState::decided(Type::I32),
                        initializer: None,
                        optional: false,
                        has_default: true,
                    },
                ];
                let mut checked = self.check_args(
                    RejectionSite::ArrayFillArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    "fill",
                );
                if checked.len() == 1 {
                    checked.push(int_default(0, &pos));
                }
                if checked.len() == 2 {
                    checked.push(int_default(ArrFn::END_SENTINEL, &pos));
                }
                let mut args = vec![recv];
                args.extend(checked);
                mk(args, arr_ty, pos)
            }
            A::Reverse => {
                let args_checked = self.check_args(
                    RejectionSite::ArrayReverseArgumentCount,
                    &[],
                    &c.arguments,
                    fx,
                    &pos,
                    "reverse",
                );
                let mut args = vec![recv];
                args.extend(args_checked);
                mk(args, arr_ty, pos)
            }
            A::Concat => {
                let params = [ParamSig::positional(arr_ty.clone())];
                let mut args = vec![recv];
                args.extend(self.check_args(
                    RejectionSite::ArrayConcatCallArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    "concat",
                ));
                mk(args, arr_ty, pos)
            }
            A::Splice => {
                if c.arguments.len() > 2 {
                    self.reject_api_form(
                        "T[]",
                        "splice(start, deleteCount, ...items)",
                        "splice with inserted elements",
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                if c.arguments.is_empty() {
                    self.reject_subset(
                        RejectionSite::ArraySpliceRequiredArgument,
                        format!(
                            "`splice` expects 1 or 2 arguments (start, deleteCount), got {}",
                            c.arguments.len()
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let params = [
                    ParamSig::positional(Type::I32),
                    ParamSig {
                        annotated: false,
                        name: String::new(),
                        state: crate::check::initializer::TypeState::decided(Type::I32),
                        initializer: None,
                        optional: false,
                        has_default: true,
                    },
                ];
                let mut args = vec![recv];
                args.extend(self.check_args(
                    RejectionSite::ArraySpliceArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    "splice",
                ));
                if args.len() == 2 {
                    args.push(int_default(ArrFn::END_SENTINEL, &pos));
                }
                mk(args, arr_ty, pos)
            }
            A::Shift => {
                let mut args = vec![recv];
                args.extend(self.check_args(
                    RejectionSite::ArrayShiftArgumentCount,
                    &[],
                    &c.arguments,
                    fx,
                    &pos,
                    "shift",
                ));
                let decision = self.empty_removal(&elem);
                let ty = self.removal_result(elem, "shift");
                let mut call = mk(args, ty, pos);
                if let ExprKind::Call { empty_removal, .. } = &mut call.kind {
                    *empty_removal = decision;
                }
                call
            }
            A::Unshift => {
                if c.arguments.len() > 1 {
                    self.reject_api_form(
                        "T[]",
                        "unshift(value, ...values)",
                        "unshift with multiple elements",
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                if c.arguments.len() != 1 {
                    self.reject_subset(
                        RejectionSite::ArrayUnshiftEmpty,
                        format!(
                            "`unshift` expects 1 argument (value), got {}",
                            c.arguments.len()
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let params = [ParamSig::positional(elem)];
                let checked = self.check_args(
                    RejectionSite::ArrayUnshiftArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    "unshift",
                );
                let mut args = vec![recv];
                args.extend(checked);
                mk(args, Type::I32, pos)
            }
            A::CopyWithin => {
                if !(2..=3).contains(&c.arguments.len()) {
                    self.reject_subset(
                        RejectionSite::ArrayCopyWithinRequiredArgumentCount,
                        format!(
                            "`copyWithin` expects 2 or 3 arguments (target, start, end?), got {}",
                            c.arguments.len()
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let params = [
                    ParamSig::positional(Type::I32),
                    ParamSig::positional(Type::I32),
                    ParamSig {
                        annotated: false,
                        name: String::new(),
                        state: crate::check::initializer::TypeState::decided(Type::I32),
                        initializer: None,
                        optional: false,
                        has_default: true,
                    },
                ];
                let mut checked = self.check_args(
                    RejectionSite::ArrayCopyWithinArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    "copyWithin",
                );
                if checked.len() == 2 {
                    checked.push(int_default(ArrFn::END_SENTINEL, &pos));
                }
                let mut args = vec![recv];
                args.extend(checked);
                mk(args, arr_ty, pos)
            }
            A::Sort => {
                if self.apparent_type(&elem).absence() == Some(crate::types::Absence::Undefined) {
                    self.reject_with_example(RejectionSite::ArrayElementDomain,
                        "`sort` is rejected: JavaScript puts each `undefined` element last and does not call the comparator for it; use the `null` spelling, for example `(A | null)[]`",
                        pos.clone(), &crate::check::rejection::emission::SORT_UNDEFINED);
                    return self.err_expr(pos);
                }

                if c.arguments.is_empty() {
                    self.reject_api_form("T[]", "sort()", "sort()", pos.clone());
                    return self.err_expr(pos);
                }
                if c.arguments.len() != 1 {
                    self.reject_subset(
                        RejectionSite::ArraySortArgumentCount,
                        format!(
                            "`sort` expects 1 argument (the comparator), got {}",
                            c.arguments.len()
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let cb = self.check_arr_callback(
                    &c.arguments[0],
                    vec![elem.clone(), elem],
                    Some(Type::I32),
                    fx,
                    CallbackSpec::new(super::CallbackMethod::Array(A::Sort)),
                );
                mk(vec![recv, cb], arr_ty, pos)
            }
            A::Reduce | A::ReduceRight => {
                if c.arguments.len() < 2 {
                    let surface = if f == A::Reduce {
                        "reduce(callback)"
                    } else {
                        "reduceRight(callback)"
                    };
                    self.reject_api_form("T[]", surface, surface, pos.clone());
                    return self.err_expr(pos);
                }
                if c.arguments.len() != 2 {
                    self.reject_subset(
                        RejectionSite::ArrayReduceArgumentCount,
                        format!(
                            "`{}` expects 2 arguments (callback, init), got {}",
                            f.name(),
                            c.arguments.len()
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                if let ast::Argument::SpreadElement(spread) = &c.arguments[1] {
                    let p = self.pos(spread.span);
                    self.reject_subset(
                        RejectionSite::ArrayCallbackSpread,
                        "spread arguments require variadic parameters, which the language \
                         does not have",
                        p.clone(),
                    );
                    return self.err_expr(p);
                }
                // C4: the accumulator type `U` is the callback's when the
                // callback spells it (an annotated `acc` parameter, or a
                // function value's declared type) — that is `init`'s
                // natural contextual type, so a plain literal init does
                // not default to `i32` and poison `U`. Only an
                // un-annotated arrow leaves `U` to `init` itself.
                let (acc_ctx, checked_cb, resolved_acc) = self.reduce_acc_context(c, fx);
                let mut init = self.check_storage_initializer(
                    crate::check::argument_expression(&c.arguments[1]),
                    acc_ctx.as_ref(),
                    fx,
                );
                if matches!(self.apparent_type(&init.ty), Type::Error) {
                    return self.err_expr(pos);
                }
                let acc_ty = match &acc_ctx {
                    // The callback fixes `U`; a non-conforming init is
                    // reported against the init, not the callback.
                    Some(u) => {
                        self.require_expr_assignable(
                            &mut init,
                            u,
                            fx,
                            &format!("the `{}` init", f.name()),
                        );
                        u.clone()
                    }
                    None => init.ty.clone(),
                };
                if matches!(self.apparent_type(&acc_ty), Type::Error)
                    || self.reject_widened_reduce_result(f, c, &elem, &acc_ty)
                {
                    return self.err_expr(pos);
                }
                if !self.instance_restriction(
                    crate::check::opaque::InstanceRestriction::ArrayElementKind,
                    &acc_ty,
                ) && self.arr_elem_kind(&acc_ty).is_none()
                {
                    let acc_n = self.type_name(&acc_ty);
                    self.reject_subset(
                        RejectionSite::ArrayAccumulatorDomain,
                        format!(
                            "the `{}` accumulator crosses the runtime↔script \
                             boundary; `{}` is outside the supported kinds (Q22)",
                            f.name(),
                            acc_n
                        ),
                        init.pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let cb = match checked_cb {
                    // Already checked (a function value): validate its
                    // shape, never check it twice.
                    Some(v) => self.expect_callback_shape(
                        v,
                        (&[acc_ty.clone(), elem], Some(&acc_ty)),
                        callback_spec,
                        fx,
                    ),
                    None => self.check_arr_callback_with_resolved(
                        &c.arguments[0],
                        vec![acc_ty.clone(), elem],
                        Some(acc_ty.clone()),
                        fx,
                        callback_spec,
                        resolved_acc.as_ref(),
                    ),
                };
                mk(vec![recv, cb, init], acc_ty, pos)
            }
            A::ForEach
            | A::Map
            | A::FlatMap
            | A::Filter
            | A::Some
            | A::Every
            | A::FindIndex
            | A::Find
            | A::FindLast
            | A::FindLastIndex => {
                if c.arguments.len() != 1 {
                    self.reject_subset(
                        if c.arguments.len() == 2 {
                            RejectionSite::ArrayCallbackThisArgument
                        } else {
                            RejectionSite::ArrayCallbackArgumentCount
                        },
                        format!(
                            "`{}` expects 1 argument (the callback), got {}",
                            f.name(),
                            c.arguments.len()
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let explicit = match f {
                    A::Map | A::FlatMap => self.callback_result_argument(f, c),
                    _ => None,
                };
                if explicit
                    .as_ref()
                    .is_some_and(|ty| self.apparent_type(ty) == Type::Error)
                {
                    return self.err_expr(pos);
                }
                let ret_ctx = match f {
                    A::ForEach => Some(Type::Void),
                    // `U` comes from the callback, or from an explicit type
                    // argument (§229 rule 3).
                    A::Map | A::FlatMap => explicit,
                    _ => Some(Type::Bool),
                };
                if matches!(f, A::Map | A::FlatMap) && ret_ctx.is_none() {
                    self.lambda_result_hint = self.callback_result_context(f, c);
                }
                let cb = self.check_arr_callback(
                    &c.arguments[0],
                    vec![elem.clone()],
                    ret_ctx,
                    fx,
                    callback_spec,
                );
                self.lambda_result_hint = None;
                let ty = match f {
                    A::ForEach => Type::Void,
                    A::Filter => arr_ty,
                    A::Some | A::Every => Type::Bool,
                    A::FindIndex | A::FindLastIndex => Type::I32,
                    A::Find | A::FindLast
                        if self.apparent_type(&elem).absence()
                            == Some(crate::types::Absence::Undefined) =>
                    {
                        elem
                    }
                    A::Find | A::FindLast => Type::nullable_spelled(
                        elem,
                        crate::ambient::nullable_result("Array", f.name()),
                    ),
                    A::FlatMap => {
                        let u = match &self.apparent_type(&cb.ty) {
                            Type::Func(ft) => ft.ret.clone(),
                            _ => return self.err_expr(pos),
                        };
                        if !matches!(&self.apparent_type(&u), Type::Array(_)) {
                            self.arr_subset_rejection("flatMap", cb.pos.clone());
                            return self.err_expr(pos);
                        }
                        u
                    }
                    A::Map => {
                        let u = match &self.apparent_type(&cb.ty) {
                            Type::Func(ft) => ft.ret.clone(),
                            _ => Type::Error,
                        };
                        if matches!(&self.apparent_type(&u), Type::Error) {
                            return self.err_expr(pos);
                        }
                        if matches!(&self.apparent_type(&u), Type::Void) {
                            self.reject_subset(
                                RejectionSite::ArrayMapVoidCallback,
                                "the `map` callback must return a value",
                                cb.pos.clone(),
                            );
                            return self.err_expr(pos);
                        }
                        let u =
                            self.container_argument(ContainerSlot::ArrayElement, u, cb.pos.clone());
                        if !self.instance_restriction(
                            crate::check::opaque::InstanceRestriction::ArrayElementKind,
                            &u,
                        ) && self.apparent_type(&(u)) != Type::Error
                            // compiler.md §373 rule 1: the result of a
                            // callback that returns a handle is a handle array.
                            && !matches!(self.apparent_type(&u), Type::AsyncHandle(_))
                            && self.arr_elem_kind(&u).is_none()
                        {
                            let u_n = self.type_name(&u);
                            let diagnostic = crate::check::rejection::diagnostic(
                                if matches!(self.apparent_type(&u), Type::Func(_)) {
                                    RejectionSite::ArrayMapFunctionResult
                                } else {
                                    RejectionSite::ArrayMapResult
                                },
                                format!(
                                    "`map` produces a `{}`; `{}` is outside the \
                                     supported element kinds (Q22)",
                                    self.type_name(&Type::array(u.clone())),
                                    u_n
                                ),
                                cb.pos.clone(),
                            );
                            self.diags.push(diagnostic);
                            return self.err_expr(pos);
                        }
                        Type::array(u)
                    }
                    _ => Type::Error,
                };
                mk(vec![recv, cb], ty, pos)
            }
        }
    }
}
