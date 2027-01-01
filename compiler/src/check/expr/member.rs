//! Checks member reads and index reads.

use crate::check::rejection::RejectionSite;
use oxc_ast::ast;
use oxc_span::GetSpan;

use crate::check::{Checker, FnCtx};
use crate::diag::Pos;
use crate::hir::{self, Callee, ExprKind, MapFn, RegexFn, SetFn};
use crate::types::Type;

use super::path_key;

impl<'p> Checker<'p> {
    pub(super) fn check_member_read(
        &mut self,
        m: &ast::MemberExpression,
        fx: &mut FnCtx<'p>,
    ) -> hir::Expr {
        let view = super::member_view(m);
        let m = &view;
        self.check_member_read_inner(m, fx, false, false)
    }

    pub(super) fn check_member_read_inner(
        &mut self,
        m: &ast::MemberExpression,
        fx: &mut FnCtx<'p>,
        allow_absence_test: bool,
        truth_test: bool,
    ) -> hir::Expr {
        let view = super::member_view(m);
        let m = &view;
        let pos = self.pos(m.span);
        if self.reject_caught_property(m.object, fx) || self.reject_static_this_member(m, fx) {
            return self.err_expr(pos);
        }
        // Classify optional descriptor arithmetic before checking this.
        if let Some(default_type) = &fx.descriptor_default {
            if let Type::Class(class) = self.apparent_type(default_type) {
                if fx.descriptor_numeric_operand
                    && matches!(
                        super::unparen_expr(m.object),
                        ast::Expression::ThisExpression(_)
                    )
                    && matches!(&m.prop, super::MemberKey::Ident(name) if self.classes[class.0]
                        .fields.iter().any(|field| field.name == name.name.as_ref()
                            && (field.is_defaulted || field.is_absence_capable)))
                {
                    let string_member = if let super::MemberKey::Ident(name) = &m.prop {
                        let ty = self.decide_field(class, name.name.as_ref(), self.pos(name.span));
                        self.apparent_type(&ty) == Type::Str
                    } else {
                        false
                    };
                    self.reject_subset(
                        if string_member {
                            RejectionSite::DescriptorDefaultThisArithmetic
                        } else {
                            RejectionSite::DescriptorDefaultOptionalNumericOperand
                        },
                        "§147 rule 3a: `this` is forbidden in a descriptor member default",
                        self.pos(m.object.span()),
                    );
                    return self.err_expr(pos);
                }
            }
        }
        if let Some(initializer) = &fx.field_initializer {
            if matches!(
                super::unparen_expr(m.object),
                ast::Expression::ThisExpression(_)
            ) && !initializer.write
                && !fx.frames.last().is_some_and(|frame| frame.is_lambda)
            {
                if let super::MemberKey::Ident(name) = &m.prop {
                    if initializer.earlier.contains(name.name.as_ref()) {
                        let object = hir::Expr {
                            source_end: 0,
                            pending_work: None,
                            kind: ExprKind::This,
                            ty: initializer.class_type.clone(),
                            pos: self.pos(m.object.span()),
                        };
                        return self.member_on(
                            object,
                            name.name.as_ref(),
                            self.pos(name.span),
                            None,
                            fx,
                        );
                    }
                    let Type::Class(class) = self.apparent_type(&initializer.class_type) else {
                        return self.err_expr(pos);
                    };
                    let is_field = self.classes[class.0]
                        .fields
                        .iter()
                        .any(|field| field.name == name.name.as_ref());
                    let message = format!("§147 rule 2: `this.{}` must read an earlier instance field with an initializer; the current field, later fields, fields without initializers, methods, and accessors are forbidden", name.name);
                    let this_pos = self.pos(m.object.span());
                    if is_field {
                        self.reject_subset(
                            if initializer
                                .definite_uninitialized
                                .contains(name.name.as_ref())
                            {
                                RejectionSite::FieldInitializerUninitializedRead
                            } else {
                                RejectionSite::FieldInitializerDeclaredRead
                            },
                            message,
                            this_pos,
                        );
                    } else {
                        self.reject_subset(
                            RejectionSite::FieldInitializerSelfRead,
                            message,
                            this_pos,
                        );
                    }
                    return self.err_expr(pos);
                }
            }
        }
        let (name, prop_pos) = match &m.prop {
            super::MemberKey::Computed(c) => {
                // compiler.md §374 rule 17: `tsc` accepts an index read of
                // `never`.
                let obj =
                    self.check_receiver_of(m.object, crate::check::staying::TypedUse::Untyped, fx);
                let index_context = match &self.apparent_type(&obj.ty) {
                    Type::Class(id) => self.classes[id.0]
                        .index_signature
                        .as_ref()
                        .map(|signature| signature.index_ty.clone())
                        .unwrap_or(Type::I32),
                    _ => Type::I32,
                };
                // The index is a read even when the receiver is a write target.
                let previous = fx
                    .field_initializer
                    .as_ref()
                    .is_some_and(|context| context.write);
                if let Some(context) = &mut fx.field_initializer {
                    context.write = false;
                }
                self.mark_operand_calls(&c.expression);
                let index = self.check_expr(&c.expression, Some(&index_context), fx);
                if let Some(context) = &mut fx.field_initializer {
                    context.write = previous;
                }
                return self.check_index(obj, index, pos, fx);
            }
            super::MemberKey::Ident(prop) => (prop.name.to_string(), self.pos(prop.span)),
            super::MemberKey::PrivateName(prop) => {
                self.reject_unlowered_private_name(prop);
                return self.err_expr(pos);
            }
        };
        if let Some(mut handled) =
            self.check_namespace_member(m.object, &name, prop_pos.clone(), fx, false)
        {
            // compiler.md §378 rule 8: a read of a static field.
            let typed_use = self.typed_use_at(m.span);
            handled.source_end = m.span.end;
            self.reject_null_fact_read(&handled, typed_use, fx);
            return handled;
        }
        let obj = self.check_receiver(m.object, fx);
        let mut expr = self.member_on_context(obj, &name, prop_pos, None, truth_test, fx);
        self.apply_narrowing(&mut expr, fx);
        // compiler.md §378 rule 8: a member read.
        let typed_use = self.typed_use_at(m.span);
        expr.source_end = m.span.end;
        self.reject_null_fact_read(&expr, typed_use, fx);
        let narrowed = path_key(&expr).is_some_and(|key| {
            fx.narrowed
                .get(&key)
                .is_some_and(|fact| fact.narrows_type())
        });
        if self.is_absence_capable_member_expr(&expr)
            && !allow_absence_test
            && !narrowed
            && self.staying.descriptor_permits.get(&expr.pos)
                != Some(&crate::check::descriptor_read::Permit::Fallback)
        {
            self.reject_subset(RejectionSite::DescriptorAbsentMemberRead, "an absence-capable descriptor member requires the present arm of `!= undefined` / `!== undefined` or the inverse arm of `== undefined` / `=== undefined`, or a fallback with `??`", expr.pos.clone());
            expr.ty = Type::Error;
        }
        expr
    }

    pub(in crate::check) fn is_absence_capable_member_expr(&self, expr: &hir::Expr) -> bool {
        let ExprKind::Field { obj, name } = &expr.kind else {
            return false;
        };
        let Type::Class(class) = &self.apparent_type(&obj.ty) else {
            return false;
        };
        self.classes[class.0]
            .fields
            .iter()
            .any(|field| field.name == name.as_str() && field.is_absence_capable)
    }

    pub(in crate::check) fn check_index(
        &mut self,
        obj: hir::Expr,
        index: hir::Expr,
        pos: Pos,
        fx: &FnCtx<'p>,
    ) -> hir::Expr {
        let element_key = match &index.kind {
            ExprKind::Int(value) => Some(format!("int:{value}")),
            ExprKind::Local(name, _, _) => fx
                .scopes
                .iter()
                .rev()
                .find(|scope| scope.vars.contains_key(name))
                .and_then(|scope| scope.const_keys.get(name))
                .cloned(),
            _ => None,
        };
        let obj = self.apparent_expr(obj);
        if self.apparent_type(&obj.ty) == Type::TaskGroup {
            let named = matches!(&index.kind, ExprKind::Str(name) if matches!(name.as_str(), "add" | "join"));
            self.reject_subset(
                if named {
                    RejectionSite::TaskGroupPosition
                } else {
                    RejectionSite::TaskGroupUnsupported
                },
                "TaskGroup permits only add and join calls",
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        if let Type::Class(id) = &self.apparent_type(&obj.ty) {
            if let Some(signature) = self.classes[id.0].index_signature.clone() {
                let mut index = index;
                self.require_expr_assignable(&mut index, &signature.index_ty, fx, "the index");
                return hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Call {
                        reference_writes: Vec::new(),
                        box_fill: false,
                        callee: Callee::Method {
                            recv: Box::new(obj),
                            name: hir::Symbol::from_full_text("get"),
                        },
                        args: vec![index],
                    },
                    ty: self.member_value_type(*id, &signature.element_ty, fx),
                    pos,
                };
            }
        }
        let elem = match &self.apparent_type(&obj.ty) {
            Type::Array(t) => {
                if !self.assignable(&index.ty, &Type::I32) {
                    let name = self.type_name(&index.ty);
                    self.reject_subset(
                        RejectionSite::ArrayIndexNotInt,
                        format!("array indices are `i32`, got `{}`", name),
                        index.pos.clone(),
                    );
                }
                (**t).clone()
            }
            Type::FixedArray(t, n) => {
                if !self.assignable(&index.ty, &Type::I32) {
                    let name = self.type_name(&index.ty);
                    self.reject_subset(
                        RejectionSite::FixedArrayIndexNotInt,
                        format!("array indices are `i32`, got `{}`", name),
                        index.pos.clone(),
                    );
                }
                if let ExprKind::Int(k) = index.kind {
                    if k < 0 || k >= i64::from(*n) {
                        self.reject_subset(
                            RejectionSite::FixedArrayConstantIndexBounds,
                            format!("index {} out of bounds for FixedArray length {}", k, n),
                            index.pos.clone(),
                        );
                    }
                }
                (**t).clone()
            }
            Type::Error => Type::Error,
            other => {
                let name = self.type_name(other);
                self.reject_subset(
                    RejectionSite::NonIndexableReceiver,
                    format!("type `{}` is not indexable", name),
                    pos.clone(),
                );
                Type::Error
            }
        };
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Index {
                obj: Box::new(obj),
                index: Box::new(index),
                element_key,
                checked: true,
            },
            ty: elem,
            pos,
        }
    }

    /// Member lookup on a checked receiver. `for_write` selects the
    /// write-side diagnostics (S004 for undeclared class properties).
    pub(in crate::check) fn member_on(
        &mut self,
        obj: hir::Expr,
        name: &str,
        prop_pos: Pos,
        // None is a read. Some records whether a write uses direct `this`.
        write: Option<bool>,
        fx: &FnCtx<'p>,
    ) -> hir::Expr {
        self.member_on_context(obj, name, prop_pos, write, false, fx)
    }

    fn member_on_context(
        &mut self,
        obj: hir::Expr,
        name: &str,
        prop_pos: Pos,
        write: Option<bool>,
        truth_test: bool,
        fx: &FnCtx<'p>,
    ) -> hir::Expr {
        let value = self.member_on_raw(obj, name, prop_pos, (write, truth_test), fx);
        if write.is_none() {
            self.decide_descriptor_read(&value);
        }
        value
    }

    fn member_on_raw(
        &mut self,
        obj: hir::Expr,
        name: &str,
        prop_pos: Pos,
        access: (Option<bool>, bool),
        fx: &FnCtx<'p>,
    ) -> hir::Expr {
        let (write, truth_test) = access;
        if self.apparent_type(&obj.ty) == Type::TaskGroup {
            self.reject_subset(
                if matches!(name, "add" | "join") {
                    RejectionSite::TaskGroupPosition
                } else {
                    RejectionSite::TaskGroupUnsupported
                },
                "TaskGroup permits only add and join calls",
                prop_pos.clone(),
            );
            return self.err_expr(prop_pos);
        }
        let for_write = write.is_some();
        // §143 rule 1a: a member read on a type parameter with
        // no constraint is an error for every type argument (`tsc` TS2339).
        if name != "prototype" && self.is_unconstrained_type_parameter(&obj.ty) {
            let type_name = self.type_name(&obj.ty);
            self.reject_subset(
                RejectionSite::ValueClassMemberMissing,
                format!("`{type_name}` has no member `{name}`"),
                prop_pos.clone(),
            );
            return self.err_expr(prop_pos);
        }
        if name == "prototype" {
            self.reject_subset(
                if matches!(self.apparent_type(&obj.ty), Type::Class(id) if self.classes[id.0].fields.iter().any(|field| field.name == name)) { RejectionSite::InstancePrototypeMember } else { RejectionSite::InstancePrototypeMissing },
                "no prototype mutation",
                prop_pos.clone(),
            );
            return self.err_expr(prop_pos);
        }
        if let Type::GenericUnion(members) = &obj.ty {
            let members = members.clone();
            let mut result: Option<hir::Expr> = None;
            for member in members.iter() {
                let mut value = obj.clone();
                value.ty = member.clone();
                let checked = self.member_on(value, name, prop_pos.clone(), write, fx);
                if let Some(result) = &mut result {
                    result.ty = self.generic_union(&result.ty, &checked.ty);
                } else {
                    result = Some(checked);
                }
            }
            return result.unwrap_or_else(|| self.err_expr(prop_pos));
        }
        let mut obj = self.apparent_expr(obj);
        self.convert_string_operand(
            &mut obj,
            crate::check::string_operand::StringOperand::Member,
        );
        match self.apparent_type(&obj.ty.clone()) {
            Type::Error => self.err_expr(prop_pos),
            Type::Interface(interface) => self.check_interface_member_read(
                obj,
                &interface,
                name,
                prop_pos,
                for_write,
                fx.arithmetic_write,
            ),
            Type::Class(id) => {
                if self.reject_instance_modifier(id, name, write, fx, prop_pos.clone()) {
                    return self.err_expr(prop_pos);
                }
                let has_field = self.classes[id.0].fields.iter().any(|f| f.name == name);
                if has_field {
                    let ty = self.decide_field(id, name, prop_pos.clone());
                    let ty = self.member_value_type(id, &ty, fx);
                    return hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Field {
                            obj: Box::new(obj),
                            name: name.to_string(),
                        },
                        ty,
                        pos: prop_pos,
                    };
                }
                if self.class_sigs[id.0].has_accessor(name) {
                    let Some(sig) = self.class_sigs[id.0].methods.get(name) else {
                        self.reject_subset(
                            RejectionSite::ReadSetterOnlyAccessor,
                            format!("read accessor `{name}` has no checker signature"),
                            prop_pos.clone(),
                        );
                        return self.err_expr(prop_pos);
                    };
                    let call_pos = obj.pos.clone();
                    return hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Call {
                            reference_writes: Vec::new(),
                            box_fill: false,
                            callee: Callee::Method {
                                recv: Box::new(obj),
                                name: hir::Symbol::from_full_text(name),
                            },
                            args: Vec::new(),
                        },
                        ty: self.member_value_type(id, &sig.ret, fx),
                        pos: call_pos,
                    };
                }
                let class_name = self.classes[id.0].name.clone();
                if !self.class_sigs[id.0].has_member(name)
                    && self.class_sigs[id.0].has_static_member(name)
                {
                    self.reject_subset(RejectionSite::InstanceStaticMemberRead, format!(
                            "`{class_name}.{name}` is static and must be accessed through the class name"
                        ), prop_pos.clone());
                    return self.err_expr(prop_pos);
                }
                if for_write
                    && (self.class_sigs[id.0].methods.contains_key(name)
                        || self.class_sigs[id.0].generic_methods.contains_key(name))
                {
                    // compiler.md §209.1 rules 1 and 3: the target names the method.
                    self.reject_subset(
                        super::method_write_site(name, false, fx.arithmetic_write),
                        format!(
                            "method `{name}` of `{class_name}` cannot be assigned: a method is a function, not a field"
                        ),
                        prop_pos.clone(),
                    );
                } else if for_write {
                    self.reject_subset(
                        if id == self.error_class && matches!(name, "stack" | "cause") {
                            RejectionSite::ErrorMemberWriteOutsideSurface
                        } else if super::is_object_member(name) {
                            RejectionSite::ClassObjectMemberWrite
                        } else {
                            RejectionSite::ClassUndeclaredPropertyWrite
                        },
                        format!(
                            "nominal types are closed: `{}` has no property `{}`",
                            class_name, name
                        ),
                        prop_pos.clone(),
                    );
                } else if let Some(sig) = self.class_sigs[id.0].methods.get(name) {
                    if let Some(parameter) = sig.params.iter().find(|p| {
                        !p.optional && p.ty().absence() == Some(crate::types::Absence::Undefined)
                    }) {
                        self.reject_subset(RejectionSite::OptionalParameterFunctionValue,
                            format!("`{name}` has parameter `{}` of type `T | undefined`, so it can only be called; pass a lambda that calls `{name}`", parameter.name), prop_pos.clone());
                        return self.err_expr(prop_pos.clone());
                    }
                    self.reject_subset(if truth_test { RejectionSite::MethodValueTruthTest } else if sig.is_async { RejectionSite::AsyncMethodValue } else { RejectionSite::SynchronousMethodValue }, if sig.is_async {
                            format!(
                                "async method `{name}` is not a first-class value; call it directly in await position"
                            )
                        } else {
                            format!("method `{name}` may only be called, not read as a value")
                        }, prop_pos.clone());
                } else if let Some(template) = self.class_sigs[id.0].generic_methods.get(name) {
                    self.reject_subset(if truth_test { RejectionSite::MethodValueTruthTest } else if template.function.r#async { RejectionSite::GenericAsyncMethodValue } else { RejectionSite::GenericSynchronousMethodValue }, if template.function.r#async {
                            format!(
                                "async method `{name}` is not a first-class value; call it directly in await position"
                            )
                        } else {
                            format!("method `{name}` may only be called, not read as a value")
                        }, prop_pos.clone());
                } else {
                    self.reject_subset(
                        if id == self.error_class && matches!(name, "stack" | "cause") {
                            RejectionSite::ErrorMemberOutsideSurface
                        } else if super::is_object_member(name) {
                            RejectionSite::ClassObjectMemberRead
                        } else {
                            RejectionSite::ClassUndeclaredMemberRead
                        },
                        format!("`{}` has no member `{}`", class_name, name),
                        prop_pos.clone(),
                    );
                }
                self.err_expr(prop_pos)
            }
            Type::Array(_) | Type::FixedArray(..) => {
                if name == "length" && !for_write {
                    return hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Length(Box::new(obj)),
                        ty: Type::I32,
                        pos: prop_pos,
                    };
                }
                if matches!(self.apparent_type(&obj.ty), Type::Array(_)) {
                    // A member on an array outside a call position
                    // (stdlib.md §9): the accepted members beyond
                    // `length` are all methods.
                    if for_write && name == "length" {
                        self.reject_subset(
                            RejectionSite::ArrayLengthStore,
                            "only `xs.length = 0` as a statement is accepted; use `splice` or `pop` to remove elements",
                            prop_pos.clone(),
                        );
                    } else if !for_write
                        && (name == "push"
                            || name == "pop"
                            || crate::ambient::arr_method(name).is_some())
                    {
                        self.reject_subset(
                            RejectionSite::ArrayMethodValue,
                            format!("method `{}` may only be called, not read as a value", name),
                            prop_pos.clone(),
                        );
                    } else if !self.arr_subset_rejection(name, prop_pos.clone()) {
                        self.arr_surface_error(name, prop_pos.clone());
                    }
                } else if !for_write
                    && crate::ambient::arr_method(name).is_some_and(|f| f.on_fixed_array())
                {
                    self.reject_subset(
                        RejectionSite::FixedArrayMethodValue,
                        format!("method `{name}` may only be called, not read as a value"),
                        prop_pos.clone(),
                    );
                } else if crate::ambient::arr_method(name).is_some() {
                    self.reject_api_form(
                        "FixedArray<T, N>",
                        "non-callback T[] methods",
                        name,
                        prop_pos.clone(),
                    );
                } else {
                    self.reject_subset(
                        if super::is_object_member(name) {
                            RejectionSite::FixedArrayObjectMember
                        } else {
                            RejectionSite::FixedArrayUnknownMember
                        },
                        format!(
                            "`{}` is outside the FixedArray surface (length, indexing, \
                             and the Q27 callback family)",
                            name
                        ),
                        prop_pos.clone(),
                    );
                }
                self.err_expr(prop_pos)
            }
            Type::Map(_, _) => {
                if name == "size" && !for_write {
                    return hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Call {
                            reference_writes: Vec::new(),
                            box_fill: false,
                            callee: Callee::Map(MapFn::Size),
                            args: vec![obj],
                        },
                        ty: Type::I32,
                        pos: prop_pos,
                    };
                }
                if !for_write && crate::ambient::map_method(name).is_some() {
                    self.reject_subset(
                        RejectionSite::MapMethodValue,
                        format!("method `{name}` may only be called, not read as a value"),
                        prop_pos.clone(),
                    );
                } else if let Some(rejection) = crate::ambient::map_rejection(name) {
                    self.emit_api_rejection(rejection, name, prop_pos.clone());
                } else {
                    self.reject_subset(
                        if super::is_object_member(name) {
                            RejectionSite::MapObjectMember
                        } else {
                            RejectionSite::MapUnknownMember
                        },
                        format!("`Map` has no accepted member `{name}` (Q24)"),
                        prop_pos.clone(),
                    );
                }
                self.err_expr(prop_pos)
            }
            Type::Set(_) => {
                if name == "size" && !for_write {
                    return hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Call {
                            reference_writes: Vec::new(),
                            box_fill: false,
                            callee: Callee::Set(SetFn::Size),
                            args: vec![obj],
                        },
                        ty: Type::I32,
                        pos: prop_pos,
                    };
                }
                if !for_write && crate::ambient::set_method(name).is_some() {
                    self.reject_subset(
                        RejectionSite::SetMethodValue,
                        format!("method `{name}` may only be called, not read as a value"),
                        prop_pos.clone(),
                    );
                } else if let Some(rejection) = crate::ambient::set_rejection(name) {
                    self.emit_api_rejection(rejection, name, prop_pos.clone());
                } else {
                    self.reject_subset(
                        if super::is_object_member(name) {
                            RejectionSite::SetObjectMember
                        } else {
                            RejectionSite::SetUnknownMember
                        },
                        format!("`Set` has no accepted member `{name}` (Q24)"),
                        prop_pos.clone(),
                    );
                }
                self.err_expr(prop_pos)
            }
            Type::Str => {
                if name == "length" && !for_write {
                    return hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Length(Box::new(obj)),
                        ty: Type::I32,
                        pos: prop_pos,
                    };
                }
                // A member on a string outside a call position
                // (stdlib.md §8): the accepted members beyond `length`
                // are all methods.
                if !for_write && crate::ambient::str_method(name).is_some() {
                    self.reject_subset(
                        RejectionSite::StringMethodValue,
                        format!("method `{}` may only be called, not read as a value", name),
                        prop_pos.clone(),
                    );
                } else if !self.str_subset_rejection(name, prop_pos.clone()) {
                    self.str_surface_error(name, prop_pos.clone());
                }
                self.err_expr(prop_pos)
            }
            Type::RegExp => {
                let accessor = match name {
                    "source" => Some((RegexFn::Source, Type::Str)),
                    "flags" => Some((RegexFn::Flags, Type::Str)),
                    "global" => Some((RegexFn::Global, Type::Bool)),
                    "ignoreCase" => Some((RegexFn::IgnoreCase, Type::Bool)),
                    "multiline" => Some((RegexFn::Multiline, Type::Bool)),
                    "dotAll" => Some((RegexFn::DotAll, Type::Bool)),
                    "unicode" => Some((RegexFn::Unicode, Type::Bool)),
                    "hasIndices" => Some((RegexFn::HasIndices, Type::Bool)),
                    "sticky" => Some((RegexFn::Sticky, Type::Bool)),
                    _ => None,
                };
                if let Some((function, ty)) = accessor.filter(|_| !for_write) {
                    return hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Call {
                            reference_writes: Vec::new(),
                            box_fill: false,
                            callee: Callee::Regex(function),
                            args: vec![obj],
                        },
                        ty,
                        pos: prop_pos,
                    };
                }
                let message = if name == "lastIndex" {
                    "`RegExp.lastIndex` is rejected: mutable global-match state would drive `exec`, which is not representable (Q31)".to_string()
                } else if name == "exec" {
                    "`RegExp.exec` is rejected: its result needs an array with extra fields and a tuple type, neither of which the language has (Q31)".to_string()
                } else if matches!(name, "test" | "matchStart" | "matchEnd" | "toString") {
                    format!("method `{name}` may only be called, not read as a value")
                } else {
                    format!("`RegExp` has no accepted member `{name}`")
                };
                if matches!(name, "lastIndex" | "exec") {
                    self.reject_subset(RejectionSite::RegexMember, message, prop_pos.clone());
                } else {
                    self.reject_subset(
                        RejectionSite::GeneratorResultDoneWrite,
                        message,
                        prop_pos.clone(),
                    );
                }
                self.err_expr(prop_pos)
            }
            Type::IterResult(v) => {
                if for_write {
                    self.reject_subset(
                        RejectionSite::GeneratorResultValueWrite,
                        "coroutine step results are read-only",
                        prop_pos.clone(),
                    );
                    return self.err_expr(prop_pos);
                }
                match name {
                    "done" => hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Field {
                            obj: Box::new(obj),
                            name: name.to_string(),
                        },
                        ty: Type::Bool,
                        pos: prop_pos,
                    },
                    "value" => hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Field {
                            obj: Box::new(obj),
                            name: name.to_string(),
                        },
                        ty: (*v).clone(),
                        pos: prop_pos,
                    },
                    _ => {
                        self.reject_subset(
                            if super::is_object_member(name) {
                                RejectionSite::GeneratorResultObjectMember
                            } else {
                                RejectionSite::GeneratorResultUnknownMember
                            },
                            format!(
                                "`{}` is not part of the coroutine step result \
                                 ({{ done, value }})",
                                name
                            ),
                            prop_pos.clone(),
                        );
                        self.err_expr(prop_pos)
                    }
                }
            }
            Type::Date => {
                // A member on a Date receiver outside a call position
                // (stdlib.md §3): the accepted members are all methods.
                if for_write {
                    self.reject_subset(
                        RejectionSite::DateMemberWrite,
                        format!(
                            "`Date` is an immutable value; `{}` cannot be assigned (Q20)",
                            name
                        ),
                        prop_pos.clone(),
                    );
                } else if matches!(name, "getTime" | "valueOf")
                    || crate::ambient::date_method(name).is_some()
                {
                    self.reject_subset(
                        RejectionSite::DateMethodValue,
                        format!("`{}` may only be called, not read as a value (Q20)", name),
                        prop_pos.clone(),
                    );
                } else {
                    self.date_subset_rejection(name, prop_pos.clone());
                }
                self.err_expr(prop_pos)
            }
            ty if self.apparent_type(&ty).is_numeric() => {
                let known = matches!(
                    name,
                    "toFixed" | "toPrecision" | "toExponential" | "toLocaleString" | "toString"
                );
                if known {
                    self.reject_subset(
                        RejectionSite::NumberMethodValue,
                        format!(
                            "numeric method `{name}` may only appear in an accepted call \
                             (Number formatting on f32/f64; Q25/Q26)"
                        ),
                        prop_pos.clone(),
                    );
                } else {
                    self.reject_subset(
                        if super::is_object_member(name) {
                            RejectionSite::NumericObjectMember
                        } else {
                            RejectionSite::NumericUnknownMember
                        },
                        format!("`{}` has no member `{name}`", self.type_name(&ty)),
                        prop_pos.clone(),
                    );
                }
                self.err_expr(prop_pos)
            }
            Type::Object => {
                self.reject_subset(
                    if super::is_object_member(name) {
                        RejectionSite::BoundaryObjectMember
                    } else {
                        RejectionSite::BoundaryUnknownMember
                    },
                    "`object` is boundary-opaque; narrow it with `as` before member access",
                    prop_pos.clone(),
                );
                self.err_expr(prop_pos)
            }
            other => {
                let type_name = self.type_name(&other);
                self.reject_subset(
                    match self.apparent_type(&other) {
                        Type::Bool => RejectionSite::BooleanMember,
                        Type::Func(_) => RejectionSite::FunctionMember,
                        Type::Generator(_) => RejectionSite::GeneratorMember,
                        Type::Enum(_) => RejectionSite::EnumMember,
                        _ => RejectionSite::InvalidReceiverMember,
                    },
                    format!("`{}` has no member `{}`", type_name, name),
                    prop_pos.clone(),
                );
                self.err_expr(prop_pos)
            }
        }
    }
}
