//! Checks array literals, array spread literals, and descriptor object literals.

use crate::check::rejection::RejectionSite;
use oxc_ast::ast;
use oxc_span::GetSpan;

use super::entry::ContextKind;
use crate::check::mirror_constant::PlaceStrength;
use crate::check::{Checker, ContainerSlot, FnCtx};
use crate::diag::Pos;
use crate::hir::{self, ExprKind};
use crate::types::Type;

use super::DescriptorProp;

impl<'p> Checker<'p> {
    /// The context of an array literal. A nullable array gives the context
    /// of its array type (§217.1 rule 1a).
    fn array_literal_context(&self, ctx: Option<&Type>) -> Option<Type> {
        let ctx = ctx?;
        if let Type::Nullable(inner, _) = self.apparent_type(ctx) {
            if matches!(self.apparent_type(&inner), Type::Array(_)) {
                return Some(*inner);
            }
        }
        Some(ctx.clone())
    }

    pub(super) fn check_array_lit(
        &mut self,
        a: &ast::ArrayExpression,
        (ctx, kind): (Option<&Type>, ContextKind),
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        self.array_literal_depth += 1;
        let checked = self.check_array_lit_inner(a, (ctx, kind), fx, pos);
        self.array_literal_depth -= 1;
        // compiler.md §388 rules 1 and 4: a direct handle array holds
        // its awaits. A nested array keeps its origins.
        if self.array_literal_depth == 0
            && matches!(self.apparent_type(&checked.ty), Type::Array(element)
                if matches!(self.apparent_type(&element), Type::AsyncHandle(_)))
        {
            let origins = self.expr_async_origins(&checked, fx);
            let origins = if self.conditional_array_operands.contains(&a.span) {
                origins.made_only()
            } else {
                origins
            };
            fx.handle_async_origins(&origins);
        }
        checked
    }

    fn check_array_lit_inner(
        &mut self,
        a: &ast::ArrayExpression,
        (ctx, kind): (Option<&Type>, ContextKind),
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        if a.elements
            .iter()
            .any(|element| matches!(element, ast::ArrayExpressionElement::SpreadElement(_)))
        {
            return self.check_array_spread_lit(a, (ctx, kind), fx, pos);
        }
        let mut elems: Vec<&ast::Expression<'_>> = Vec::new();
        for element in &a.elements {
            match crate::check::array_element_expression(element) {
                Some(expression) => elems.push(expression),
                None => self.reject_subset(
                    RejectionSite::ArrayLiteralHole,
                    "array holes are not decided",
                    pos.clone(),
                ),
            }
        }
        let ctx = self.array_literal_context(ctx);
        match ctx.as_ref().map(|ty| self.apparent_type(ty)).as_ref() {
            // compiler.md §132 rule 2: the declaration that gives the
            // poisoned context reported the failure. Each element takes
            // the poisoned context, so a nested container reports nothing
            // more and the element still reports its own errors.
            Some(Type::Error) => {
                for e in elems {
                    let _ = self.check_expr(e, Some(&Type::Error), fx);
                }
                self.err_expr(pos)
            }
            Some(Type::Array(elem_ty)) => {
                let elem_ty = (**elem_ty).clone();
                let mut out = Vec::new();
                for e in elems {
                    let mut checked = self
                        .undefined_value_at(e, &elem_ty, false, fx)
                        .map(|mut value| {
                            value.ty = elem_ty.clone();
                            value
                        })
                        .unwrap_or_else(|| self.check_expr_as(e, Some(&elem_ty), kind, fx));
                    self.require_expr_assignable(&mut checked, &elem_ty, fx, "the array element");
                    out.push(checked);
                }
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::ArrayLit(out),
                    ty: Type::array(elem_ty),
                    pos,
                }
            }
            Some(Type::FixedArray(elem_ty, n)) => {
                let elem_ty = (**elem_ty).clone();
                let n = *n;
                if elems.len() != n as usize {
                    self.reject_subset(
                        RejectionSite::FixedArrayLiteralLength,
                        format!(
                            "FixedArray length mismatch: the annotation says {}, \
                             the literal has {} elements",
                            n,
                            elems.len()
                        ),
                        pos.clone(),
                    );
                }
                let mut out = Vec::new();
                for e in elems {
                    let mut checked = self
                        .undefined_value_at(e, &elem_ty, false, fx)
                        .map(|mut value| {
                            value.ty = elem_ty.clone();
                            value
                        })
                        .unwrap_or_else(|| self.check_expr_as(e, Some(&elem_ty), kind, fx));
                    self.require_expr_assignable(&mut checked, &elem_ty, fx, "the array element");
                    out.push(checked);
                }
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::ArrayLit(out),
                    ty: Type::fixed_array(elem_ty, n),
                    pos,
                }
            }
            _ => {
                if elems.is_empty() {
                    self.reject_subset(
                        RejectionSite::EmptyArrayInference,
                        "cannot infer the type of an empty array literal without context",
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                let first_strength = self.place_strength(elems[0], fx);
                let first = self.check_expr(elems[0], None, fx);
                let mut elem_ty = first.ty.clone();
                // compiler.md §248 rule 1: a list of function values is
                // checked whole before the type of the list is selected.
                let function_list = matches!(self.apparent_type(&elem_ty), Type::Func(_))
                    && !self.involves_type_parameter(&elem_ty);
                let mut out = vec![first];
                let mut deferred = Vec::new();
                for e in &elems[1..] {
                    // §212 rule 1a: the first element gives a hint, except an
                    // alias must let string elements widen it (§299 rule 1.6).
                    // §367 rule 2a: a name takes no place from a peer that
                    // is not stronger.
                    let context = (!self.involves_type_parameter(&elem_ty)
                        && !matches!(self.apparent_type(&elem_ty), Type::StringAlias(_))
                        && self.hint_reaches(e, first_strength, fx))
                    .then_some(&elem_ty);
                    let checked = if function_list {
                        self.check_function_list_element(e, context, fx)
                    } else {
                        self.check_expr_as(e, context, ContextKind::Hint, fx)
                    };
                    if function_list {
                        deferred.push(checked);
                    } else {
                        elem_ty = self.place_array_element(&mut out, checked, elem_ty, fx);
                    }
                }
                if function_list {
                    let mut values: Vec<&mut hir::Expr> =
                        out.iter_mut().chain(deferred.iter_mut()).collect();
                    match self.place_function_list(&mut values, fx) {
                        Some(ty) => {
                            elem_ty = ty;
                            out.append(&mut deferred);
                        }
                        None => {
                            for checked in deferred {
                                elem_ty = self.place_array_element(&mut out, checked, elem_ty, fx);
                            }
                        }
                    }
                }
                let elem_ty = self.container_argument(
                    ContainerSlot::ArrayElement,
                    elem_ty,
                    out[0].pos.clone(),
                );
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::ArrayLit(out),
                    ty: Type::array(elem_ty),
                    pos,
                }
            }
        }
    }

    /// Checks one element of a context-free array literal after the first
    /// against the element type `elem_ty`, and returns the element type
    /// (§212 rule 1a). A type parameter joins the element types.
    fn place_array_element(
        &mut self,
        out: &mut Vec<hir::Expr>,
        mut checked: hir::Expr,
        elem_ty: Type,
        fx: &FnCtx<'p>,
    ) -> Type {
        let elem_ty = if let Some(ty) = self.string_alias_array_element(out, &mut checked, &elem_ty)
        {
            ty
        } else if self.involves_type_parameter(&elem_ty)
            || self.involves_type_parameter(&checked.ty)
        {
            self.generic_union(&elem_ty, &checked.ty)
        } else {
            self.require_function_list_element(&mut checked, &elem_ty, fx, "the array element");
            elem_ty
        };
        out.push(checked);
        elem_ty
    }

    /// True if an element after the first reads the hint that an element
    /// of the strength `source` gives (§212 rule 1a, §367 rule 2a). A name
    /// reads the hint of a typed element only.
    fn hint_reaches(&self, element: &ast::Expression, source: PlaceStrength, fx: &FnCtx) -> bool {
        let strength = self.place_strength(element, fx);
        !strength.is_literal_form() || strength.takes_place_from(source)
    }

    pub(super) fn check_descriptor_lit(
        &mut self,
        object: &ast::ObjectExpression,
        (class_id, kind): (crate::types::ClassId, ContextKind),
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let class_name = self.classes[class_id.0].name.clone();
        let class_fields =
            crate::check::initializer::field_inputs(&self.classes[class_id.0].fields);
        let property_diagnostics = self.diags.len();
        let mut provided: Vec<(String, DescriptorProp<'_>, Pos)> = Vec::new();
        for prop in &object.properties {
            let (name, value, prop_pos) = match prop {
                ast::ObjectPropertyKind::SpreadProperty(spread) => {
                    self.reject_subset(
                        RejectionSite::DescriptorLiteralSpread,
                        "spread properties are not supported in descriptor literals",
                        self.pos(spread.span),
                    );
                    continue;
                }
                ast::ObjectPropertyKind::ObjectProperty(property) if property.shorthand => {
                    let ast::Expression::Identifier(ident) = &property.value else {
                        continue;
                    };
                    (
                        ident.name.to_string(),
                        DescriptorProp::Shorthand(ident),
                        self.pos(ident.span),
                    )
                }
                ast::ObjectPropertyKind::ObjectProperty(property)
                    if !property.method && property.kind == ast::PropertyKind::Init =>
                {
                    let ast::PropertyKey::StaticIdentifier(key) = &property.key else {
                        self.reject_subset(
                            RejectionSite::DescriptorLiteralQuotedKey,
                            "descriptor literal member names must be identifiers",
                            self.pos(if property.computed {
                                oxc_span::Span::new(property.span.start, property.key.span().end)
                            } else {
                                property.key.span()
                            }),
                        );
                        continue;
                    };
                    (
                        key.name.to_string(),
                        DescriptorProp::Expr(&property.value),
                        self.pos(key.span),
                    )
                }
                other => {
                    self.reject_subset(
                        RejectionSite::DescriptorLiteralAccessor,
                        "descriptor literals contain data properties only",
                        self.pos(other.span()),
                    );
                    continue;
                }
            };
            if provided.iter().any(|(existing, _, _)| existing == &name) {
                self.reject_subset(
                    RejectionSite::DescriptorLiteralDuplicateMember,
                    format!("duplicate descriptor literal member `{name}`"),
                    prop_pos,
                );
                continue;
            }
            if !class_fields.iter().any(|field| field.name == name) {
                self.reject_subset(
                    RejectionSite::DescriptorLiteralUnknownMember,
                    format!(
                        "descriptor class `{}` has no declared property `{name}`",
                        class_name
                    ),
                    prop_pos,
                );
                continue;
            }
            provided.push((name, value, prop_pos));
        }

        if self.diags.len() != property_diagnostics {
            return self.err_expr(pos);
        }
        let mut fields = Vec::with_capacity(class_fields.len());
        for field in &class_fields {
            let explicit = provided
                .iter()
                .find(|(name, _, _)| name == &field.name)
                .map(|(_, value, _)| *value);
            let mut checked = match explicit {
                Some(DescriptorProp::Expr(value)) => Some({
                    if field.is_defaulted || field.is_absence_capable {
                        self.permit_descriptor(value, crate::check::descriptor_read::Permit::Value);
                    }
                    let field_ty = self.field_type(class_id, field);
                    self.check_expr_as(value, Some(&field_ty), kind, fx)
                }),
                Some(DescriptorProp::Shorthand(ident)) => Some(self.check_ident(ident, None, fx)),
                None if field.is_defaulted => None,
                None if field.is_absence_capable => {
                    let field_ty = self.field_type(class_id, field);
                    let sentinel = match &self.apparent_type(&field_ty) {
                        Type::StringAlias(id) => self
                            .string_aliases
                            .get(id.0)
                            .map_or(-1, hir::StringAliasDef::absence_discriminant),
                        _ => -1,
                    };
                    Some(hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Int(sentinel),
                        ty: self.field_type(class_id, field),
                        pos: pos.clone(),
                    })
                }
                None => {
                    if object.properties.iter().any(|property| matches!(property, ast::ObjectPropertyKind::ObjectProperty(value) if !value.method && value.kind == ast::PropertyKind::Init && matches!(&value.key, ast::PropertyKey::StringLiteral(key) if key.value.as_str() == field.name.as_str()))) {
                        fields.push(None);
                        continue;
                    }
                    self.reject_subset(
                        if object.properties.iter().any(|property| matches!(property, ast::ObjectPropertyKind::ObjectProperty(value) if !value.method && value.kind == ast::PropertyKind::Init && matches!(&value.key, ast::PropertyKey::StringLiteral(key) if key.value.as_str() == field.name.as_str()))) { RejectionSite::DescriptorRequiredMemberQuotedKey } else { RejectionSite::DescriptorRequiredMemberMissing },
                        format!(
                            "descriptor literal for `{}` is missing required member `{}`",
                            class_name, field.name
                        ),
                        pos.clone(),
                    );
                    None
                }
            };
            if let Some(checked) = &mut checked {
                let field_ty = self.field_type(class_id, field);
                self.require_expr_assignable(checked, &field_ty, fx, "the descriptor member");
            }
            fields.push(checked);
        }

        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::DescriptorLit {
                class: class_id,
                fields,
            },
            ty: Type::Class(class_id),
            pos,
        }
    }

    /// Checks an array literal containing spread (stdlib.md §14). It is a
    /// distinct HIR form, so ordinary literals and `FixedArray` in-place
    /// construction keep their own lowering.
    fn check_array_spread_lit(
        &mut self,
        a: &ast::ArrayExpression,
        (ctx, kind): (Option<&Type>, ContextKind),
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        if matches!(
            ctx.map(|ty| self.apparent_type(ty)),
            Some(Type::FixedArray(..))
        ) {
            self.reject_subset(
                RejectionSite::ArraySpreadFixedArray,
                "array-literal spread produces a fresh T[]; it cannot construct a FixedArray",
                pos.clone(),
            );
        }
        let ctx = self.array_literal_context(ctx);
        let context_elem = match ctx.as_ref().map(|ty| self.apparent_type(ty)).as_ref() {
            Some(Type::Array(elem)) => Some((**elem).clone()),
            _ => None,
        };
        let mut checked = Vec::new();
        let mut inferred: Option<Type> = context_elem.clone();
        // The strength of the element that gave `inferred` (§367 rule 2a).
        let mut inferred_strength = PlaceStrength::Typed;
        let mut element_types = Vec::new();
        let mut function_list = false;
        for slot in &a.elements {
            let Some(expression) = crate::check::array_element_expression(slot) else {
                self.reject_subset(
                    RejectionSite::ArraySpreadLiteralHole,
                    "array holes are not decided",
                    pos.clone(),
                );
                continue;
            };
            let is_spread = matches!(slot, ast::ArrayExpressionElement::SpreadElement(_));
            // §212 rule 1a: with no context, an earlier element gives a hint.
            let element_kind = if context_elem.is_some() {
                kind
            } else {
                ContextKind::Hint
            };
            let strength = if is_spread {
                PlaceStrength::Typed
            } else {
                self.place_strength(expression, fx)
            };
            let hint = inferred.as_ref().filter(|_| {
                context_elem.is_some() || self.hint_reaches(expression, inferred_strength, fx)
            });
            let mut expr = if function_list && !is_spread {
                self.check_function_list_element(expression, inferred.as_ref(), fx)
            } else if !is_spread {
                hint.and_then(|ty| {
                    self.undefined_value_at(expression, ty, false, fx)
                        .map(|mut value| {
                            value.ty = ty.clone();
                            value
                        })
                })
                .unwrap_or_else(|| self.check_expr_as(expression, hint, element_kind, fx))
            } else {
                self.check_expr_as(
                    expression,
                    if is_spread { None } else { hint },
                    element_kind,
                    fx,
                )
            };
            if is_spread {
                self.convert_string_operand(
                    &mut expr,
                    crate::check::string_operand::StringOperand::Place(&Type::Str),
                );
            }
            let (spread, element_ty) = if is_spread {
                let spread_pos = self.pos(slot.span());
                let apparent = self.apparent_type(&expr.ty);
                let selected = match &self.apparent_type(&apparent) {
                    // compiler.md §104.1 rules 1 and 4: the operand is
                    // rejected on its resolved type. §79 rule 6: the site
                    // serves both `tsc` classes, and its variant explains
                    // the unannotated form that stock `tsc` accepts.
                    Type::Map(..) => {
                        self.reject_subset(
                            RejectionSite::ArraySpreadMap,
                            "a bare `Map` is not an array-literal spread operand: Map \
                             traversal binds `K`; a `[K, V]` pair has no tuple representation \
                             in the language; push `map.keys()` or \
                             `map.values()` into the array with a `for…of` loop",
                            spread_pos,
                        );
                        None
                    }
                    Type::Generator(_) => {
                        self.reject_subset(
                            RejectionSite::ArraySpreadGenerator,
                            "Generator<T> is single-use; array-literal spread would consume \
                             a value expression",
                            spread_pos,
                        );
                        None
                    }
                    Type::Error => None,
                    other => match self.apparent_type(other).iteration_element() {
                        Some((kind, element)) => Some((hir::SpreadKind::from(kind), element)),
                        None => {
                            let actual = self.type_name(other);
                            self.reject_subset(
                                RejectionSite::ArraySpreadSource,
                                format!(
                                    "array-literal spread accepts T[], FixedArray<T, N>, Set, \
                                     or string; got `{actual}`"
                                ),
                                spread_pos,
                            );
                            None
                        }
                    },
                };
                match selected {
                    Some((kind, ty)) => (Some(kind), ty),
                    None => (None, Type::Error),
                }
            } else {
                (None, expr.ty.clone())
            };
            if inferred.is_none() && !matches!(self.apparent_type(&element_ty), Type::Error) {
                let saved_context = self.enter_container_context(ctx.as_ref());
                let admitted = self.container_argument(
                    ContainerSlot::ArrayElement,
                    element_ty.clone(),
                    expr.pos.clone(),
                );
                self.leave_container_context(saved_context);
                function_list = context_elem.is_none()
                    && matches!(self.apparent_type(&admitted), Type::Func(_))
                    && !self.involves_type_parameter(&admitted);
                inferred = Some(admitted);
                inferred_strength = strength;
            }
            element_types.push(element_ty);
            checked.push(hir::ArrayLitElem {
                box_value: false,
                expr,
                spread,
            });
        }
        let selected = function_list
            .then(|| self.place_spread_function_list(&mut checked, fx))
            .flatten();
        if let Some(selected) = selected {
            inferred = Some(selected);
        } else if let Some(expected) = inferred.as_ref() {
            // §240 rule 2a and §305 rule 4: spreads compare element
            // types; other elements take the value check.
            for (element, ty) in checked.iter_mut().zip(&element_types) {
                if element.spread.is_some() {
                    // compiler.md §334 rules 2 and 4: the copy checks the
                    // element pair before it records the value conversion.
                    if element.spread != Some(hir::SpreadKind::Array)
                        || !self.type_fits(ty, expected)
                    {
                        self.require_assignable(
                            ty,
                            expected,
                            element.expr.pos.clone(),
                            "the array element",
                        );
                    } else {
                        self.place_spread_function_element(element, ty, expected, fx);
                    }
                } else {
                    self.require_function_list_element(
                        &mut element.expr,
                        expected,
                        fx,
                        "the array element",
                    );
                }
            }
        }
        // A spread literal holds at least one element, so the element
        // type is absent only after a hole or a rejected element, and
        // each of those already carries its own diagnostic. A second
        // message here names a shape this literal does not have
        // (compiler.md §103: a reason must fit the form it rejects).
        let Some(elem_ty) = inferred else {
            return self.err_expr(pos);
        };
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::ArraySpreadLit(checked),
            ty: Type::array(elem_ty),
            pos,
        }
    }
}
