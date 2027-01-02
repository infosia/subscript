//! Checks the receiver and the Math, Number, Date, RegExp, and Worker namespaces.

use crate::check::rejection::RejectionSite;
use oxc_ast::ast;
use oxc_span::GetSpan;

use crate::check::{static_member_symbol, Checker, FnCtx, ParamSig, ScopeItem};
use crate::diag::Pos;
use crate::hir::{self, Callee, DateFn, ExprKind, MathFn, NumFn, RegexFn, StrFn};
use crate::types::{ClassId, Type};

use super::regex_literal;

impl<'p> Checker<'p> {
    /// Checks a receiver expression and enforces C7: member access on a
    /// nullable value requires prior narrowing.
    pub(super) fn check_receiver(
        &mut self,
        obj: &ast::Expression,
        fx: &mut FnCtx<'p>,
    ) -> hir::Expr {
        self.check_receiver_of(obj, crate::check::staying::TypedUse::Member, fx)
    }

    /// [`Self::check_receiver`] with the kind of use of a local receiver
    /// (compiler.md §374 rule 17).
    pub(super) fn check_receiver_of(
        &mut self,
        obj: &ast::Expression,
        typed_use: crate::check::staying::TypedUse,
        fx: &mut FnCtx<'p>,
    ) -> hir::Expr {
        self.mark_typed_use(obj, typed_use);
        let mut checked = self.check_expr_with_header_receiver(obj, None, fx, true);
        self.clear_typed_use(obj);
        self.apply_narrowing(&mut checked, fx);
        if let Type::Nullable(_, _) = self.apparent_type(&checked.ty) {
            let name = self.type_name(&checked.ty);
            self.nullable_use_error(
                &checked,
                fx,
                (
                    RejectionSite::NullableMember,
                    RejectionSite::NullableMemberShared,
                ),
                if self.apparent_type(&checked.ty).absence()
                    == Some(crate::types::Absence::Undefined)
                {
                    format!("`{name}` may be undefined here; narrow with `!== undefined` first")
                } else {
                    format!("`{name}` may be null here; narrow with a null check first")
                },
                checked.pos.clone(),
            );
            checked.ty = Type::Error;
        }
        // compiler.md §335 rule 1: the method receiver keeps its substituted type.
        if matches!(checked.ty, Type::ConstrainedInstance(_)) {
            checked
        } else {
            self.apparent_expr(checked)
        }
    }

    /// Resolves `obj` in `obj.prop` when `obj` is a type name used as a
    /// namespace (enums, class statics, `Object.setPrototypeOf`, the
    /// ambient `Math` of stdlib.md §1). Returns `Some` when handled.
    /// `for_write` marks an assignment-target position.
    pub(super) fn check_namespace_member(
        &mut self,
        obj: &ast::Expression,
        prop: &str,
        prop_pos: Pos,
        fx: &mut FnCtx<'p>,
        for_write: bool,
    ) -> Option<hir::Expr> {
        let ast::Expression::Identifier(id) = obj else {
            return None;
        };
        let name = id.name.to_string();
        // A local scope owns the name against each type name.
        if fx.owns_local_name(&name) {
            return None;
        }
        // `Context.<member>` (Q6/Q7/Q34): function members are intercepted
        // in call position; the namespace and its members are not values.
        if name == "Context" && self.ambient_visible(&name, fx) {
            let detail = if prop == "suspend" {
                "`Context.suspend` may only appear as the direct call in `await Context.suspend()` (Q34)".to_string()
            } else if crate::ambient::context_fn(prop).is_some()
                || crate::ambient::context_bytes_fn(prop).is_some()
            {
                format!("`Context.{prop}` may only be called, not read as a value (Q6/Q7/Q34)")
            } else {
                format!("`Context.{prop}` is outside the accepted Context subset (Q6/Q7/Q34)")
            };
            self.reject_subset(RejectionSite::ContextMember, detail, prop_pos.clone());
            return Some(self.err_expr(prop_pos));
        }
        // `Math.<member>` (stdlib.md §1): the ambient namespace applies
        // only when no program declaration shadows the name. Function
        // members are intercepted by `check_method_call` before this
        // point; here a member is a constant fold, a rejected
        // un-called function, or an out-of-subset rejection.
        if name == "Math" && self.ambient_visible(&name, fx) {
            return Some(self.check_math_member(prop, prop_pos, for_write));
        }
        // `Number.<member>` (stdlib.md §11, Q25): predicate calls are
        // intercepted by `check_method_call`; here constants fold and
        // every other read/write receives the subset diagnostic.
        if name == "Number" && self.ambient_visible(&name, fx) {
            return Some(self.check_number_member(prop, prop_pos, for_write));
        }
        // `JSON.<member>` (stdlib.md §13, Q28): accepted functions are
        // intercepted in call position; namespace members are not values.
        if name == "JSON" && self.ambient_visible(&name, fx) {
            let detail = if matches!(prop, "stringify" | "parse") {
                format!("`JSON.{prop}` may only be called, not read as a value (Q28)")
            } else {
                format!("`JSON.{prop}` is outside the accepted JSON subset (Q28)")
            };
            self.reject_subset(RejectionSite::JsonMember, detail, prop_pos.clone());
            return Some(self.err_expr(prop_pos));
        }
        // `Date.<member>` (stdlib.md §3): the static function members
        // (`UTC`, `now`) are intercepted by `check_method_call` before
        // this point; here every member read is a rejection.
        if name == "Date" && self.ambient_visible(&name, fx) {
            return Some(self.check_date_member(prop, prop_pos, for_write));
        }
        // `Array.<member>` (compiler.md §105): the accepted `from` is
        // intercepted in call position, so a read here is a rejection.
        if name == "Array" && self.ambient_visible(&name, fx) {
            if matches!(prop, "from" | "isArray" | "of") {
                self.reject_subset(
                    RejectionSite::ArrayFromValue,
                    format!("`Array.{prop}` may only be called, not read as a value (Q22)"),
                    prop_pos.clone(),
                );
            } else {
                self.reject_subset(
                    RejectionSite::ArrayMember,
                    format!("`Array.{prop}` is outside the accepted Array namespace (Q22)"),
                    prop_pos.clone(),
                );
            }
            return Some(self.err_expr(prop_pos));
        }
        if (name == "Map" || name == "Set") && self.ambient_visible(&name, fx) {
            if name == "Map" && prop == "groupBy" {
                self.reject_subset(
                    RejectionSite::MapGroupByValue,
                    "`Map.groupBy` may only be called, not read as a value (Q27)",
                    prop_pos.clone(),
                );
                return Some(self.err_expr(prop_pos));
            }
            self.reject_subset(
                RejectionSite::MapSetMember,
                format!(
                    "`{name}.{prop}` is outside the accepted Map/Set subset; \
                     iterator-based APIs are rejected (Q24)"
                ),
                prop_pos.clone(),
            );
            return Some(self.err_expr(prop_pos));
        }
        let receiver_pos = self.pos(id.span);
        match self.scope_item(&name, &receiver_pos, fx) {
            Some(ScopeItem::Poisoned | ScopeItem::Namespace { .. } | ScopeItem::Interface(_)) => {
                Some(self.err_expr(prop_pos))
            }
            Some(ScopeItem::Class(id)) => {
                if self.reject_member_access(id, prop, true, for_write, fx, prop_pos.clone()) {
                    return Some(self.err_expr(prop_pos));
                }
                if prop == "prototype" {
                    self.reject_subset(
                        RejectionSite::NamespaceClassPrototypeRead,
                        "no prototype mutation",
                        prop_pos.clone(),
                    );
                    return Some(self.err_expr(prop_pos));
                }
                let class_name = self.classes[id.0].name.clone();
                if let Some(signature) = self.class_sigs[id.0].static_fields.get(prop).cloned() {
                    if self.diagnosed_class_accesses.contains(&receiver_pos) {
                        self.diagnosed_class_accesses.push(prop_pos.clone());
                    }
                    let symbol = static_member_symbol(id, &class_name, prop);
                    if for_write && !signature.mutable {
                        self.reject_subset(
                            RejectionSite::NamespaceConstFieldWrite,
                            format!("cannot rebind `const` binding `{class_name}.{prop}`"),
                            prop_pos.clone(),
                        );
                    }
                    let mut field = hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        // compiler.md §322 rule 1: only mutable static fields are shared.
                        kind: ExprKind::Global(
                            hir::Symbol::from_full_text(symbol.clone()),
                            signature.mutable,
                        ),
                        ty: self.decide_global(&symbol, prop_pos.clone()),
                        pos: prop_pos,
                    };
                    if !for_write {
                        self.apply_narrowing(&mut field, fx);
                    }
                    return Some(field);
                }
                if self.class_sigs[id.0].has_static_accessor(prop) {
                    let signature = self.class_sigs[id.0].static_methods.get(prop).cloned();
                    let Some(signature) = signature else {
                        self.reject_subset(
                            RejectionSite::ReadStaticSetterOnlyAccessor,
                            format!("static read accessor `{class_name}.{prop}` is missing"),
                            prop_pos.clone(),
                        );
                        return Some(self.err_expr(prop_pos));
                    };
                    return Some(hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Call {
                            reference_writes: Vec::new(),
                            empty_removal: crate::hir::EmptyRemoval::Trap,
                            box_fill: false,
                            callee: Callee::Func(hir::Symbol::from_full_text(
                                static_member_symbol(id, &class_name, prop),
                            )),
                            args: Vec::new(),
                        },
                        ty: signature.ret,
                        pos: prop_pos,
                    });
                }
                if for_write
                    && (self.class_sigs[id.0].static_methods.contains_key(prop)
                        || self.class_sigs[id.0].has_generic_method(prop, true))
                {
                    // compiler.md §209.1 rules 2 and 3: the target names the static method.
                    self.reject_subset(
                        super::method_write_site(prop, true, fx.arithmetic_write),
                        format!(
                            "static method `{class_name}.{prop}` cannot be assigned: a method is a function, not a field"
                        ),
                        prop_pos.clone(),
                    );
                    return Some(self.err_expr(prop_pos));
                }
                if let Some(signature) = self.class_sigs[id.0].static_methods.get(prop) {
                    // compiler.md §207.1 rule 1: a static generator method
                    // keeps its own text.
                    if signature.is_generator {
                        self.reject_subset(
                            RejectionSite::StaticMethodValue,
                            format!("static method `{class_name}.{prop}` may only be called"),
                            prop_pos.clone(),
                        );
                        return Some(self.err_expr(prop_pos));
                    }
                    let symbol = static_member_symbol(id, &class_name, prop);
                    return Some(self.module_function_value(symbol, false, prop_pos));
                }
                self.reject_subset(
                    if super::is_function_member(prop) {
                        RejectionSite::ClassRuntimeMember
                    } else {
                        RejectionSite::ClassStaticMemberMissing
                    },
                    format!("class `{class_name}` has no static member `{prop}`"),
                    prop_pos.clone(),
                );
                Some(self.err_expr(prop_pos))
            }
            Some(ScopeItem::GenericClass(_)) => {
                if prop == "prototype" {
                    self.reject_subset(
                        RejectionSite::NamespacePrototypeRead,
                        "no prototype mutation",
                        prop_pos.clone(),
                    );
                } else {
                    self.reject_subset(
                        if super::is_function_member(prop) {
                            RejectionSite::GenericClassRuntimeMember
                        } else {
                            RejectionSite::GenericClassStaticMemberMissing
                        },
                        format!("generic class `{name}` has no static member `{prop}`"),
                        prop_pos.clone(),
                    );
                }
                Some(self.err_expr(prop_pos))
            }
            Some(ScopeItem::Enum(id)) => {
                let member = self.enums[id.0]
                    .members
                    .iter()
                    .find(|(n, _)| n == prop)
                    .cloned();
                match member {
                    Some((member, value)) => Some(hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::EnumMember { id, member, value },
                        ty: Type::Enum(id),
                        pos: prop_pos,
                    }),
                    None => {
                        self.reject_subset(
                            if matches!(
                                prop,
                                "toString"
                                    | "toLocaleString"
                                    | "valueOf"
                                    | "hasOwnProperty"
                                    | "isPrototypeOf"
                                    | "propertyIsEnumerable"
                            ) {
                                RejectionSite::EnumObjectMember
                            } else {
                                RejectionSite::EnumStaticMemberMissing
                            },
                            format!("enum `{}` has no member `{}`", name, prop),
                            prop_pos.clone(),
                        );
                        Some(self.err_expr(prop_pos))
                    }
                }
            }
            Some(ScopeItem::TypeAlias(_) | ScopeItem::SourceAlias(_)) => {
                self.reject_subset(
                    RejectionSite::MirrorAliasStaticValue,
                    format!("type alias `{name}` used as a value"),
                    prop_pos.clone(),
                );
                Some(self.err_expr(prop_pos))
            }
            Some(ScopeItem::StringAlias(_)) => {
                self.reject_subset(
                    RejectionSite::LiteralAliasStaticValue,
                    format!("string-literal union alias `{name}` has no static values"),
                    prop_pos.clone(),
                );
                Some(self.err_expr(prop_pos))
            }
            Some(ScopeItem::Global(_))
            | Some(ScopeItem::Func(_))
            | Some(ScopeItem::GenericFunc(_))
            | Some(
                ScopeItem::Foreign(_) | ScopeItem::StandardFile(_) | ScopeItem::StandardText(_),
            ) => None,
            None => {
                if name == "Object" {
                    if prop == "setPrototypeOf" {
                        self.reject_subset(
                            RejectionSite::GlobalPrototypeRead,
                            "no prototype mutation",
                            prop_pos.clone(),
                        );
                        return Some(self.err_expr(prop_pos));
                    }
                    if prop == "groupBy" {
                        self.reject_api_form(
                            "Object",
                            "groupBy",
                            "Object.groupBy",
                            prop_pos.clone(),
                        );
                        return Some(self.err_expr(prop_pos));
                    }
                }
                None
            }
        }
    }

    /// True when `obj` is the ambient `Math` namespace (stdlib.md §1):
    /// the identifier `Math` with no local binding and no program
    /// declaration shadowing it.
    pub(super) fn is_math_namespace(&self, obj: &ast::Expression, fx: &FnCtx<'p>) -> bool {
        self.ambient_namespace(obj, fx) == Some("Math")
    }

    /// True when `obj` is the ambient `Context` namespace (Q6/Q7):
    /// the identifier `Context` with no local binding and no program
    /// declaration shadowing it.
    pub(super) fn is_context_namespace(&self, obj: &ast::Expression, fx: &FnCtx<'p>) -> bool {
        self.ambient_namespace(obj, fx) == Some("Context")
    }

    /// A `Math` member outside a call position (stdlib.md §1): a
    /// constant folds to its `f64` literal; anything else is rejected
    /// with the Q19 subset code.
    fn check_math_member(&mut self, prop: &str, prop_pos: Pos, for_write: bool) -> hir::Expr {
        if for_write {
            self.reject_subset(
                RejectionSite::MathMemberWrite,
                format!("`Math.{}` is read-only (Q19)", prop),
                prop_pos.clone(),
            );
            return self.err_expr(prop_pos);
        }
        if let Some(value) = crate::ambient::math_const(prop) {
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Float(value),
                ty: Type::F64,
                pos: prop_pos,
            };
        }
        if crate::ambient::math_fn(prop).is_some() {
            self.reject_subset(
                RejectionSite::MathMethodValue,
                format!("`Math.{}` may only be called, not read as a value", prop),
                prop_pos.clone(),
            );
            return self.err_expr(prop_pos);
        }
        self.reject_subset(
            RejectionSite::MathMember,
            format!("`Math.{}` is outside the accepted Math subset (Q19)", prop),
            prop_pos.clone(),
        );
        self.err_expr(prop_pos)
    }

    /// A `Math.<fn>(…)` intrinsic call (stdlib.md §1): exact arity, except
    /// that `max` and `min` fold any argument count (compiler.md §201.1
    /// rule 2) and `hypot` beyond two arguments is rejected (rule 6). The
    /// binary32 bit-access members use their sized signatures from
    /// stdlib.md §17.1.
    pub(super) fn check_math_call(
        &mut self,
        f: MathFn,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        if let Some(folded) = self.check_math_fold(f, c, fx, &pos) {
            return folded;
        }
        let arity = f.arity();
        if c.arguments.len() != arity {
            if f == MathFn::Hypot
                && c.arguments.len() > 2
                && self.reject_api_form(
                    "Math",
                    "hypot with more than two arguments",
                    f.name(),
                    pos.clone(),
                )
            {
                return self.err_expr(pos);
            }
            let argument_type = match f {
                MathFn::Clz32 | MathFn::F32FromBits => "u32",
                MathFn::Imul => "i32",
                _ => "f64",
            };
            self.reject_subset(
                RejectionSite::MathCallCount,
                format!(
                    "`Math.{}` takes exactly {} {} argument(s), got {} \
                     (Q19: the lib's variadic forms are out of subset)",
                    f.name(),
                    arity,
                    argument_type,
                    c.arguments.len()
                ),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let param_ty = match f {
            MathFn::Clz32 | MathFn::F32FromBits => Type::U32,
            MathFn::Imul => Type::I32,
            _ => Type::F64,
        };
        let params: Vec<ParamSig> = (0..arity)
            .map(|_| ParamSig::positional(param_ty.clone()))
            .collect();
        let args = self.check_args(
            RejectionSite::MathMethodArgumentCount,
            &params,
            &c.arguments,
            fx,
            &pos,
            &format!("Math.{}", f.name()),
        );
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: Callee::Math(f),
                args,
            },
            ty: match f {
                MathFn::Clz32 | MathFn::Imul => Type::I32,
                MathFn::F32ToBits => Type::U32,
                _ => Type::F64,
            },
            pos,
        }
    }

    /// True when `obj` is the unshadowed ambient `Number` namespace.
    pub(super) fn is_number_namespace(&self, obj: &ast::Expression, fx: &FnCtx<'p>) -> bool {
        self.ambient_namespace(obj, fx) == Some("Number")
    }

    /// A `Number` namespace member outside a call position: constants
    /// fold to f64 literals; statics are call-only; all other members
    /// are rejected under Q25/Q27.
    fn check_number_member(&mut self, prop: &str, prop_pos: Pos, for_write: bool) -> hir::Expr {
        if for_write {
            self.reject_subset(
                RejectionSite::NumberMemberWrite,
                format!("`Number.{prop}` is read-only (Q25)"),
                prop_pos.clone(),
            );
            return self.err_expr(prop_pos);
        }
        if let Some(value) = crate::ambient::number_const(prop) {
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Float(value),
                ty: Type::F64,
                pos: prop_pos,
            };
        }
        if crate::ambient::number_static(prop).is_some() {
            self.reject_subset(
                RejectionSite::NumberStaticValue,
                format!("`Number.{prop}` may only be called, not read as a value (Q25)"),
                prop_pos.clone(),
            );
            return self.err_expr(prop_pos);
        }
        self.reject_subset(
            RejectionSite::NumberMember,
            format!("`Number.{prop}` is outside the accepted Number subset (Q25)"),
            prop_pos.clone(),
        );
        self.err_expr(prop_pos)
    }

    /// A `Number.is*` predicate call: exactly one `f64`, returning
    /// boolean through the shared Q25 runtime.
    pub(super) fn check_number_predicate_call(
        &mut self,
        f: NumFn,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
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
        if c.arguments.len() != 1 {
            self.reject_subset(
                RejectionSite::NumberPredicateCount,
                format!(
                    "`Number.{}` takes exactly 1 f64 argument, got {} (Q25)",
                    f.name(),
                    c.arguments.len()
                ),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let args = self.check_args(
            RejectionSite::NumberPredicateArgumentCount,
            &[ParamSig::positional(Type::F64)],
            &c.arguments,
            fx,
            &pos,
            &format!("Number.{}", f.name()),
        );
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: Callee::Num(f),
                args,
            },
            ty: Type::Bool,
            pos,
        }
    }

    /// Global or `Number`-namespace `parseInt` / `parseFloat` calls.
    /// Both spellings lower to the same [`NumFn`] identity and runtime
    /// symbol. Their arity is part of Q25/Q27: in particular,
    /// parseInt's radix is required.
    pub(super) fn check_number_global_call(
        &mut self,
        f: NumFn,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        call_name: &str,
    ) -> hir::Expr {
        let params: Vec<ParamSig> = match f {
            NumFn::ParseInt => vec![
                ParamSig::positional(Type::Str),
                ParamSig::positional(Type::I32),
            ],
            NumFn::ParseFloat => vec![ParamSig::positional(Type::Str)],
            _ => {
                self.reject_subset(
                    RejectionSite::NumberParserIdentityMismatch,
                    "internal Q25 parser identity mismatch",
                    pos.clone(),
                );
                return self.err_expr(pos);
            }
        };
        if c.arguments.len() != params.len() {
            if f == NumFn::ParseInt && c.arguments.len() == 1 && call_name == "parseInt" {
                self.reject_api_form("global", "parseInt(value)", "parseInt(value)", pos.clone());
            } else {
                self.reject_subset(
                    RejectionSite::NumberGlobalCount,
                    format!(
                        "`{}` takes exactly {} argument(s), got {} (Q25)",
                        call_name,
                        params.len(),
                        c.arguments.len()
                    ),
                    pos.clone(),
                );
            }
            return self.err_expr(pos);
        }
        let args = self.check_args(
            RejectionSite::GlobalNumberArgumentCount,
            &params,
            &c.arguments,
            fx,
            &pos,
            call_name,
        );
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: Callee::Num(f),
                args,
            },
            ty: Type::F64,
            pos,
        }
    }

    /// True when the name `Date` still resolves to the ambient
    /// namespace/constructor (stdlib.md §3): no function-local binding
    /// and no program declaration shadows it (same rule as `Math`).
    /// Consulted by both member access and `new Date(…)` so shadowing
    /// behaves identically in every position.
    pub(super) fn date_is_ambient(&self, fx: &FnCtx<'p>) -> bool {
        self.ambient_visible("Date", fx)
    }

    /// True when `Map` / `Set` resolves to the ambient generic reference
    /// class rather than a local or program declaration.
    pub(super) fn assoc_is_ambient(&self, name: &str, fx: &FnCtx<'p>) -> bool {
        self.ambient_visible(name, fx)
    }

    /// True when `RegExp` resolves to the ambient constructor rather
    /// than a local or program declaration.
    pub(super) fn regexp_is_ambient(&self, fx: &FnCtx<'p>) -> bool {
        self.ambient_visible("RegExp", fx)
    }

    /// True when `Worker` resolves to Q35's ambient static namespace rather
    /// than a local or program declaration.
    pub(super) fn worker_is_ambient(&self, fx: &FnCtx<'p>) -> bool {
        self.ambient_visible("Worker", fx)
    }

    /// Returns the innermost non-transferable field in one Q35 message
    /// payload. Value classes and FixedArray elements are descended
    /// recursively; a reference-class field is itself the offending leaf.
    fn non_transferable_message_field(
        &mut self,
        ty: &Type,
        path: &str,
        pos: &Pos,
        string_slot_allowed: bool,
        visiting: &mut std::collections::HashSet<ClassId>,
    ) -> Option<(Pos, String, Type)> {
        if self.plain_value_leaf(ty) {
            return None;
        }
        match &self.apparent_type(ty) {
            Type::Str if string_slot_allowed => None,
            Type::FixedArray(element, _)
                if string_slot_allowed && self.apparent_type(element) == Type::Str =>
            {
                None
            }
            Type::FixedArray(element, _) => {
                self.non_transferable_message_field(element, path, pos, false, visiting)
            }
            Type::Class(id) if self.classes.get(id.0).is_some_and(|class| class.is_value) => {
                if !visiting.insert(*id) {
                    return None;
                }
                let fields = crate::check::initializer::field_inputs(&self.classes[id.0].fields);
                let result = fields.iter().find_map(|field| {
                    let nested = format!("{path}.{}", field.name);
                    let field_ty = self.field_type(*id, field);
                    self.non_transferable_message_field(
                        &field_ty, &nested, &field.pos, false, visiting,
                    )
                });
                visiting.remove(id);
                result
            }
            other => Some((pos.clone(), path.to_string(), other.clone())),
        }
    }

    pub(super) fn validate_message_class(&mut self, id: ClassId) -> bool {
        let class_name = self.classes[id.0].name.clone();
        let class_fields = crate::check::initializer::field_inputs(&self.classes[id.0].fields);
        for field in &class_fields {
            let path = format!("{}.{}", class_name, field.name);
            if let Some((pos, path, ty)) = {
                let field_ty = self.field_type(id, field);
                self.non_transferable_message_field(
                    &field_ty,
                    &path,
                    &field.pos,
                    true,
                    &mut std::collections::HashSet::new(),
                )
            } {
                let type_name = self.type_name(&ty);
                self.reject_subset(RejectionSite::WorkerMessageNotTransferable, format!(
                        "message class `{}` is not transferable: innermost field `{path}` has non-transferable type `{type_name}`",
                        class_name
                    ), pos);
                return false;
            }
        }
        true
    }

    pub(super) fn check_worker_spawn(
        &mut self,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        if c.arguments.len() != 1
            || c.arguments
                .first()
                .is_some_and(|argument| matches!(argument, ast::Argument::SpreadElement(_)))
        {
            self.reject_subset(
                if c.arguments.len() == 1
                    && matches!(&c.arguments[0], ast::Argument::SpreadElement(_))
                {
                    RejectionSite::WorkerSpawnSpread
                } else {
                    RejectionSite::WorkerSpawnArgumentCount
                },
                format!(
                    "`Worker.spawn` expects one entry, a module-level function or an arrow with no capture, got {} argument(s)",
                    c.arguments.len()
                ),
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let argument = crate::check::argument_expression(&c.arguments[0]);
        let mut entry_expr: &ast::Expression = argument;
        while let ast::Expression::ParenthesizedExpression(paren) = entry_expr {
            entry_expr = &paren.expression;
        }
        if let ast::Expression::ArrowFunctionExpression(arrow) = entry_expr {
            return self.check_worker_arrow(c, arrow, fx, pos);
        }
        let ast::Expression::Identifier(ident) = entry_expr else {
            self.reject_subset(
                RejectionSite::WorkerEntryNotNamedFunction,
                "`Worker.spawn` entry must be a module-level function or an arrow with no capture",
                self.pos(argument.span()),
            );
            return self.err_expr(pos);
        };
        if fx.owns_local_name(ident.name.as_ref()) {
            let ident_pos = self.pos(ident.span);
            if self
                .lookup_local(ident.name.as_ref(), &ident_pos, fx)
                .is_some_and(|local| matches!(self.apparent_type(&local.ty), Type::Error))
            {
                return self.err_expr(pos);
            }
            self.reject_subset(RejectionSite::WorkerEntryLocalValue, "`Worker.spawn` entry must name a module-level function directly, not a local function value", self.pos(ident.span));
            return self.err_expr(pos);
        }
        let entry_pos = self.pos(ident.span);
        let item = self.scope_item(ident.name.as_ref(), &entry_pos, fx);
        if matches!(item, Some(ScopeItem::Poisoned)) {
            self.check_poisoned_arguments(&c.arguments, fx);
            return self.err_expr(pos);
        }
        let Some(ScopeItem::Func(function)) = item else {
            self.reject_subset(
                RejectionSite::WorkerEntryGeneric,
                "`Worker.spawn` entry must name a non-generic module-level function directly",
                self.pos(ident.span),
            );
            return self.err_expr(pos);
        };
        let Some(sig) = self.fn_sigs.get(&function).cloned() else {
            return self.err_expr(pos);
        };
        if sig.is_async {
            self.reject_subset(
                RejectionSite::WorkerEntryAsync,
                "`Worker.spawn` entry must be synchronous; async worker entries are rejected",
                self.pos(ident.span),
            );
            return self.err_expr(pos);
        }
        let shape_message = super::worker_arrow::WORKER_ENTRY_SHAPE_MESSAGE;
        let rejected_shape = if sig.params.len() > 2
            && sig.params[2..]
                .iter()
                .any(|parameter| !parameter.has_default)
        {
            Some(RejectionSite::WorkerEntryParameterCount)
        } else if sig.is_generator {
            Some(RejectionSite::WorkerEntryGenerator)
        } else if sig.params.len() < 2 && sig.params.iter().any(|parameter| parameter.has_default) {
            Some(RejectionSite::WorkerEntryDefaultPrefix)
        } else if self.apparent_type(&sig.ret).holds_async_handle() {
            Some(RejectionSite::WorkerEntryAsyncResult)
        } else {
            None
        };
        // compiler.md §406 rule 8: the C ABI has no omitted argument.
        if let Some(optional) = sig.params.iter().find(|parameter| parameter.optional) {
            self.reject_subset(
                RejectionSite::OptionalWorkerEntryParameter,
                crate::check::optional_parameter::worker_entry_message(
                    ident.name.as_str(),
                    &optional.name,
                ),
                self.pos(ident.span),
            );
            return self.err_expr(pos);
        }
        // compiler.md §407 rule 8: a Worker entry crosses the C boundary.
        let nullable_alias = sig.params.iter().find_map(|parameter| {
            crate::check::nullable_alias::boundary_type(parameter.ty())
                .map(|nullable| (parameter.name.clone(), self.type_name(nullable)))
        });
        if let Some((parameter, name)) = nullable_alias {
            let declaration = format!(
                "the parameter `{parameter}` of the `Worker.spawn` entry `{}`",
                ident.name.as_str()
            );
            self.reject_subset(
                RejectionSite::NullableNonReference,
                crate::check::nullable_alias::boundary_message(&name, &declaration),
                self.pos(ident.span),
            );
            return self.err_expr(pos);
        }
        if let Some(site) = rejected_shape {
            self.reject_subset(site, shape_message, self.pos(ident.span));
            return self.err_expr(pos);
        }
        // compiler.md §339 rule 6: explicit message arguments supply omitted endpoints.
        let Some(explicit) = self.worker_type_arguments(c, &pos) else {
            return self.err_expr(pos);
        };
        let inferred_input = sig
            .params
            .first()
            .and_then(|p| match self.apparent_type(p.ty()) {
                Type::Inbox(input) => Some(*input),
                _ => None,
            });
        let inferred_output = sig
            .params
            .get(1)
            .and_then(|p| match self.apparent_type(p.ty()) {
                Type::Outbox(output) => Some(*output),
                _ => None,
            });
        let (input, output) = if let Some(explicit) = explicit {
            explicit
        } else if let (Some(input), Some(output)) =
            (inferred_input.clone(), inferred_output.clone())
        {
            (input, output)
        } else {
            self.reject_subset(
                RejectionSite::WorkerEntryShape,
                shape_message,
                self.pos(ident.span),
            );
            return self.err_expr(pos);
        };
        for (index, parameter) in sig.params.iter().take(2).enumerate() {
            let expected = if index == 0 {
                Type::inbox(input.clone())
            } else {
                Type::outbox(output.clone())
            };
            if self.apparent_type(parameter.ty()) != expected {
                let site = if matches!(
                    self.apparent_type(parameter.ty()),
                    Type::Inbox(_) | Type::Outbox(_)
                ) {
                    RejectionSite::WorkerExplicitMessageIdentity
                } else if matches!(self.apparent_type(parameter.ty()), Type::Class(_)) {
                    RejectionSite::WorkerEntryStructuralEndpoints
                } else {
                    RejectionSite::WorkerEntryEndpointMismatch
                };
                let message = if site == RejectionSite::WorkerExplicitMessageIdentity {
                    "`Worker.spawn` type arguments must exactly match its entry's Inbox/Outbox message classes"
                } else {
                    shape_message
                };
                self.reject_subset(site, message, self.pos(ident.span));
                return self.err_expr(pos);
            }
        }
        let Some((input_id, output_id)) = self.worker_message_classes(&input, &output) else {
            return self.err_expr(pos);
        };
        let worker_function = if sig.params.len() > 2 {
            let mut value = hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: hir::ExprKind::FuncRef(hir::Symbol::from_full_text(function.clone())),
                ty: Type::func(
                    sig.params.iter().map(|p| p.ty().clone()).collect(),
                    sig.ret.clone(),
                ),
                pos: self.pos(ident.span),
            };
            let place = Type::func(
                vec![Type::inbox(input.clone()), Type::outbox(output.clone())],
                Type::Void,
            );
            self.require_expr_assignable(&mut value, &place, fx, "the worker entry");
            let hir::ExprKind::Lambda {
                id,
                params,
                ret,
                body,
                ..
            } = value.kind
            else {
                return self.err_expr(pos);
            };
            let symbol = hir::Symbol::from_full_text(format!("[[worker-default#{}]]", id.0));
            self.functions.push(hir::Function {
                position_source: crate::hir::PositionSource::Own,
                symbol: symbol.clone(),
                synthesized_helper: true,
                name: symbol.full_text().to_owned(),
                exported: false,
                is_generator: false,
                is_async: false,
                params,
                ret,
                body,
                can_raise: false,
                pos: self.pos(ident.span),
            });
            symbol
        } else {
            hir::Symbol::from_full_text(function)
        };
        self.worker_spawn_call(worker_function, (input, output), (input_id, output_id), pos)
    }

    pub(super) fn check_regex_new(
        &mut self,
        n: &ast::NewExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        if n.type_arguments.is_some() {
            self.reject_subset(
                RejectionSite::RegexConstructorTypeArguments,
                "`RegExp` is not generic",
                pos.clone(),
            );
        }
        let params = [
            ParamSig {
                annotated: false,
                name: "pattern".to_string(),
                state: crate::check::initializer::TypeState::decided(Type::Str),
                initializer: None,
                optional: false,
                has_default: false,
            },
            ParamSig {
                annotated: false,
                name: "flags".to_string(),
                state: crate::check::initializer::TypeState::decided(Type::Str),
                initializer: None,
                optional: false,
                has_default: true,
            },
        ];
        let args_ast = n.arguments.as_slice();
        let mut args = self.check_args(
            RejectionSite::RegexConstructorArgumentCount,
            &params,
            args_ast,
            fx,
            &pos,
            "new RegExp",
        );
        if args.len() == 1 {
            args.push(hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Str(String::new()),
                ty: Type::Str,
                pos: pos.clone(),
            });
        }
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: Callee::Regex(RegexFn::New),
                args,
            },
            ty: Type::RegExp,
            pos,
        }
    }

    pub(super) fn check_regex_method(
        &mut self,
        recv: hir::Expr,
        name: &str,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        prop_pos: Pos,
    ) -> hir::Expr {
        if name == "toString" {
            let checked = self.check_args(
                RejectionSite::RegexTestArgumentCount,
                &[],
                &c.arguments,
                fx,
                &pos,
                name,
            );
            let mut args = vec![recv];
            args.extend(checked);
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Call {
                    reference_writes: Vec::new(),
                    empty_removal: crate::hir::EmptyRemoval::Trap,
                    box_fill: false,
                    callee: Callee::Regex(RegexFn::ToString),
                    args,
                },
                ty: Type::Str,
                pos,
            };
        }
        let (function, param, result) = match name {
            "test" => (RegexFn::Test, Type::Str, Type::Bool),
            "matchStart" => (RegexFn::MatchStart, Type::I32, Type::I32),
            "matchEnd" => (RegexFn::MatchEnd, Type::I32, Type::I32),
            "exec" => {
                self.reject_subset(
                    RejectionSite::RegexExec,
                    "`RegExp.exec` is rejected: its result needs an array with extra fields and a tuple type, neither of which the language has (Q31)",
                    prop_pos
);
                return self.err_expr(pos);
            }
            _ => {
                self.reject_subset(
                    if name == "compile" {
                        RejectionSite::RegexCompile
                    } else {
                        RejectionSite::RegexCompileUnknownMethod
                    },
                    format!("`RegExp` has no accepted method `{name}`"),
                    prop_pos,
                );
                return self.err_expr(pos);
            }
        };
        let params = [ParamSig::positional(param)];
        let checked = self.check_args(
            RejectionSite::RegexExecArgumentCount,
            &params,
            &c.arguments,
            fx,
            &pos,
            name,
        );
        let mut args = Vec::with_capacity(2);
        args.push(recv);
        args.extend(checked);
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: Callee::Regex(function),
                args,
            },
            ty: result,
            pos,
        }
    }

    /// Checks the String methods whose first argument is overloaded
    /// between a literal-string pattern and a RegExp handle (stdlib.md
    /// §15). The first argument is checked once so a regex literal
    /// cannot produce duplicate diagnostics.
    pub(super) fn check_string_pattern_method(
        &mut self,
        recv: hir::Expr,
        name: &str,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        prop_pos: Pos,
    ) -> hir::Expr {
        let literal_without_global = name == "replaceAll"
            && c.arguments.first().is_some_and(|arg| {
                regex_literal(crate::check::argument_expression(arg))
                    .is_some_and(|regex| !regex.regex.flags.contains(ast::RegExpFlags::G))
            });
        if literal_without_global {
            let diagnostic_pos = c.arguments.first().map_or_else(
                || pos.clone(),
                |arg| self.pos(crate::check::argument_expression(arg).span()),
            );
            self.reject_subset(
                RejectionSite::ReplaceAllRegexNotGlobal,
                "`string.replaceAll` with a RegExp literal requires the `g` flag",
                diagnostic_pos,
            );
        }
        let arity = if matches!(name, "replace" | "replaceAll") {
            2
        } else {
            1
        };
        if !(c.arguments.len() == arity || (name == "split" && c.arguments.len() == 2))
            || c.arguments
                .iter()
                .any(|arg| matches!(arg, ast::Argument::SpreadElement(_)))
        {
            self.reject_subset(
                if c.arguments
                    .iter()
                    .any(|arg| matches!(arg, ast::Argument::SpreadElement(_)))
                {
                    RejectionSite::StringPatternSpreadArity
                } else {
                    RejectionSite::StringStaticMethodArgumentCount
                },
                format!(
                    "`{name}` expects {} argument(s), got {}",
                    if name == "split" {
                        "1 or 2".to_string()
                    } else {
                        arity.to_string()
                    },
                    c.arguments.len()
                ),
                pos.clone(),
            );
        }
        let mut checked = Vec::with_capacity(c.arguments.len());
        for (index, arg) in c.arguments.iter().enumerate() {
            if let ast::Argument::SpreadElement(spread) = arg {
                let spread_pos = self.pos(spread.span);
                self.reject_subset(
                    RejectionSite::StringPatternSpread,
                    "spread arguments require variadic parameters, which the language does not have",
                    spread_pos,
                );
                continue;
            }
            let second_type = if name == "split" {
                Type::I32
            } else {
                Type::Str
            };
            let context = (index == 1).then_some(&second_type);
            let mut value = self.check_expr(crate::check::argument_expression(arg), context, fx);
            if index == 1 {
                self.require_expr_assignable(
                    &mut value,
                    &second_type,
                    fx,
                    if name == "split" {
                        "the limit"
                    } else {
                        "the replacement"
                    },
                );
            }
            checked.push(value);
        }
        if name == "split" && checked.len() == 1 {
            checked.push(hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Int(-1),
                ty: Type::I32,
                pos: pos.clone(),
            });
        }
        let Some(pattern) = checked.first_mut() else {
            return self.err_expr(pos);
        };
        if literal_without_global {
            return self.err_expr(pos);
        }

        if self.apparent_type(&(pattern.ty)) == Type::RegExp {
            self.require_expr_assignable(pattern, &Type::RegExp, fx, "the pattern");
            let function = match name {
                "search" => RegexFn::Search,
                "replace" => RegexFn::Replace,
                "replaceAll" => RegexFn::ReplaceAll,
                "split" => RegexFn::Split,
                _ => return self.err_expr(pos),
            };
            let mut args = Vec::with_capacity(1 + checked.len());
            args.push(recv);
            args.extend(checked);
            let ty = if name == "search" {
                Type::I32
            } else if name == "split" {
                Type::array(Type::Str)
            } else {
                Type::Str
            };
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Call {
                    reference_writes: Vec::new(),
                    empty_removal: crate::hir::EmptyRemoval::Trap,
                    box_fill: false,
                    callee: Callee::Regex(function),
                    args,
                },
                ty,
                pos,
            };
        }

        if name == "search" {
            if self.apparent_type(&(pattern.ty)) != Type::Error {
                let message = "`string.search` requires a `RegExp`; string-pattern search is not in the P23 surface (Q31)";
                self.reject_subset(RejectionSite::StringSearchPattern, message, prop_pos);
            }
            return self.err_expr(pos);
        }

        // The selected string parameter keeps its conversion (§435).
        self.require_expr_assignable(pattern, &Type::Str, fx, "the pattern");
        let function = match name {
            "replace" => StrFn::Replace,
            "replaceAll" => StrFn::ReplaceAll,
            "split" => StrFn::Split,
            _ => return self.err_expr(pos),
        };
        let mut args = Vec::with_capacity(1 + checked.len());
        args.push(recv);
        args.extend(checked);
        let ty = if name == "split" {
            Type::array(Type::Str)
        } else {
            Type::Str
        };
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: Callee::Str(function),
                args,
            },
            ty,
            pos,
        }
    }

    /// True when `obj` is the ambient `Date` namespace (stdlib.md §3):
    /// the identifier `Date` with no local binding and no program
    /// declaration shadowing it (same rule as `Math`).
    pub(super) fn is_date_namespace(&self, obj: &ast::Expression, fx: &FnCtx<'p>) -> bool {
        let ast::Expression::Identifier(id) = obj else {
            return false;
        };
        id.name.as_ref() == "Date" && self.date_is_ambient(fx)
    }

    /// A `Date` namespace member outside a call position (stdlib.md §3):
    /// there are no constant members, so every read is a Q20 rejection.
    fn check_date_member(&mut self, prop: &str, prop_pos: Pos, for_write: bool) -> hir::Expr {
        if for_write {
            self.reject_subset(
                RejectionSite::DateStaticWrite,
                format!("`Date.{}` is read-only (Q20)", prop),
                prop_pos.clone(),
            );
            return self.err_expr(prop_pos);
        }
        if prop == "parse"
            && self.reject_api_form("Date", "Date.parse", "Date.parse", prop_pos.clone())
        {
            return self.err_expr(prop_pos);
        }
        let why = if matches!(prop, "UTC" | "now") {
            format!(
                "`Date.{}` may only be called, not read as a value (Q20)",
                prop
            )
        } else {
            format!("`Date.{}` is outside the accepted Date subset (Q20)", prop)
        };
        self.reject_subset(RejectionSite::DateStaticValue, why, prop_pos.clone());
        self.err_expr(prop_pos)
    }

    /// A `Date` static call (`Date.UTC(…)`, `Date.now()`, stdlib.md §3).
    /// Returns `None` when `name` is not a static function member; the
    /// caller then falls through to the member rejection path.
    pub(super) fn check_date_static_call(
        &mut self,
        name: &str,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> Option<hir::Expr> {
        match name {
            "UTC" => {
                // Only year is required; day defaults to 1, all other
                // components to 0 (stdlib.md §3.1).
                let params: Vec<ParamSig> = (0..7)
                    .map(|i| ParamSig {
                        annotated: false,
                        name: String::new(),
                        state: crate::check::initializer::TypeState::decided(Type::I32),
                        initializer: None,
                        optional: false,
                        has_default: i >= 1,
                    })
                    .collect();
                let mut args = self.check_args(
                    RejectionSite::DateUtcArgumentCount,
                    &params,
                    &c.arguments,
                    fx,
                    &pos,
                    "Date.UTC",
                );
                // Normalize to the fixed 7-argument runtime signature at
                // check time, so both tiers lower the identical call.
                while args.len() < 7 {
                    let default = if args.len() == 2 { 1 } else { 0 };
                    args.push(hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Int(default),
                        ty: Type::I32,
                        pos: pos.clone(),
                    });
                }
                Some(hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Call {
                        reference_writes: Vec::new(),
                        empty_removal: crate::hir::EmptyRemoval::Trap,
                        box_fill: false,
                        callee: Callee::Date(DateFn::Utc),
                        args,
                    },
                    ty: Type::I64,
                    pos,
                })
            }
            "now" => {
                let args = self.check_args(
                    RejectionSite::DateNowArgumentCount,
                    &[],
                    &c.arguments,
                    fx,
                    &pos,
                    "Date.now",
                );
                Some(hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Call {
                        reference_writes: Vec::new(),
                        empty_removal: crate::hir::EmptyRemoval::Trap,
                        box_fill: false,
                        callee: Callee::Date(DateFn::Now),
                        args,
                    },
                    ty: Type::I64,
                    pos,
                })
            }
            _ => None,
        }
    }

    /// `new Date(…)` when no program declaration shadows `Date`
    /// (stdlib.md §3.1): one `i64` millisecond or `Date` argument. The
    /// zero-argument and multi-argument lib constructors mean
    /// current/local time and are out of subset (Q20).
    pub(super) fn check_date_new(
        &mut self,
        n: &ast::NewExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let args_ast = n.arguments.as_slice();
        match args_ast.len() {
            1 => {
                let arg = &args_ast[0];
                if let ast::Argument::SpreadElement(spread) = arg {
                    let spread_pos = self.pos(spread.span);
                    self.reject_subset(
                        RejectionSite::DateNewSpread,
                        "spread arguments require variadic parameters, which the language does not have",
                        spread_pos,
                    );
                    return self.err_expr(pos);
                }
                let mut value =
                    self.check_expr(crate::check::argument_expression(arg), Some(&Type::I64), fx);
                if self.apparent_type(&(value.ty)) == Type::Date {
                    value.ty = Type::I64;
                } else {
                    self.require_expr_assignable(&mut value, &Type::I64, fx, "the argument");
                }
                let args = vec![value];
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Call {
                        reference_writes: Vec::new(),
                        empty_removal: crate::hir::EmptyRemoval::Trap,
                        box_fill: false,
                        callee: Callee::Date(DateFn::New),
                        args,
                    },
                    ty: Type::Date,
                    pos,
                }
            }
            0 => {
                self.reject_api_form("Date", "new Date()", "new Date()", pos.clone());
                self.err_expr(pos)
            }
            _ => {
                self.reject_api_form(
                    "Date",
                    "new Date(year, month, ...)",
                    "new Date(year, month, ...)",
                    pos.clone(),
                );
                self.err_expr(pos)
            }
        }
    }

    /// A method call on a `Date` receiver (stdlib.md §3): `getTime()`
    /// folds to the receiver value retyped `i64` (the identity on the
    /// representation — both tiers agree by construction), the UTC
    /// accessors and `toISOString` become intrinsics carrying the
    /// receiver as their first argument, and everything else is a Q20
    /// rejection.
    pub(super) fn check_date_method(
        &mut self,
        recv: hir::Expr,
        name: &str,
        c: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        prop_pos: Pos,
    ) -> hir::Expr {
        if matches!(name, "getTime" | "valueOf") {
            self.check_args(
                RejectionSite::NumberConversionArgumentCount,
                &[],
                &c.arguments,
                fx,
                &pos,
                name,
            );
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: recv.kind,
                ty: Type::I64,
                pos,
            };
        }
        if let Some(method) = crate::ambient::date_method(name) {
            self.check_args(
                RejectionSite::BigIntConversionArgumentCount,
                &[],
                &c.arguments,
                fx,
                &pos,
                name,
            );
            let ty = if matches!(
                method,
                crate::ambient::DateMethod::ToIso | crate::ambient::DateMethod::ToUtcString
            ) {
                Type::Str
            } else {
                Type::I32
            };
            return hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Call {
                    reference_writes: Vec::new(),
                    empty_removal: crate::hir::EmptyRemoval::Trap,
                    box_fill: false,
                    callee: Callee::Date(method.operation()),
                    args: vec![recv],
                },
                ty,
                pos,
            };
        }
        self.date_subset_rejection(name, prop_pos.clone());
        self.err_expr(pos)
    }

    /// Emits the Q20 rejection for an out-of-subset `Date` instance
    /// member, naming the member and pointing at the accepted spelling.
    pub(super) fn date_subset_rejection(&mut self, name: &str, pos: Pos) {
        if let Some(rejection) = crate::ambient::date_rejection(name) {
            self.emit_api_rejection(rejection, name, pos);
        } else {
            self.reject_subset(
                RejectionSite::DateMember,
                format!("`{}` is outside the accepted Date subset (Q20)", name),
                pos,
            );
        }
    }
}
