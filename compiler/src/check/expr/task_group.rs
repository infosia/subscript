//! Task groups have one lexical owner and synchronous borrows (§170).

use super::*;
use crate::check::{rejection::RejectionSite, FnCtx, ParamSig};
use crate::hir::TaskGroupOperation as G;

impl<'p> Checker<'p> {
    pub(in crate::check) fn annotation_has_task_group(ty: &ast::TSType) -> bool {
        match ty {
            ast::TSType::TSTypeReference(reference) => {
                matches!(&reference.type_name,
                ast::TSTypeName::IdentifierReference(id) if id.name.as_ref() == "TaskGroup")
                    || reference.type_arguments.as_ref().is_some_and(|params| {
                        params
                            .params
                            .iter()
                            .any(|ty| Self::annotation_has_task_group(ty))
                    })
            }
            ast::TSType::TSArrayType(array) => Self::annotation_has_task_group(&array.element_type),
            ast::TSType::TSParenthesizedType(paren) => {
                Self::annotation_has_task_group(&paren.type_annotation)
            }
            ast::TSType::TSUnionType(union) => {
                union.types.iter().any(Self::annotation_has_task_group)
            }
            ast::TSType::TSIntersectionType(intersection) => intersection
                .types
                .iter()
                .any(Self::annotation_has_task_group),
            _ => false,
        }
    }

    pub(super) fn check_task_group_new(
        &mut self,
        new: &ast::NewExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        if fx.frames.iter().any(|frame| frame.is_generator) {
            self.reject_subset(
                RejectionSite::TaskGroupGeneratorBody,
                "TaskGroup is not allowed in a generator body",
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        if !self.task_group_local {
            self.reject_subset(
                RejectionSite::TaskGroupPosition,
                "new TaskGroup() requires one const local",
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        if new.type_arguments.is_some() || !new.arguments.is_empty() {
            self.reject_subset(
                RejectionSite::ReferenceConstructorArgumentCount,
                "TaskGroup requires zero arguments",
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let origin = fx.register_async_origin(pos.clone());
        fx.group_origins.insert(origin);
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: hir::ExprKind::TaskGroup {
                operation: G::Create,
                args: Vec::new(),
                origin: Some(origin),
            },
            ty: Type::TaskGroup,
            pos,
        }
    }

    pub(super) fn check_task_group_method(
        &mut self,
        receiver: hir::Expr,
        name: &str,
        call: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let (operation, params, ty) = match name {
            "add" => (
                G::Add,
                vec![ParamSig::positional(Type::async_handle(Type::Void))],
                Type::Void,
            ),
            "join" => (G::Join, Vec::new(), Type::async_handle(Type::Void)),
            _ => {
                self.reject_subset(
                    RejectionSite::TaskGroupUnsupported,
                    format!("TaskGroup has no method `{name}`"),
                    pos.clone(),
                );
                return self.err_expr(pos);
            }
        };
        if call.type_arguments.is_some() {
            self.reject_subset(
                RejectionSite::NonGenericStaticMethodTypeArguments,
                "TaskGroup methods take no type arguments",
                pos.clone(),
            );
        }
        let mut args = vec![receiver.clone()];
        args.extend(self.check_args(
            RejectionSite::ContextMethodArgumentCount,
            &params,
            &call.arguments,
            fx,
            &pos,
            name,
        ));
        let origin = if operation == G::Join {
            fx.handle_async_origins(&self.expr_async_origins(&receiver, fx));
            Some(fx.register_async_origin(pos.clone()))
        } else {
            None
        };
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: hir::ExprKind::TaskGroup {
                operation,
                args,
                origin,
            },
            ty,
            pos,
        }
    }
}
