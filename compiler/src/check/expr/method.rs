//! Checks the built-in instance methods on numbers, strings, arrays, maps, and sets.

use crate::check::rejection::RejectionSite;
use oxc_ast::ast;
use oxc_span::GetSpan;

use crate::check::{Checker, ContainerSlot, FnCtx, ParamSig};
use crate::diag::Pos;
use crate::hir::{self, ArrFn, Callee, ExprKind, MapFn, NumFn, SetFn, StrFn};
use crate::types::{HandleKind, Type};

use super::CallbackSpec;

pub(super) fn counted_method_message(ty: &Type, message: String) -> String {
    fn generator(ty: &crate::types::CountedType) -> bool {
        use crate::types::CountedType;
        match ty {
            CountedType::Generator => true,
            CountedType::Array(inner)
            | CountedType::FixedArray(inner, _)
            | CountedType::IterResult(inner) => generator(inner),
            _ => false,
        }
    }
    if ty.counted_type().as_ref().is_some_and(generator) {
        format!("{message}; a generator is a counted type (§176). Use `for (const value of values) {{ ... }}`.")
    } else {
        message
    }
}

impl<'p> Checker<'p> {
    /// A Q25/Q26 numeric receiver method. The accepted formatting
    /// methods operate on `f32`/`f64`; methods with a shared `f64`
    /// runtime entry widen an `f32` receiver exactly in HIR.
    pub(super) fn check_number_method(
        &mut self,
        recv: hir::Expr,
        name: &str,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        prop_pos: Pos,
    ) -> hir::Expr {
        if !matches!(
            name,
            "toFixed" | "toString" | "toExponential" | "toPrecision"
        ) {
            if name == "toLocaleString" {
                self.reject_api_form("f32 / f64", "toLocaleString", "toLocaleString", prop_pos);
                return self.err_expr(pos);
            }
            let type_name = self.type_name(&recv.ty);
            self.reject_subset(
                if super::is_object_member(name) {
                    RejectionSite::NumericObjectMethod
                } else {
                    RejectionSite::NumericUnknownMethod
                },
                format!("`{type_name}` has no method `{name}`"),
                prop_pos,
            );
            return self.err_expr(pos);
        }
        if !matches!(&self.apparent_type(&recv.ty), Type::F32 | Type::F64) {
            self.reject_api_form(
                "sized integers",
                "toFixed/toString/toExponential/toPrecision",
                name,
                prop_pos,
            );
            return self.err_expr(pos);
        }

        let (f, optional, arity_message) = match name {
            "toFixed" => (
                NumFn::ToFixed,
                true,
                "`toFixed` takes zero or one i32 digit count",
            ),
            "toString" => (
                if self.apparent_type(&(recv.ty)) == Type::F32 {
                    NumFn::ToStringF32
                } else {
                    NumFn::ToStringF64
                },
                false,
                "`toString` requires an explicit radix (2–36)",
            ),
            "toExponential" => (
                NumFn::ToExponential,
                true,
                "`toExponential` takes zero or one i32 digit count",
            ),
            "toPrecision" => (
                NumFn::ToPrecision,
                false,
                "`toPrecision` requires an explicit i32 digit count",
            ),
            _ => return self.err_expr(pos),
        };
        if let Some(spread) = c.arguments.iter().find_map(|argument| match argument {
            ast::Argument::SpreadElement(spread) => Some(spread.span),
            _ => None,
        }) {
            let spread_pos = self.pos(spread);
            self.reject_subset(
                RejectionSite::CallSpread,
                "spread arguments require variadic parameters, which the language does not have",
                spread_pos.clone(),
            );
            return self.err_expr(spread_pos);
        }
        let arity_ok = if optional {
            c.arguments.len() <= 1
        } else {
            c.arguments.len() == 1
        };
        if !arity_ok {
            let documented = match (name, c.arguments.len()) {
                ("toString", 0) => Some("toString()"),
                ("toPrecision", 0) => Some("toPrecision()"),
                _ => None,
            };
            if documented.is_some_and(|surface| {
                self.reject_api_form("f32 / f64", surface, surface, pos.clone())
            }) {
                return self.err_expr(pos);
            }
            self.reject_subset(
                RejectionSite::NumberMethodArgumentCount,
                format!(
                    "{arity_message}, got {} argument(s) (Q26)",
                    c.arguments.len()
                ),
                pos.clone(),
            );
            return self.err_expr(pos);
        }

        let params = [ParamSig {
            annotated: false,
            name: String::new(),
            state: crate::check::initializer::TypeState::decided(Type::I32),
            initializer: None,
            optional: false,
            has_default: optional,
        }];
        let mut checked = self.check_args(
            RejectionSite::NumericMethodCheckedArgumentCount,
            &params,
            &c.arguments,
            fx,
            &pos,
            name,
        );
        if optional && checked.is_empty() {
            checked.push(hir::Expr {
                pending_work: None,
                kind: ExprKind::Int(if f == NumFn::ToFixed { 0 } else { -1 }),
                ty: Type::I32,
                pos: pos.clone(),
            });
        }

        let recv_pos = recv.pos.clone();
        let recv = if self.apparent_type(&(recv.ty)) == Type::F32 && f != NumFn::ToStringF32 {
            hir::Expr {
                pending_work: None,
                kind: ExprKind::Cast(Box::new(recv)),
                ty: Type::F64,
                pos: recv_pos,
            }
        } else {
            recv
        };
        let mut args = Vec::with_capacity(2);
        args.push(recv);
        args.extend(checked);
        hir::Expr {
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                box_fill: false,
                callee: Callee::Num(f),
                args,
            },
            ty: Type::Str,
            pos,
        }
    }

    /// A `String` method intrinsic call on a string receiver
    /// (stdlib.md §8, Q21/Q27). Optional arguments are normalized here:
    /// starting positions default to `0`, ending positions and lengths
    /// use `i32::MAX` as the runtime's "to the end" sentinel, and `pad`
    /// defaults to `" "`. Every runtime symbol therefore has a fixed
    /// arity and both tiers lower the identical call (the Date.UTC
    /// technique, §3). The receiver becomes the call's first argument.
    pub(super) fn check_str_method(
        &mut self,
        recv: hir::Expr,
        (f, name): (StrFn, &str),
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let optional_slice = f == StrFn::Slice;
        let optional_zero_position =
            matches!(f, StrFn::IndexOf | StrFn::Includes | StrFn::StartsWith);
        let optional_end_position = matches!(
            f,
            StrFn::LastIndexOf | StrFn::EndsWith | StrFn::Substring | StrFn::Substr
        );
        let optional_pad = matches!(f, StrFn::PadStart | StrFn::PadEnd);
        let params: Vec<ParamSig> = f
            .params()
            .iter()
            .enumerate()
            .map(|(i, p)| ParamSig {
                annotated: false,
                name: String::new(),
                state: crate::check::initializer::TypeState::decided(match p {
                    hir::StrParam::Str => Type::Str,
                    hir::StrParam::I32 => Type::I32,
                }),
                initializer: None,
                optional: false,
                has_default: optional_slice
                    || (i == 1
                        && (optional_zero_position || optional_end_position || optional_pad)),
            })
            .collect();
        let mut args = self.check_args(
            if name == "concat" {
                RejectionSite::StringConcatArgumentCount
            } else {
                RejectionSite::FixedArrayAtArgumentCount
            },
            &params,
            &c.arguments,
            fx,
            &pos,
            name,
        );
        if optional_slice && args.is_empty() {
            args.push(hir::Expr {
                pending_work: None,
                kind: ExprKind::Int(0),
                ty: Type::I32,
                pos: pos.clone(),
            });
        }
        if args.len() + 1 == params.len() {
            if optional_slice || optional_end_position {
                args.push(hir::Expr {
                    pending_work: None,
                    kind: ExprKind::Int(i64::from(i32::MAX)),
                    ty: Type::I32,
                    pos: pos.clone(),
                });
            } else if optional_zero_position {
                args.push(hir::Expr {
                    pending_work: None,
                    kind: ExprKind::Int(0),
                    ty: Type::I32,
                    pos: pos.clone(),
                });
            } else if optional_pad {
                args.push(hir::Expr {
                    pending_work: None,
                    kind: ExprKind::Str(" ".to_string()),
                    ty: Type::Str,
                    pos: pos.clone(),
                });
            }
        }
        let ty = match f.ret() {
            hir::StrRet::I32 => Type::I32,
            hir::StrRet::Bool => Type::Bool,
            hir::StrRet::Str => Type::Str,
            hir::StrRet::StrArray => Type::array(Type::Str),
        };
        let mut all = Vec::with_capacity(1 + args.len());
        all.push(recv);
        all.extend(args);
        hir::Expr {
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                box_fill: false,
                callee: Callee::Str(f),
                args: all,
            },
            ty,
            pos,
        }
    }

    /// `normalize()` and `normalize("NFC")` (compiler.md §193 rule 3).
    /// Another argument form is the S014 `normalize` rejection, because
    /// NFC is the only normalization form that the runtime provides.
    pub(super) fn check_normalize(
        &mut self,
        recv: hir::Expr,
        c: &ast::CallExpression,
        pos: Pos,
        prop_pos: Pos,
    ) -> hir::Expr {
        let accepted = match c.arguments.as_slice() {
            [] => true,
            [argument] => {
                !matches!(argument, ast::Argument::SpreadElement(_))
                    && match crate::check::argument_expression(argument) {
                        ast::Expression::StringLiteral(form) => form.value == *"NFC",
                        // compiler.md §336 rule 2: a plain template is a literal form.
                        ast::Expression::TemplateLiteral(template)
                            if template.expressions.is_empty() =>
                        {
                            template
                                .quasis
                                .iter()
                                .map(|part| {
                                    part.value
                                        .cooked
                                        .as_ref()
                                        .unwrap_or(&part.value.raw)
                                        .as_ref()
                                })
                                .collect::<String>()
                                == "NFC"
                        }
                        _ => false,
                    }
            }
            _ => false,
        };
        if !accepted {
            if !self.str_subset_rejection("normalize", prop_pos.clone()) {
                self.str_surface_error("normalize", prop_pos);
            }
            return self.err_expr(pos);
        }
        hir::Expr {
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                box_fill: false,
                callee: Callee::Str(StrFn::Normalize),
                args: vec![recv],
            },
            ty: Type::Str,
            pos,
        }
    }

    /// Emits the Q21 rejection for a known out-of-subset `String`
    /// member, naming the member and pointing at the accepted spelling;
    /// returns `false` when `name` is not in the rejected set (the
    /// caller then falls back to the generic surface diagnostic).
    pub(super) fn str_subset_rejection(&mut self, name: &str, pos: Pos) -> bool {
        let Some(rejection) = crate::ambient::string_rejection(name) else {
            return false;
        };
        self.emit_api_rejection(rejection, name, pos);
        true
    }

    /// The generic out-of-surface diagnostic for a string member that is
    /// neither accepted nor in the named Q21 rejected set.
    pub(super) fn str_surface_error(&mut self, name: &str, pos: Pos) {
        self.reject_subset(
            if super::is_object_member(name) {
                RejectionSite::StringObjectMember
            } else {
                RejectionSite::StringUnknownMember
            },
            format!(
                "`{}` is outside the string surface (length, slice, `+` \
                 concatenation, `===`/`!==`, and the Q21 String methods)",
                name
            ),
            pos,
        );
    }

    /// The [`hir::ArrElemKind`] of an array element type under this
    /// program's class table (value classes excluded, stdlib.md §9).
    fn arr_elem_kind(&self, ty: &Type) -> Option<hir::ArrElemKind> {
        if self.apparent_type(ty).counted_type().is_some() {
            return None;
        }
        let classes = &self.classes;
        hir::ArrElemKind::of(ty, &|id| classes.get(id.0).is_some_and(|c| c.is_value))
    }

    /// Checks an accepted `Array` method call (stdlib.md §9, Q22):
    /// validates the arguments against the method's fixed shape,
    /// normalizes the optional ones (`join` separator, `slice`/`fill`
    /// range), types the callbacks under C5, and emits the
    /// [`Callee::Arr`] intrinsic with the receiver first.
    pub(super) fn check_array_method(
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
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                box_fill: false,
                callee: Callee::Arr(f),
                args,
            },
            ty,
            pos,
        };
        let int_default = |value: i64, pos: &Pos| hir::Expr {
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
            let mut diagnostic = crate::check::rejection::diagnostic(
                RejectionSite::ErasedAssignableEquality,
                format!("`{}` on `{name}` elements compares box references, like `===` on two `{name}` operands; use a loop with a null test and a field comparison", f.name()),
                pos.clone(),
            );
            {
                const EXAMPLE: crate::divergence::DivergenceEntry = crate::divergence::DivergenceEntry {
                    ts: "@ValueType class V { x: i32 = 1; }\nfunction f(xs: (V | null)[], v: V): boolean { return xs.includes(v); }",
                    subscript: "@ValueType class V { x: i32 = 1; }\nfunction f(xs: (V | null)[], v: V): boolean { for (const x of xs) { if (x !== null && x.x === v.x) return true; } return false; }",
                    why: "Equality searches compare box references, like === on two nullable value operands. Use a loop with a null test and a field comparison.",
                    collision: "C24; compiler.md §409 rule 4",
                };
                diagnostic.example = Some(&EXAMPLE);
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
            && matches!(self.apparent_type(&elem), Type::Nullable(_, _))
        {
            // §195.5 rule 3: the result needs both spellings.
            self.reject_api_form("(T | null)[]", f.name(), f.name(), pos.clone());
            return self.err_expr(pos);
        }
        if matches!(f, A::Find | A::FindLast) && !self.map_get_value_ok(&elem) {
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
                let ty = self.removal_result(elem, "shift");
                mk(args, ty, pos)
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
                let mut init = self.check_expr(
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

    /// The result of `pop()` or `shift()` on `T[]` (compiler.md §196.1):
    /// `T | undefined` for a non-nullable `T` in the `Map.get` set, else `T`.
    /// A counted `T` (§171) keeps `T`: a nullable counted owner has no
    /// release.
    pub(super) fn removal_result(&self, elem: Type, member: &str) -> Type {
        let shape = self.apparent_type(&elem);
        if matches!(shape, Type::Nullable(_, _))
            || shape.counted_type().is_some()
            || !self.map_get_value_ok(&elem)
        {
            return elem;
        }
        Type::nullable_spelled(elem, crate::ambient::nullable_result("Array", member))
    }

    /// Accepts values with the same nullable-pointer representation (compiler.md §123).
    fn map_get_value_ok(&self, value: &Type) -> bool {
        if self.instance_restriction(
            crate::check::opaque::InstanceRestriction::PartialValueLayout,
            value,
        ) {
            return true;
        }
        let shape = self.apparent_type(value);
        let reference = match &shape {
            Type::Nullable(inner, _) => inner.as_ref(),
            other => other,
        };
        matches!(
            self.apparent_type(reference)
                .handle_kind(&self.type_handle_classes),
            Some(
                HandleKind::ReferenceClass
                    | HandleKind::Map
                    | HandleKind::Set
                    | HandleKind::Func
                    | HandleKind::Array
                    | HandleKind::Str
            )
        )
    }

    /// Checks the Q27 static `Map.groupBy` intrinsic. Both generic
    /// arguments are inferred from the array and callback return, as for
    /// `Array.map`; the key result must be in the Q24 whitelist.
    pub(super) fn check_map_group_by(
        &mut self,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        if c.arguments.len() != 2 {
            self.reject_subset(
                RejectionSite::MapGroupByArgumentCount,
                format!(
                    "`Map.groupBy` expects an array and a callback, got {} argument(s)",
                    c.arguments.len()
                ),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        // §230 rule 3: `Map.groupBy<K, T>` reads both entries. `T[]` is the
        // context of the items, and `K` is the result of the callback.
        let explicit = self.type_arguments_of(c, 2).map(|entries| {
            (
                self.resolve_type_argument(&entries[0]),
                self.resolve_type_argument(&entries[1]),
            )
        });
        let items_type = explicit
            .as_ref()
            .map(|(_, element)| Type::array(element.clone()));
        let mut items = self.check_expr(
            crate::check::argument_expression(&c.arguments[0]),
            items_type.as_ref(),
            fx,
        );
        if let Some(expected) = &items_type {
            self.require_expr_assignable(&mut items, expected, fx, "the `Map.groupBy` items");
        }
        let elem = match &self.apparent_type(&items.ty) {
            Type::Array(elem) => (**elem).clone(),
            Type::Error => return self.err_expr(pos),
            other => {
                let actual = self.type_name(other);
                self.reject_subset(
                    RejectionSite::MapGroupByArraySource,
                    format!("`Map.groupBy` items must be a `T[]`, got `{actual}`"),
                    items.pos.clone(),
                );
                return self.err_expr(pos);
            }
        };
        if !self.instance_restriction(
            crate::check::opaque::InstanceRestriction::ArrayElementKind,
            &elem,
        ) && self.apparent_type(&elem).counted_type().is_some()
        {
            self.reject_subset(
                RejectionSite::ArrayElementDomain,
                counted_method_message(
                    &self.apparent_type(&elem),
                    "`Map.groupBy` cannot carry a counted element type (§171)".to_string(),
                ),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let callback = self.check_arr_callback(
            &c.arguments[1],
            vec![elem.clone()],
            explicit.map(|(key, _)| key),
            fx,
            CallbackSpec::new(super::CallbackMethod::MapGroupBy),
        );
        let key = match &self.apparent_type(&callback.ty) {
            Type::Func(ft) if ft.ret != Type::Void => ft.ret.clone(),
            Type::Func(_) => {
                self.reject_subset(
                    RejectionSite::MapGroupByVoidKey,
                    "`Map.groupBy` callback must return a key",
                    callback.pos.clone(),
                );
                return self.err_expr(pos);
            }
            Type::Error => return self.err_expr(pos),
            other => {
                let actual = self.type_name(other);
                self.reject_subset(
                    RejectionSite::MapGroupByNonFunctionCallback,
                    format!("`Map.groupBy` callback is not a function, got `{actual}`"),
                    callback.pos.clone(),
                );
                return self.err_expr(pos);
            }
        };
        let key = self.container_argument(ContainerSlot::MapKey, key, callback.pos.clone());
        if !self.instance_restriction(
            crate::check::opaque::InstanceRestriction::AssociativeKey,
            &key,
        ) && self.apparent_type(&(key)) != Type::Error
            && self.assoc_key_kind(&key).is_none()
        {
            let key_name = self.type_name(&key);
            self.reject_subset(
                RejectionSite::MapGroupByKey,
                format!(
                    "`Map.groupBy` callback returns `{key_name}`, which is not a \
                     §10.2 Map/Set key kind (Q24)"
                ),
                callback.pos.clone(),
            );
            return self.err_expr(pos);
        }
        hir::Expr {
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                box_fill: false,
                callee: Callee::Map(MapFn::GroupBy),
                args: vec![items, callback],
            },
            ty: Type::map(key, Type::array(elem)),
            pos,
        }
    }

    /// Checks the `Array` namespace (stdlib.md §9.11; compiler.md §105).
    pub(super) fn check_array_static_call(
        &mut self,
        name: &str,
        call: &ast::CallExpression,
        ctx: Option<&Type>,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        prop_pos: Pos,
    ) -> hir::Expr {
        match name {
            "from" => self.check_array_from(call, fx, pos, prop_pos),
            "isArray" => {
                self.reject_api_form("Array", "isArray(value)", "Array.isArray", prop_pos.clone());
                self.check_poisoned_arguments(&call.arguments, fx);
                self.err_expr(pos)
            }
            "of" => self.check_array_of(call, ctx, fx, pos, prop_pos),
            other => {
                self.reject_subset(
                    RejectionSite::ArrayStaticMember,
                    format!("`Array.{other}` is outside the accepted Array namespace (Q22)"),
                    prop_pos,
                );
                self.check_poisoned_arguments(&call.arguments, fx);
                self.err_expr(pos)
            }
        }
    }

    /// Checks `Array.from(source)` (compiler.md §105.2).
    ///
    /// The result is a fresh `T[]` over the traversal that array-literal
    /// spread uses (§105.2 rules 2, 3 and 4), so the source rules and the
    /// element rules are the ones stdlib.md §14.3 and §14.4 already own.
    fn check_array_from(
        &mut self,
        call: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        prop_pos: Pos,
    ) -> hir::Expr {
        // §105.2 rule 5: an explicit type argument supplies the element
        // type; with none the source is checked with no contextual type.
        let declared = match &call.type_arguments {
            Some(type_args) if type_args.params.len() == 1 => {
                let resolved = self.resolve_type(&type_args.params[0]);
                let argument_pos = self.pos(type_args.params[0].span());
                let resolved =
                    self.container_argument(ContainerSlot::ArrayElement, resolved, argument_pos);
                if self.apparent_type(&(resolved)) == Type::Error {
                    self.check_poisoned_arguments(&call.arguments, fx);
                    return self.err_expr(pos);
                }
                Some(resolved)
            }
            Some(_) => {
                self.reject_subset(
                    RejectionSite::ArrayFromTypeCount,
                    "`Array.from<T>` takes exactly one type argument",
                    prop_pos,
                );
                self.check_poisoned_arguments(&call.arguments, fx);
                return self.err_expr(pos);
            }
            None => None,
        };
        if let Some(spread) = call.arguments.iter().find_map(|argument| match argument {
            ast::Argument::SpreadElement(spread) => Some(spread.span),
            _ => None,
        }) {
            let spread_pos = self.pos(spread);
            self.reject_subset(
                RejectionSite::ArrayFromSpread,
                "spread arguments require variadic parameters, which the language does not have",
                spread_pos,
            );
            self.check_poisoned_arguments(&call.arguments, fx);
            return self.err_expr(pos);
        }
        // §105.2 rule 7: the mapper overload is rejected for the work it
        // needs. TypeScript spells it `from(source, mapfn, thisArg?)`,
        // so two arguments select it and three do too.
        if (2..=3).contains(&call.arguments.len()) {
            self.reject_api_form(
                "Array",
                "Array.from(source, mapFn)",
                "Array.from(source, mapFn)",
                prop_pos,
            );
            self.check_poisoned_arguments(&call.arguments, fx);
            return self.err_expr(pos);
        }
        let [argument] = &call.arguments[..] else {
            self.reject_subset(
                RejectionSite::ArrayFromArgumentCount,
                format!(
                    "`Array.from(source)` takes one source argument, got {}",
                    call.arguments.len()
                ),
                prop_pos,
            );
            self.check_poisoned_arguments(&call.arguments, fx);
            return self.err_expr(pos);
        };
        let context = declared.clone().map(Type::array);
        let source = self.check_expr(
            crate::check::argument_expression(argument),
            context.as_ref(),
            fx,
        );
        let selected = match &self.apparent_type(&source.ty) {
            Type::Error => None,
            // compiler.md §104.1: the source is rejected on its resolved
            // type, in this position as in the other two.
            Type::Map(..) => {
                self.reject_api_form(
                    "Array",
                    "Array.from(Map)",
                    "Array.from(map)",
                    source.pos.clone(),
                );
                None
            }
            Type::Generator(_) => {
                self.reject_api_form(
                    "Array",
                    "Array.from(Generator<T>)",
                    "Array.from(generator)",
                    source.pos.clone(),
                );
                None
            }
            other => match self.apparent_type(other).iteration_element() {
                Some((kind, element)) => Some((hir::SpreadKind::from(kind), element)),
                None => {
                    let actual = self.type_name(other);
                    self.reject_subset(
                        RejectionSite::ArrayFromSource,
                        format!(
                            "`Array.from(source)` accepts T[], FixedArray<T, N>, Set<T>, \
                             or string; got `{actual}`"
                        ),
                        source.pos.clone(),
                    );
                    None
                }
            },
        };
        let Some((spread, element)) = selected else {
            return self.err_expr(pos);
        };
        if let Some(declared) = &declared {
            self.require_assignable(
                &element,
                declared,
                source.pos.clone(),
                "the Array.from element",
            );
        }
        let element = declared.unwrap_or(element);
        let element = self.container_argument(ContainerSlot::ArrayElement, element, pos.clone());
        hir::Expr {
            pending_work: None,
            kind: ExprKind::ArraySpreadLit(vec![hir::ArrayLitElem {
                box_value: false,
                expr: source,
                spread: Some(spread),
            }]),
            ty: Type::array(element),
            pos,
        }
    }

    /// Checks a `Map<K, V>` intrinsic method (stdlib.md §10, Q24).
    pub(super) fn check_map_method(
        &mut self,
        recv: hir::Expr,
        key: Type,
        value: Type,
        name: &str,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        prop_pos: Pos,
    ) -> hir::Expr {
        let Some(operation) = crate::ambient::map_method(name) else {
            if let Some(rejection) = crate::ambient::map_rejection(name) {
                self.emit_api_rejection(rejection, name, prop_pos);
            } else {
                self.reject_subset(
                    if super::is_object_member(name) {
                        RejectionSite::MapObjectMethod
                    } else {
                        RejectionSite::MapUnknownMethod
                    },
                    format!("`Map` has no accepted method `{name}` (Q24)"),
                    prop_pos,
                );
            }
            return self.err_expr(pos);
        };
        use crate::ambient::MapMethod as M;
        let map_ty = Type::map(key.clone(), value.clone());
        let mk = |f: MapFn, args: Vec<hir::Expr>, ty: Type, pos: Pos| hir::Expr {
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                box_fill: false,
                callee: Callee::Map(f),
                args,
            },
            ty,
            pos,
        };
        match operation {
            M::Get => {
                if matches!(self.apparent_type(&value), Type::Nullable(_, _)) {
                    // §195.5 rule 3: the result needs both spellings.
                    self.reject_api_form("Map<K, V | null>", "get(key)", "get(key)", prop_pos);
                    return self.err_expr(pos);
                }
                // §217.1 rule 2a: the result is an alias with no holder count.
                if !self.map_get_value_ok(&value)
                    || self.apparent_type(&value).counted_type().is_some()
                {
                    let group = if self.apparent_type(&value).is_numeric()
                        || matches!(
                            &self.apparent_type(&value),
                            Type::Bool | Type::Enum(_) | Type::StringAlias(_)
                        ) {
                        "Map<K, scalar V>"
                    } else {
                        "Map<K, V with no shared nullable-pointer form>"
                    };
                    self.reject_api_form(group, "get(key)", "get(key)", prop_pos);
                    return self.err_expr(pos);
                }
                let params = [ParamSig::positional(key)];
                let mut args = vec![recv];
                args.extend(self.check_args(
                    RejectionSite::MapGetArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    "Map.get",
                ));
                let ty =
                    Type::nullable_spelled(value, crate::ambient::nullable_result("Map", "get"));
                mk(MapFn::Get, args, ty, pos)
            }
            M::GetOr => {
                let params = [
                    ParamSig::positional(key),
                    ParamSig::positional(value.clone()),
                ];
                let mut args = vec![recv];
                args.extend(self.check_args(
                    RejectionSite::MapGetOrArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    "Map.getOr",
                ));
                mk(MapFn::GetOr, args, value, pos)
            }
            M::Set => {
                let params = [ParamSig::positional(key), ParamSig::positional(value)];
                let checked = self.check_args(
                    RejectionSite::MapSetArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    "Map.set",
                );
                let mut args = vec![recv];
                args.extend(checked);
                mk(MapFn::Set, args, map_ty, pos)
            }
            M::Has | M::Delete => {
                let params = [ParamSig::positional(key)];
                let mut args = vec![recv];
                args.extend(self.check_args(
                    RejectionSite::MapHasArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    if operation == M::Has {
                        "Map.has"
                    } else {
                        "Map.delete"
                    },
                ));
                mk(operation.operation(), args, Type::Bool, pos)
            }
            M::Clear => {
                let checked = self.check_args(
                    RejectionSite::MapClearArgumentCount,
                    &[],
                    &c.arguments,
                    fx,
                    &pos,
                    "Map.clear",
                );
                let mut args = vec![recv];
                args.extend(checked);
                mk(MapFn::Clear, args, Type::Void, pos)
            }
            M::ForEach => {
                if c.arguments.len() != 1 {
                    self.reject_subset(
                        if c.arguments.len() == 2 {
                            RejectionSite::MapCallbackThisArgument
                        } else {
                            RejectionSite::MapCallbackArgumentCount
                        },
                        format!(
                            "`Map.forEach` expects exactly 1 callback, got {}",
                            c.arguments.len()
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                if self.apparent_type(&value).counted_type().is_some() {
                    self.reject_subset(
                        RejectionSite::MapCallbackCountedValue,
                        counted_method_message(
                            &self.apparent_type(&value),
                            "`Map.forEach` cannot carry a counted value type (§172)".to_string(),
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let callback = self.check_arr_callback(
                    &c.arguments[0],
                    vec![value, key],
                    Some(Type::Void),
                    fx,
                    CallbackSpec::new(super::CallbackMethod::MapForEach),
                );
                mk(MapFn::ForEach, vec![recv, callback], Type::Void, pos)
            }
        }
    }

    /// Checks a `Set<K>` intrinsic method (stdlib.md §10, Q24).
    pub(super) fn check_set_method(
        &mut self,
        recv: hir::Expr,
        key: Type,
        name: &str,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        prop_pos: Pos,
    ) -> hir::Expr {
        let Some(operation) = crate::ambient::set_method(name) else {
            if let Some(rejection) = crate::ambient::set_rejection(name) {
                self.emit_api_rejection(rejection, name, prop_pos);
            } else {
                self.reject_subset(
                    if super::is_object_member(name) {
                        RejectionSite::SetObjectMethod
                    } else {
                        RejectionSite::SetUnknownMethod
                    },
                    format!("`Set` has no accepted method `{name}` (Q24)"),
                    prop_pos,
                );
            }
            return self.err_expr(pos);
        };
        use crate::ambient::SetMethod as S;
        let set_ty = Type::set(key.clone());
        let mk = |f: SetFn, args: Vec<hir::Expr>, ty: Type, pos: Pos| hir::Expr {
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                box_fill: false,
                callee: Callee::Set(f),
                args,
            },
            ty,
            pos,
        };
        match operation {
            S::Add | S::Has | S::Delete => {
                let params = [ParamSig::positional(key)];
                let mut args = vec![recv];
                args.extend(self.check_args(
                    RejectionSite::SetAddOrHasArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    &format!("Set.{name}"),
                ));
                let ty = match operation {
                    S::Add => set_ty,
                    S::Has | S::Delete => Type::Bool,
                    _ => Type::Error,
                };
                mk(operation.operation(), args, ty, pos)
            }
            S::Clear => {
                let checked = self.check_args(
                    RejectionSite::SetClearArgumentCount,
                    &[],
                    &c.arguments,
                    fx,
                    &pos,
                    "Set.clear",
                );
                let mut args = vec![recv];
                args.extend(checked);
                mk(SetFn::Clear, args, Type::Void, pos)
            }
            S::ForEach => {
                if c.arguments.len() != 1 {
                    self.reject_subset(
                        if c.arguments.len() == 2 {
                            RejectionSite::SetCallbackThisArgument
                        } else {
                            RejectionSite::SetCallbackArgumentCount
                        },
                        format!(
                            "`Set.forEach` expects exactly 1 callback, got {}",
                            c.arguments.len()
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let callback = self.check_arr_callback(
                    &c.arguments[0],
                    vec![key],
                    Some(Type::Void),
                    fx,
                    CallbackSpec::new(super::CallbackMethod::SetForEach),
                );
                mk(SetFn::ForEach, vec![recv, callback], Type::Void, pos)
            }
            S::Union
            | S::Intersection
            | S::Difference
            | S::SymmetricDifference
            | S::IsSubsetOf
            | S::IsSupersetOf
            | S::IsDisjointFrom => {
                if c.arguments.len() != 1 {
                    self.reject_subset(
                        RejectionSite::SetBinaryRequiredArgumentCount,
                        format!(
                            "`Set.{name}` expects exactly 1 Set argument, got {}",
                            c.arguments.len()
                        ),
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                // The argument has no contextual type: its own type
                // selects the Set form or the rejection below.
                let other = match c.arguments.as_slice() {
                    [argument] if !matches!(argument, ast::Argument::SpreadElement(_)) => {
                        self.check_expr(crate::check::argument_expression(argument), None, fx)
                    }
                    _ => {
                        let _ = self.check_args(
                            RejectionSite::SetDeleteArgumentCount,
                            &[ParamSig::positional(Type::Error)],
                            &c.arguments,
                            fx,
                            &pos,
                            &format!("Set.{name}"),
                        );
                        return self.err_expr(pos);
                    }
                };
                match &self.apparent_type(&other.ty) {
                    Type::Set(other_key) => {
                        self.require_assignable(
                            other_key,
                            &key,
                            other.pos.clone(),
                            "the Set argument key",
                        );
                    }
                    Type::Error => return self.err_expr(pos),
                    _ => {
                        self.reject_api_form(
                            "Set<K>",
                            "algebra(non-Set)",
                            &format!("Set.{name} non-Set argument"),
                            other.pos.clone(),
                        );
                        return self.err_expr(pos);
                    }
                }
                let ty = if matches!(
                    operation,
                    S::IsSubsetOf | S::IsSupersetOf | S::IsDisjointFrom
                ) {
                    Type::Bool
                } else {
                    set_ty
                };
                mk(operation.operation(), vec![recv, other], ty, pos)
            }
        }
    }

    /// Checks one callback argument of an `Array`, `Map`, or `Set`
    /// operation. Q27 Array callbacks accept the base parameter list and
    /// the same list with one trailing `i32` index; the fixed Q24
    /// callbacks and `sort` accept exactly the supplied list. `ret` is
    /// `None` when the return type is inferred from the callback (`map`
    /// and `Map.groupBy`).
    fn check_arr_callback(
        &mut self,
        arg: &ast::Argument,
        params: Vec<Type>,
        ret: Option<Type>,
        fx: &mut FnCtx<'p>,
        spec: CallbackSpec<'_>,
    ) -> hir::Expr {
        self.check_arr_callback_with_resolved(arg, params, ret, fx, spec, None)
    }

    fn check_arr_callback_with_resolved(
        &mut self,
        arg: &ast::Argument,
        params: Vec<Type>,
        ret: Option<Type>,
        fx: &mut FnCtx<'p>,
        spec: CallbackSpec<'_>,
        resolved_first: Option<&Type>,
    ) -> hir::Expr {
        if let ast::Argument::SpreadElement(spread) = arg {
            let checked = self.check_args(
                RejectionSite::SetBinaryArgumentCount,
                &[ParamSig::positional(Type::Error)],
                std::slice::from_ref(arg),
                fx,
                &self.pos(crate::check::argument_expression(arg).span()),
                spec.method,
            );
            let p = self.pos(spread.span);
            debug_assert!(checked.is_empty());
            return self.err_expr(p);
        }
        let expr = crate::check::argument_expression(arg);
        if let ast::Expression::ArrowFunctionExpression(a) = expr {
            let spec = CallbackSpec {
                allow_index: spec.allow_index
                    || (spec.method == "Map.groupBy"
                        && (a.params.items.len() + usize::from(a.params.rest.is_some())) == 2
                        && a.params
                            .items
                            .get(1)
                            .is_some_and(|parameter| parameter.initializer.is_some())),
                ..spec
            };
            let a_pos = self.pos(a.span);
            let Some(expected) = self.callback_params_for_arity(
                &params,
                (
                    (a.params.items.len() + usize::from(a.params.rest.is_some())),
                    true,
                ),
                spec,
                a_pos.clone(),
            ) else {
                return self.err_expr(a_pos);
            };
            let checked = self.check_lambda_with(
                a,
                Some(&expected),
                (ret.as_ref(), super::entry::ContextKind::Contextual),
                resolved_first,
                fx,
                a_pos,
            );
            // An annotation may override the context; the resulting
            // function type must still match one accepted shape (the
            // return stays free when it is inferred).
            return self.expect_callback_shape(checked, (&params, ret.as_ref()), spec, fx);
        }
        // A function value (named reference or function-typed local).
        // A dual-arity Array callback has no single contextual function
        // type; named and local function values already carry their full
        // declared type and are validated below.
        let conditional = matches!(
            super::unparen_expr(expr),
            ast::Expression::ConditionalExpression(_)
        );
        let ctx_ty = (!conditional && !spec.allow_index && spec.method != "Map.groupBy")
            .then_some(ret.as_ref())
            .flatten()
            .map(|r| Type::func(params.clone(), r.clone()));
        // compiler.md §242 rule 1a: with an optional index, each leaf of a
        // conditional takes the place of its own arity.
        if conditional {
            self.callback_leaf_place = Some(crate::check::type_rules::CallbackLeaves {
                params: params.clone(),
                ret: ret.clone(),
                method: spec.method.to_string(),
                allow_index: spec.allow_index,
                runtime_arity: spec.runtime_arity,
                nested: false,
            });
        }
        let checked = self.check_expr(expr, ctx_ty.as_ref(), fx);
        self.callback_leaf_place = None;
        self.expect_callback_shape(checked, (&params, ret.as_ref()), spec, fx)
    }

    /// Emits the Q22 rejection for a known out-of-subset `Array`
    /// member, naming the member and pointing at the accepted spelling;
    /// returns `false` when `name` is not in the rejected set (the
    /// caller then falls back to the generic surface diagnostic).
    pub(super) fn arr_subset_rejection(&mut self, name: &str, pos: Pos) -> bool {
        let Some(rejection) = crate::ambient::array_rejection(name) else {
            return false;
        };
        self.emit_api_rejection(rejection, name, pos);
        true
    }

    /// The generic out-of-surface diagnostic for an array member that is
    /// neither accepted nor in the named Q22 rejected set.
    pub(super) fn arr_surface_error(&mut self, name: &str, pos: Pos) {
        self.reject_subset(
            if super::is_object_member(name) {
                RejectionSite::ArrayObjectMember
            } else {
                RejectionSite::ArrayUnknownMember
            },
            format!(
                "`{}` is outside the array surface (length, indexing, push, pop, \
                 and the Q22 Array methods)",
                name
            ),
            pos,
        );
    }
}
