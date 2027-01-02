//! Checks an arrow worker entry and builds the `Worker.spawn` call
//! (compiler.md §40.1, §362).

use oxc_ast::ast;
use oxc_span::GetSpan;

use super::entry::ContextKind;
use crate::check::rejection::RejectionSite;
use crate::check::{Checker, FnCtx};
use crate::diag::Pos;
use crate::hir::{self, Callee, ExprKind, WorkerFn};
use crate::types::{ClassId, Type};

/// The message of each entry shape site, for a named entry and for an arrow entry.
pub(super) const WORKER_ENTRY_SHAPE_MESSAGE: &str = "`Worker.spawn` requires a synchronous module-level function or an arrow with no capture assignable to `(inbox: Inbox<In>, outbox: Outbox<Out>) => void`; it calls the declared endpoint prefix and discards the result";

/// The arrow that the checker checks as a worker entry (compiler.md §362
/// rule 5). A lookup that crosses its frame is a capture.
#[derive(Debug, Clone)]
pub(crate) struct WorkerArrow {
    /// The span of the arrow.
    span: oxc_span::Span,
    /// The lambda identity that the body check gives the arrow.
    id: Option<hir::LambdaId>,
    /// The first capture in source order, and its position.
    first_capture: Option<(String, Pos)>,
}

impl<'p> Checker<'p> {
    /// Records the lambda identity of the arrow that is the active worker
    /// entry (compiler.md §362 rule 5).
    pub(in crate::check) fn note_worker_arrow_lambda(
        &mut self,
        span: oxc_span::Span,
        id: hir::LambdaId,
    ) {
        if let Some(arrow) = &mut self.worker_arrow {
            if arrow.span == span && arrow.id.is_none() {
                arrow.id = Some(id);
            }
        }
    }

    /// Whether a lookup that crosses the lambda frames `crossed` is a
    /// capture of the active worker entry arrow (compiler.md §362 rule 5).
    /// The first capture is recorded; the worker entry site reports it.
    pub(in crate::check) fn worker_arrow_capture(
        &mut self,
        crossed: &[Option<hir::LambdaId>],
        name: &str,
        pos: &Pos,
    ) -> bool {
        let Some(arrow) = &mut self.worker_arrow else {
            return false;
        };
        if arrow.id.is_none() || !crossed.contains(&arrow.id) {
            return false;
        }
        if arrow.first_capture.is_none() {
            arrow.first_capture = Some((name.to_owned(), pos.clone()));
        }
        true
    }

    /// The two explicit message types of a `Worker.spawn` call. `None`
    /// means a rejected type argument count.
    pub(super) fn worker_type_arguments(
        &mut self,
        c: &ast::CallExpression,
        pos: &Pos,
    ) -> Option<Option<(Type, Type)>> {
        let Some(type_args) = &c.type_arguments else {
            return Some(None);
        };
        if type_args.params.len() != 2 {
            self.reject_subset(
                RejectionSite::WorkerSpawnTypeArgumentCount,
                "`Worker.spawn` takes exactly two explicit type arguments",
                pos.clone(),
            );
            return None;
        }
        Some(Some((
            self.resolve_type(&type_args.params[0]),
            self.resolve_type(&type_args.params[1]),
        )))
    }

    /// The message classes of a worker, after the transfer check of
    /// compiler.md §40.1.
    pub(super) fn worker_message_classes(
        &mut self,
        input: &Type,
        output: &Type,
    ) -> Option<(ClassId, ClassId)> {
        let (Type::Class(input_id), Type::Class(output_id)) =
            (self.apparent_type(input), self.apparent_type(output))
        else {
            return None;
        };
        let mut valid = self.validate_message_class(input_id);
        if input_id != output_id {
            valid &= self.validate_message_class(output_id);
        }
        valid.then_some((input_id, output_id))
    }

    /// The `Worker.spawn` call of a checked entry function.
    pub(super) fn worker_spawn_call(
        &mut self,
        function: hir::Symbol,
        (input, output): (Type, Type),
        (input_id, output_id): (ClassId, ClassId),
        pos: Pos,
    ) -> hir::Expr {
        let worker_entry = hir::WorkerEntry {
            function,
            input: input_id,
            output: output_id,
        };
        let entry_index = self
            .worker_entries
            .iter()
            .position(|entry| entry == &worker_entry)
            .unwrap_or_else(|| {
                let index = self.worker_entries.len();
                self.worker_entries.push(worker_entry);
                index
            });
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Call {
                reference_writes: Vec::new(),
                empty_removal: crate::hir::EmptyRemoval::Trap,
                box_fill: false,
                callee: Callee::Worker(WorkerFn::Spawn(entry_index)),
                args: Vec::new(),
            },
            ty: Type::worker(input, output),
            pos,
        }
    }

    /// The site of an entry parameter whose type is not the endpoint of
    /// the place (compiler.md §339 rule 6, §362 rule 8).
    pub(super) fn worker_endpoint_site(&self, parameter: &Type) -> RejectionSite {
        match self.apparent_type(parameter) {
            Type::Inbox(_) | Type::Outbox(_) => RejectionSite::WorkerExplicitMessageIdentity,
            Type::Class(_) => RejectionSite::WorkerEntryStructuralEndpoints,
            _ => RejectionSite::WorkerEntryEndpointMismatch,
        }
    }

    /// Checks an arrow worker entry (compiler.md §362 rules 1–10) and
    /// registers it as a synthesized worker function.
    pub(super) fn check_worker_arrow(
        &mut self,
        c: &ast::CallExpression,
        arrow: &ast::ArrowFunctionExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let arrow_pos = self.pos(arrow.span);
        // compiler.md §362 rule 6.
        if arrow.r#async {
            self.reject_subset(
                RejectionSite::WorkerEntryAsync,
                "`Worker.spawn` entry must be synchronous; async worker entries are rejected",
                arrow_pos,
            );
            return self.err_expr(pos);
        }
        // compiler.md §362 rule 7: a type parameter is in scope.
        if !self.subst.is_empty() {
            self.reject_subset(
                RejectionSite::WorkerEntryGenericBody,
                "a `Worker.spawn` arrow entry in a generic function has no instance of its own; name a module-level function",
                arrow_pos,
            );
            return self.err_expr(pos);
        }
        let shape_message = WORKER_ENTRY_SHAPE_MESSAGE;
        let Some(explicit) = self.worker_type_arguments(c, &pos) else {
            return self.err_expr(pos);
        };
        // compiler.md §362 rule 4: with no type argument, both endpoint
        // parameters carry an annotation.
        if explicit.is_none()
            && (arrow.params.items.len() < 2
                || arrow.params.items[..2]
                    .iter()
                    .any(|parameter| parameter.type_annotation.is_none()))
        {
            self.reject_subset(RejectionSite::WorkerEntryShape, shape_message, arrow_pos);
            return self.err_expr(pos);
        }
        let place_parameters = explicit
            .as_ref()
            .map(|(input, output)| vec![Type::inbox(input.clone()), Type::outbox(output.clone())]);
        let saved_arrow = self.worker_arrow.replace(WorkerArrow {
            span: arrow.span,
            id: None,
            first_capture: None,
        });
        let saved_deciding = std::mem::replace(&mut self.deciding_type, false);
        // compiler.md §362 rule 3: the place gives the parameter types and
        // a `void` result.
        let mut value = self.check_lambda_with(
            arrow,
            place_parameters.as_deref(),
            (Some(&Type::Void), ContextKind::Contextual),
            None,
            fx,
            arrow_pos.clone(),
        );
        self.deciding_type = saved_deciding;
        let arrow_state = std::mem::replace(&mut self.worker_arrow, saved_arrow);
        // compiler.md §362 rule 5: the first capture in source order.
        let lambda_capture = match &value.kind {
            hir::ExprKind::Lambda { captures, .. } => captures
                .first()
                .map(|capture| (capture.name.clone(), arrow_pos.clone())),
            _ => None,
        };
        if let Some((name, capture_pos)) = arrow_state
            .and_then(|arrow| arrow.first_capture)
            .or(lambda_capture)
        {
            self.reject_subset(
                RejectionSite::WorkerEntryCapture,
                format!("`Worker.spawn` entry captures `{name}`; a worker runs in a Context of its own and cannot read a local of the function that spawns it"),
                capture_pos,
            );
            return self.err_expr(pos);
        }
        if self.apparent_type(&value.ty) == Type::Error {
            return self.err_expr(pos);
        }
        let hir::ExprKind::Lambda { params, .. } = &value.kind else {
            return self.err_expr(pos);
        };
        let parameters: Vec<Type> = params.iter().map(|p| p.ty.clone()).collect();
        if parameters.len() > 2 {
            self.reject_subset(
                RejectionSite::WorkerEntryParameterCount,
                shape_message,
                arrow_pos,
            );
            return self.err_expr(pos);
        }
        // compiler.md §362 rule 2: the annotations give the message types
        // of a call with no type argument.
        let (input, output) = match explicit {
            Some(explicit) => explicit,
            None => match (
                parameters.first().map(|ty| self.apparent_type(ty)),
                parameters.get(1).map(|ty| self.apparent_type(ty)),
            ) {
                (Some(Type::Inbox(input)), Some(Type::Outbox(output))) => (*input, *output),
                _ => {
                    let first_is_inbox = parameters
                        .first()
                        .is_some_and(|ty| matches!(self.apparent_type(ty), Type::Inbox(_)));
                    let wrong = if first_is_inbox {
                        parameters.get(1)
                    } else {
                        parameters.first()
                    };
                    let site = match wrong.map(|ty| self.apparent_type(ty)) {
                        Some(Type::Class(_)) => RejectionSite::WorkerEntryStructuralEndpoints,
                        _ => RejectionSite::WorkerEntryEndpointMismatch,
                    };
                    self.reject_subset(site, shape_message, arrow_pos);
                    return self.err_expr(pos);
                }
            },
        };
        // compiler.md §362 rule 8: an annotation keeps the identity check.
        for (index, parameter) in parameters.iter().enumerate() {
            let expected = if index == 0 {
                Type::inbox(input.clone())
            } else {
                Type::outbox(output.clone())
            };
            if self.apparent_type(parameter) != expected {
                let site = self.worker_endpoint_site(parameter);
                let message = if site == RejectionSite::WorkerExplicitMessageIdentity {
                    "`Worker.spawn` type arguments must exactly match its entry's Inbox/Outbox message classes"
                } else {
                    shape_message
                };
                let parameter_pos = arrow
                    .params
                    .items
                    .get(index)
                    .map_or_else(|| arrow_pos.clone(), |p| self.pos(p.span()));
                self.reject_subset(site, message, parameter_pos);
                return self.err_expr(pos);
            }
        }
        let Some(classes) = self.worker_message_classes(&input, &output) else {
            return self.err_expr(pos);
        };
        let place = Type::func(
            vec![Type::inbox(input.clone()), Type::outbox(output.clone())],
            Type::Void,
        );
        self.require_expr_assignable(&mut value, &place, fx, "the worker entry");
        // compiler.md §362 rule 10: each arrow is one worker function.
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
        let symbol = hir::Symbol::from_full_text(format!("[[worker-arrow#{}]]", id.0));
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
            pos: arrow_pos,
        });
        self.worker_spawn_call(symbol, (input, output), classes, pos)
    }
}
