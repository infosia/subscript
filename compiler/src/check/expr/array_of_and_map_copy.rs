//! Fixed-arity array construction and shallow Map copies (stdlib.md §9.11 and §10.9).
use super::*;
use crate::check::rejection::RejectionSite;
use oxc_allocator::CloneIn;
use oxc_span::GetSpan;

use crate::check::{ContainerSlot, FnCtx};
use crate::hir::{Callee, MapFn};

impl<'p> Checker<'p> {
    pub(super) fn check_array_of(
        &mut self,
        call: &ast::CallExpression,
        ctx: Option<&Type>,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        prop_pos: Pos,
    ) -> hir::Expr {
        // A spread argument keeps its rejection; any fixed argument list is
        // the array literal of its arguments (compiler.md §201.1 rules 3 and 5).
        if call
            .arguments
            .iter()
            .any(|arg| matches!(arg, ast::Argument::SpreadElement(_)))
        {
            self.reject_api_form("Array", "of(...values)", "Array.of", prop_pos);
            self.check_poisoned_arguments(&call.arguments, fx);
            return self.err_expr(pos);
        }
        let declared = match &call.type_arguments {
            Some(args) if args.params.len() == 1 => {
                let builder = oxc_ast::builder::AstBuilder::new(self.prog.allocator);
                Some(
                    self.resolve_type(&ast::TSType::TSArrayType(ast::TSArrayType::boxed(
                        args.span,
                        args.params[0].clone_in(self.prog.allocator),
                        &builder,
                    ))),
                )
            }
            Some(_) => {
                self.reject_subset(
                    RejectionSite::ArrayOfTypeArgumentCount,
                    "`Array.of<T>` takes exactly one type argument",
                    prop_pos,
                );
                self.check_poisoned_arguments(&call.arguments, fx);
                return self.err_expr(pos);
            }
            None => None,
        };
        let builder = oxc_ast::builder::AstBuilder::new(self.prog.allocator);
        let elements = oxc_allocator::Vec::from_iter_in(
            call.arguments.iter().map(|argument| {
                ast::ArrayExpressionElement::from(
                    crate::check::argument_expression(argument).clone_in(self.prog.allocator),
                )
            }),
            &self.prog.allocator,
        );
        let literal = ast::ArrayExpression::new(call.span, elements, &builder);
        let context = declared
            .as_ref()
            .or_else(|| ctx.filter(|ty| matches!(&self.apparent_type(ty), Type::Array(_))));
        self.check_array_lit(
            &literal,
            (context, super::entry::ContextKind::Contextual),
            fx,
            pos,
        )
    }

    pub(super) fn check_map_copy(
        &mut self,
        call: &ast::NewExpression,
        ctx: Option<&Type>,
        fx: &mut FnCtx<'p>,
        pos: Pos,
        ident_pos: Pos,
    ) -> hir::Expr {
        let declared = match &call.type_arguments {
            Some(args) if args.params.len() == 2 => {
                let saved_context = self.enter_container_context(ctx);
                let saved = self.in_assoc_key;
                self.in_assoc_key = true;
                let key = self.resolve_type(&args.params[0]);
                self.in_assoc_key = saved;
                let key_pos = self.pos(args.params[0].span());
                let key = self.container_argument(ContainerSlot::MapKey, key, key_pos);
                if !self.instance_restriction(
                    crate::check::opaque::InstanceRestriction::AssociativeKey,
                    &key,
                ) && self.apparent_type(&(key)) != Type::Error
                    && self.assoc_key_kind(&key).is_none()
                {
                    self.reject_subset(
                        RejectionSite::MapCopyKey,
                        "type is not a permitted Map/Set key kind (Q24)",
                        pos.clone(),
                    );
                }
                let value = self.resolve_type(&args.params[1]);
                let value_pos = self.pos(args.params[1].span());
                let value = self.container_argument(ContainerSlot::MapValue, value, value_pos);
                self.leave_container_context(saved_context);
                Some(Type::map(key, value))
            }
            Some(_) => {
                self.reject_subset(
                    RejectionSite::MapCopyTypeArgumentCount,
                    "`new Map` takes exactly 2 type argument(s)",
                    ident_pos,
                );
                return self.err_expr(pos);
            }
            None => None,
        };
        let arguments = call.arguments.as_slice();
        if let [argument] = arguments {
            if !matches!(argument, ast::Argument::SpreadElement(_)) {
                // Pair literals need tuple context before homogeneous array inference.
                if let ast::Expression::ArrayExpression(array) =
                    super::unparen_expr(crate::check::argument_expression(argument))
                {
                    if self.reject_map_pairs(array, declared.as_ref().or(ctx), fx, &pos) {
                        return self.err_expr(pos);
                    }
                }
                let diagnostics_before = self.diags.len();
                let mut source = self.check_expr(
                    crate::check::argument_expression(argument),
                    declared.as_ref(),
                    fx,
                );
                if self.apparent_type(&(source.ty)) == Type::Error
                    || self.diags.len() > diagnostics_before
                {
                    return self.err_expr(pos);
                }
                if matches!(self.apparent_type(&source.ty), Type::Nullable(_, _)) {
                    self.reject_subset(
                        if matches!(self.apparent_type(&source.ty), Type::Nullable(inner, _) if matches!(self.apparent_type(&inner), Type::Map(..))) { RejectionSite::MapCopyNullableSource } else { RejectionSite::MapCopyNullableNonMap },
                        format!(
                            "`{}` may be {}",
                            self.type_name(&source.ty),
                            if self.apparent_type(&source.ty).absence() == Some(crate::types::Absence::Undefined) { "undefined here; narrow with `!== undefined` first" } else { "null here; narrow with a null check first" }
                        ),
                        source.pos.clone(),
                    );
                    return self.err_expr(pos);
                }
                if matches!(self.apparent_type(&source.ty), Type::Map(_, _)) {
                    let ty = declared.unwrap_or_else(|| source.ty.clone());
                    self.require_expr_assignable(&mut source, &ty, fx, "the Map source");
                    return hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: hir::ExprKind::Call {
                            reference_writes: Vec::new(),
                            empty_removal: crate::hir::EmptyRemoval::Trap,
                            box_fill: false,
                            callee: Callee::Map(MapFn::New),
                            args: vec![source],
                        },
                        ty,
                        pos,
                    };
                }
            }
        }
        self.reject_api_form("Map", "new Map(iterable)", "new Map(iterable)", pos.clone());
        self.err_expr(pos)
    }

    fn reject_map_pairs(
        &mut self,
        array: &ast::ArrayExpression,
        context: Option<&Type>,
        fx: &mut FnCtx<'p>,
        pos: &Pos,
    ) -> bool {
        if !array.elements.iter().all(|element| !matches!(element, ast::ArrayExpressionElement::SpreadElement(_) | ast::ArrayExpressionElement::Elision(_)) && crate::check::array_element_expression(element).is_some_and(|element| matches!(super::unparen_expr(element), ast::Expression::ArrayExpression(pair) if pair.elements.len() == 2 && pair.elements.iter().all(|part| !matches!(part, ast::ArrayExpressionElement::SpreadElement(_) | ast::ArrayExpressionElement::Elision(_)))))) {
            return false;
        }
        let mut destinations = context.and_then(|ty| match self.apparent_type(ty) {
            Type::Map(key, value) => Some([*key, *value]),
            _ => None,
        });
        let infer = destinations.is_none();
        for element in array
            .elements
            .iter()
            .filter_map(crate::check::array_element_expression)
        {
            let ast::Expression::ArrayExpression(pair) = super::unparen_expr(element) else {
                return false;
            };
            let mut inferred = Vec::new();
            for (index, part) in pair
                .elements
                .iter()
                .filter_map(crate::check::array_element_expression)
                .enumerate()
            {
                let destination = destinations
                    .as_ref()
                    .filter(|_| !infer)
                    .map(|types| &types[index]);
                let before = self.diags.len();
                let value = self.check_storage_initializer(part, destination, fx);
                if self.diags.len() > before || self.apparent_type(&value.ty) == Type::Error {
                    return true;
                }
                if infer {
                    if let Some(types) = destinations.as_mut() {
                        if self.apparent_type(&types[index]) == Type::Null
                            && self.apparent_type(&value.ty) != Type::Null
                        {
                            types[index] = Type::nullable(value.ty.clone());
                        } else if self.apparent_type(&value.ty) == Type::Null
                            && self.apparent_type(&types[index]) != Type::Null
                            && !matches!(self.apparent_type(&types[index]), Type::Nullable(_, _))
                        {
                            types[index] = Type::nullable(types[index].clone());
                        }
                    }
                }
                if let Some(destination) = destinations.as_ref().map(|types| &types[index]) {
                    if !self.ts_nominal_assignable(&value.ty, destination) {
                        self.reject_subset(
                            RejectionSite::AssignmentTypeMismatch,
                            format!(
                                "type mismatch: the Map pair {} expects `{}`, got `{}`",
                                if index == 0 { "key" } else { "value" },
                                self.type_name(destination),
                                self.type_name(&value.ty),
                            ),
                            value.pos,
                        );
                        return true;
                    }
                }
                inferred.push(value.ty);
            }
            if destinations.is_none() {
                let mut types = inferred.into_iter();
                if let (Some(key), Some(value)) = (types.next(), types.next()) {
                    destinations = Some([key, value]);
                }
            }
        }
        self.reject_api_form("Map", "new Map(iterable)", "new Map(iterable)", pos.clone());
        true
    }
}
