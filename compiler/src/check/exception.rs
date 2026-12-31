//! The exception surface of `compiler.md` §115.1–§115.3: the Error
//! classes, `throw`, `try`/`catch`, the catch binding, and `instanceof`.
//!
//! The Error classes share one layout, so the checker
//! builds one reference class for the seven names. A hidden `u32` kind tag
//! precedes the `name` and `message` fields, and `instanceof` reads the tag
//! (§115.1 rule 3). The seven names are one static type: TypeScript reads
//! the seven `lib.es5.d.ts` interfaces as one shape, so an assignment
//! between two of them is `tsc`-clean in both directions.

use super::FactSet;
use crate::check::rejection::RejectionSite;
use std::collections::HashSet;

use super::argument_expression;
use oxc_ast::ast;
use oxc_span::GetSpan;

use crate::diag::Pos;
use crate::hir::{self, BinOp, ExprKind, ERROR_KIND_FIELD};
use crate::types::{ClassId, Type};

use super::{Checker, FnCtx, Local};

/// Only jumps to targets outside this try run its finalizer. Targets created
/// within the try consume their own edges before the finalizer is checked.
struct FinalizerJumpMark {
    loops: Vec<(usize, usize)>,
    switches: Vec<usize>,
    returns: usize,
}

enum FinalizerJumpTarget {
    Break(usize),
    Continue(usize),
    Switch(usize),
    Return,
}

impl FinalizerJumpMark {
    fn new(fx: &FnCtx<'_>) -> Self {
        Self {
            returns: fx
                .frames
                .last()
                .map_or(0, |frame| frame.null_exits.returns.len()),
            loops: fx
                .loop_break_facts
                .iter()
                .map(|(_, breaks, continues)| (breaks.len(), continues.len()))
                .collect(),
            switches: fx
                .switch_break_facts
                .iter()
                .map(|(_, edges)| edges.len())
                .collect(),
        }
    }

    fn take(self, fx: &mut FnCtx<'_>) -> Vec<(FinalizerJumpTarget, super::LoopEdge)> {
        let mut pending = Vec::new();
        for (index, (breaks, continues)) in self.loops.into_iter().enumerate() {
            let (_, break_edges, continue_edges) = &mut fx.loop_break_facts[index];
            pending.extend(
                break_edges
                    .drain(breaks..)
                    .map(|edge| (FinalizerJumpTarget::Break(index), edge)),
            );
            pending.extend(
                continue_edges
                    .drain(continues..)
                    .map(|edge| (FinalizerJumpTarget::Continue(index), edge)),
            );
        }
        for (index, start) in self.switches.into_iter().enumerate() {
            pending.extend(
                fx.switch_break_facts[index]
                    .1
                    .drain(start..)
                    .map(|edge| (FinalizerJumpTarget::Switch(index), edge)),
            );
        }
        if let Some(frame) = fx.frames.last_mut() {
            pending.extend(
                frame
                    .null_exits
                    .returns
                    .drain(self.returns..)
                    .map(|edge| (FinalizerJumpTarget::Return, edge)),
            );
        }
        pending
    }
}

/// The class names and stable tags of the Error family (stdlib.md §19.1).
pub(crate) const ERROR_CLASSES: &[&str] = &[
    "Error",
    "SyntaxError",
    "TypeError",
    "RangeError",
    "ReferenceError",
    "EvalError",
    "URIError",
];

/// One index into the Error class table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ErrorKind(usize);

impl ErrorKind {
    pub(crate) fn from_name(name: &str) -> Option<Self> {
        ERROR_CLASSES
            .iter()
            .position(|candidate| *candidate == name)
            .map(Self)
    }

    fn tag(self) -> i64 {
        self.0 as i64
    }
    fn name(self) -> &'static str {
        ERROR_CLASSES[self.0]
    }
}

/// The value that an `instanceof` test narrows in its true branch, when
/// `condition` is one (§115.3 rule 5).
pub(crate) fn instanceof_narrowed_value(condition: &hir::Expr) -> Option<&hir::Expr> {
    let ExprKind::Binary {
        op: BinOp::Eq | BinOp::Lt,
        left,
        ..
    } = &condition.kind
    else {
        return None;
    };
    let ExprKind::Field { obj, name } = &left.kind else {
        return None;
    };
    if name != ERROR_KIND_FIELD {
        return None;
    }
    Some(obj)
}

fn local_expr(name: &str, ty: Type, pos: Pos) -> hir::Expr {
    hir::Expr {
        source_end: 0,
        pending_work: None,
        kind: ExprKind::Local(name.to_string(), ty.clone(), false),
        ty,
        pos,
    }
}

fn this_field_store(class: ClassId, field: &str, ty: Type, pos: &Pos) -> hir::Stmt {
    hir::Stmt::Expr(hir::Expr {
        source_end: 0,
        pending_work: None,
        kind: ExprKind::Assign {
            update: None,
            op: None,
            target: Box::new(hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Field {
                    obj: Box::new(hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::This,
                        ty: Type::Class(class),
                        pos: pos.clone(),
                    }),
                    name: field.to_string(),
                },
                ty: ty.clone(),
                pos: pos.clone(),
            }),
            value: Box::new(local_expr(field_parameter(field), ty.clone(), pos.clone())),
        },
        ty,
        pos: pos.clone(),
    })
}

fn field_parameter(field: &str) -> &str {
    if field == ERROR_KIND_FIELD {
        "kind"
    } else {
        field
    }
}

impl<'p> Checker<'p> {
    /// Declares the shared Error-family layout (compiler.md §119.1 rule 6).
    pub(crate) fn declare_error_class(&mut self) -> ClassId {
        let pos = &Pos::new("", 0, 0);
        let id = self.new_class("Error", false, false, None, pos.clone());
        let field = |name: &str, ty: Type| hir::Field {
            written_non_null: false,
            name: name.to_string(),
            ty,
            is_defaulted: false,
            is_absence_capable: false,
            init: None,
            foreign_provenance: None,
            pos: pos.clone(),
        };
        self.classes[id.0].fields = vec![
            field(ERROR_KIND_FIELD, Type::U32),
            field("name", Type::Str),
            field("message", Type::Str),
        ];
        let parameter = |name: &str, ty: Type| hir::Param {
            optional: false,
            escape_kind: crate::hir::EscapeKind::None,
            default_can_raise: false,
            name: name.to_string(),
            ty,
            default: None,
            foreign_provenance: None,
            pos: pos.clone(),
        };
        self.classes[id.0].ctor = Some(hir::Function {
            position_source: crate::hir::PositionSource::Own,
            synthesized_helper: false,
            symbol: hir::Symbol::from_full_text("constructor"),
            name: "constructor".to_string(),
            can_raise: false,
            exported: false,
            is_generator: false,
            is_async: false,
            params: vec![
                parameter("kind", Type::U32),
                parameter("name", Type::Str),
                parameter("message", Type::Str),
            ],
            ret: Type::Void,
            body: vec![
                this_field_store(id, ERROR_KIND_FIELD, Type::U32, pos),
                this_field_store(id, "name", Type::Str, pos),
                this_field_store(id, "message", Type::Str, pos),
            ],
            pos: pos.clone(),
        });
        id
    }

    /// Whether an ambient Error-family name is visible here: no local and
    /// no program declaration shadows it.
    pub(crate) fn error_name_is_ambient(&self, name: &str, fx: &FnCtx<'p>) -> bool {
        ErrorKind::from_name(name).is_some() && self.ambient_visible(name, fx)
    }

    /// Whether `ty` is the Error class.
    pub(crate) fn is_error_type(&self, ty: &Type) -> bool {
        matches!(self.apparent_type(ty), Type::Class(id) if id == self.error_class)
    }

    /// Whether `ty` is the Error class or holds it at any depth: as an
    /// array element, a nullable, or a field of a class that it reaches.
    /// The Error classes are not JSON types (§115.1 rule 6).
    pub(crate) fn type_holds_error(&mut self, ty: &Type) -> bool {
        fn visit(checker: &mut Checker<'_>, ty: &Type, seen: &mut HashSet<ClassId>) -> bool {
            if checker.is_error_type(ty) {
                return true;
            }
            match &checker.apparent_type(ty) {
                Type::Array(element)
                | Type::FixedArray(element, _)
                | Type::Nullable(element, _) => visit(checker, element, seen),
                Type::Class(id) => {
                    if !seen.insert(*id) {
                        return false;
                    }
                    checker
                        .classes
                        .get(id.0)
                        .map(|class| crate::check::initializer::field_inputs(&class.fields))
                        .is_some_and(|fields| {
                            fields.iter().fold(false, |found, field| {
                                let field_ty = checker.field_type(*id, field);
                                visit(checker, &field_ty, seen) || found
                            })
                        })
                }
                _ => false,
            }
        }
        visit(self, ty, &mut HashSet::new())
    }

    /// Constructs an Error-family object with an optional message.
    /// (§115.1 rule 2).
    pub(crate) fn check_error_new(
        &mut self,
        name: &str,
        n: &ast::NewExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let Some(kind) = ErrorKind::from_name(name) else {
            return self.err_expr(pos);
        };
        if n.type_arguments.is_some() {
            self.reject_subset(
                RejectionSite::ErrorConstructorTypeArguments,
                format!("`{name}` is not generic"),
                pos.clone(),
            );
        }
        let arguments: &[ast::Argument] = &n.arguments;
        let message = match arguments {
            [] => hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Str(String::new()),
                ty: Type::Str,
                pos: pos.clone(),
            },
            [argument] if !argument.is_spread() => {
                let mut message =
                    self.check_expr(argument_expression(argument), Some(&Type::Str), fx);
                self.convert_string_operand(
                    &mut message,
                    super::string_operand::StringOperand::Place(&Type::Str),
                );
                if !matches!(self.apparent_type(&message.ty), Type::Str | Type::Error) {
                    let found = self.type_name(&message.ty);
                    self.reject_subset(
                        RejectionSite::ErrorMessageType,
                        format!("the `{name}` message must be a `string`, got `{found}`"),
                        message.pos.clone(),
                    );
                }
                message
            }
            _ => {
                self.reject_subset(
                    RejectionSite::ErrorConstructorArguments,
                    format!("`new {name}` takes one `string` message argument"),
                    pos.clone(),
                );
                return self.err_expr(pos);
            }
        };
        self.error_new(kind, message, pos)
    }

    /// The construction of one Error-family object with `message`.
    pub(crate) fn error_new(&mut self, kind: ErrorKind, message: hir::Expr, pos: Pos) -> hir::Expr {
        let class = self.error_class;
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::New {
                class,
                args: vec![
                    hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Int(kind.tag()),
                        ty: Type::U32,
                        pos: pos.clone(),
                    },
                    hir::Expr {
                        source_end: 0,
                        pending_work: None,
                        kind: ExprKind::Str(kind.name().to_string()),
                        ty: Type::Str,
                        pos: pos.clone(),
                    },
                    message,
                ],
            },
            ty: Type::Class(class),
            pos,
        }
    }

    /// A call of an Error-family name without `new` (§115.1 rule 2).
    pub(crate) fn reject_error_call(&mut self, name: &str, pos: Pos) -> hir::Expr {
        self.reject_subset(RejectionSite::ErrorCallWithoutNew, format!("`{name}` is constructed with `new {name}(message)`; a call without `new` is rejected"), pos.clone());
        self.err_expr(pos)
    }

    /// The caught binding that `expr` names, before a narrowing test.
    fn caught_operand(&mut self, expr: &ast::Expression, fx: &mut FnCtx<'p>) -> Option<hir::Expr> {
        let mut expr = expr;
        while let ast::Expression::ParenthesizedExpression(paren) = expr {
            expr = &paren.expression;
        }
        let ast::Expression::Identifier(id) = expr else {
            return None;
        };
        let name = id.name.to_string();
        // Peek without diagnostics: the scope that owns the name decides.
        let caught = fx
            .scopes
            .iter()
            .rev()
            .find(|scope| scope.vars.contains_key(&name) || scope.pending.contains(&name))
            .and_then(|scope| scope.vars.get(&name))
            .is_some_and(|local| local.caught);
        if !caught {
            return None;
        }
        let pos = self.pos(id.span);
        let local = self.lookup_local(&name, &pos, fx)?;
        Some(local_expr(&name, local.ty, pos))
    }

    /// Rejects a property access on an unnarrowed catch binding.
    pub(super) fn reject_caught_property(
        &mut self,
        receiver: &ast::Expression,
        fx: &FnCtx<'p>,
    ) -> bool {
        let mut receiver = receiver;
        while let ast::Expression::ParenthesizedExpression(paren) = receiver {
            receiver = &paren.expression;
        }
        let ast::Expression::Identifier(id) = receiver else {
            return false;
        };
        let name = id.name.as_ref();
        let Some(local) = fx
            .scopes
            .iter()
            .rev()
            .find(|scope| scope.vars.contains_key(name) || scope.pending.contains(name))
            .and_then(|scope| scope.vars.get(name))
        else {
            return false;
        };
        self.reject_caught_read(name, local, &self.pos(id.span), fx, true)
    }

    /// Reports a read of an unnarrowed catch binding (§115.3 rule 4).
    /// Answers true when the read is rejected.
    pub(crate) fn reject_caught_read(
        &mut self,
        name: &str,
        local: &Local,
        pos: &Pos,
        fx: &FnCtx<'p>,
        property: bool,
    ) -> bool {
        if !local.caught
            || fx
                .narrowed
                .get(name)
                .is_some_and(|fact| fact.narrows_type())
        {
            return false;
        }
        self.reject_subset(
            if property {
                RejectionSite::CatchBindingUnnarrowedProperty
            } else {
                RejectionSite::CatchBindingUnnarrowedUse
            },
            format!(
                "the catch binding `{name}` is used outside `instanceof` and `throw`; \
                 narrow it first with `{name} instanceof Error`"
            ),
            pos.clone(),
        );
        true
    }

    /// `throw expr` (§115.2).
    pub(super) fn check_throw(
        &mut self,
        t: &ast::ThrowStatement,
        fx: &mut FnCtx<'p>,
        out: &mut Vec<hir::Stmt>,
    ) -> bool {
        let pos = self.pos(t.span);
        let value = match self.caught_operand(&t.argument, fx) {
            Some(caught) => caught,
            None => {
                let value = self.check_expr(&t.argument, None, fx);
                if !matches!(self.apparent_type(&value.ty), Type::Error)
                    && !self.is_error_type(&value.ty)
                {
                    let found = self.type_name(&value.ty);
                    self.reject_subset(
                        RejectionSite::ThrowOperandNotErrorFamily,
                        format!(
                            "`throw` requires an Error-family object; \
                             this operand has type `{found}`"
                        ),
                        pos.clone(),
                    );
                }
                value
            }
        };
        out.push(hir::Stmt::Throw { value, pos });
        true
    }

    /// `try { … } catch (e) { … }` (§115.3).
    pub(super) fn check_try(
        &mut self,
        t: &ast::TryStatement,
        fx: &mut FnCtx<'p>,
        out: &mut Vec<hir::Stmt>,
    ) -> bool {
        let pos = self.pos(t.span);
        let jump_mark = t.finalizer.as_ref().map(|_| FinalizerJumpMark::new(fx));
        if t.handler.is_none() {
            let base = fx.narrowed.clone();
            let notes = fx.ended_shared_narrowing.clone();
            let (body, _) = self.check_block(&t.block.body, fx);
            let normal = super::fallthrough::sequence_can_fall_through(&body).then(|| fx.clone());
            let effects = self.body_narrowing_effects(&body, fx, &base, &notes);
            fx.narrowed = base;
            let body_finally = fx.finally_ended_narrowing.clone();
            if let Some(effects) = &effects {
                self.apply_narrowing_effects(effects, fx);
            }
            // This summary replaces live facts; it does not execute the stores again.
            fx.finally_ended_narrowing = body_finally;
            let finalizer = t
                .finalizer
                .as_ref()
                .zip(jump_mark)
                .map(|(block, mark)| self.check_finalizer(block, mark, fx));
            if let Some(body) = &finalizer {
                self.join_finalizer_normal_ends(body, normal.into_iter().collect(), fx);
            }
            out.push(hir::Stmt::Using {
                bindings: Vec::new(),
                body,
                finalizer,
                pos,
            });
            return !super::fallthrough::sequence_can_fall_through(&out[out.len() - 1..]);
        }
        let Some(handler) = &t.handler else {
            return false;
        };
        let mut note_paths = fx.narrowing_note_paths();
        let base = fx.narrowed.clone();
        let initial_finally = fx.finally_ended_narrowing.clone();
        let initial_notes = fx.ended_shared_narrowing.clone();
        let (body, _) = self.check_block(&t.block.body, fx);
        let body_finally = fx.finally_ended_narrowing.clone();
        let body_context = fx.clone();
        let body_facts = fx.narrowed.clone();
        let mut body_notes = fx.ended_shared_narrowing.clone();
        let effects = self.body_narrowing_effects(&body, fx, &base, &initial_notes);
        fx.finally_ended_narrowing = initial_finally;
        fx.ended_shared_narrowing = initial_notes;
        fx.narrowed = base.clone();
        if let Some(effects) = &effects {
            self.apply_narrowing_effects(effects, fx);
        }
        let binding = self.catch_binding(handler);
        let class = self.error_class;
        fx.scopes.push(Default::default());
        if let Some((name, binding_pos)) = &binding {
            self.declare_local(
                name,
                Local {
                    annotated: false,
                    ty: Type::Class(class),
                    mutable: false,
                    async_origins: Default::default(),
                    caught: true,
                    function_value_required: None,
                    assignment: Default::default(),
                },
                binding_pos.clone(),
                fx,
            );
        }
        let (handler_body, _) = self.check_block(&handler.body.body, fx);
        fx.pop_scope();
        let handler_context = fx.clone();
        let handler_facts = fx.narrowed.clone();
        let body_terminates = !super::fallthrough::sequence_can_fall_through(&body);
        let handler_terminates = !super::fallthrough::sequence_can_fall_through(&handler_body);
        let body_possible: HashSet<_> = body_facts.union(&body_notes).cloned().collect();
        let handler_possible: HashSet<_> = handler_facts
            .union(&fx.ended_shared_narrowing)
            .cloned()
            .collect();
        if body_terminates {
            note_paths.extend_facts(handler_possible);
        } else if handler_terminates {
            note_paths.extend_facts(body_possible);
        } else {
            note_paths.extend_facts(body_possible.intersection(&handler_possible).cloned());
        }
        if !handler_terminates {
            // A nullable store can reach the handler before a later restoration or call.
            body_notes.retain(|key| {
                handler_facts.contains(key)
                    || effects
                        .as_ref()
                        .is_none_or(|effects| !effects.nullable_store_ends(key))
            });
        }
        if !body_terminates && !handler_terminates {
            fx.merge_finally_causes(&body_finally, &body_facts);
        }
        fx.narrowed = if body_terminates {
            handler_facts
        } else if handler_terminates {
            body_facts
        } else {
            body_facts.intersection(&handler_facts).cloned().collect()
        };
        if !body_terminates && handler_terminates {
            fx.finally_ended_narrowing = body_finally;
        }
        fx.ended_shared_narrowing.extend_facts(body_notes);
        fx.finish_narrowing_join(&note_paths);
        let statement = hir::Stmt::Try {
            body,
            binding: binding.map(|(name, _)| (name, Type::Class(class))),
            handler: handler_body,
            pos: pos.clone(),
        };
        if let (Some(block), Some(mark)) = (&t.finalizer, jump_mark) {
            // Every exit reaches the finalizer, including a terminating catch.
            let notes = fx.ended_shared_narrowing.clone();
            let effects =
                self.body_narrowing_effects(std::slice::from_ref(&statement), fx, &base, &notes);
            fx.narrowed = base.clone();
            let joined_finally = fx.finally_ended_narrowing.clone();
            if let Some(effects) = &effects {
                self.apply_narrowing_effects(effects, fx);
            }
            fx.finally_ended_narrowing = joined_finally;
            let finalizer = self.check_finalizer(block, mark, fx);
            let mut normal = Vec::new();
            if !body_terminates {
                normal.push(body_context);
            }
            if !handler_terminates {
                normal.push(handler_context);
            }
            self.join_finalizer_normal_ends(&finalizer, normal, fx);
            out.push(hir::Stmt::Using {
                bindings: Vec::new(),
                body: vec![statement],
                finalizer: Some(finalizer),
                pos,
            });
        } else {
            out.push(statement);
        }
        !super::fallthrough::sequence_can_fall_through(&out[out.len() - 1..])
    }

    /// compiler.md §401 rules 1a and 3: apply the summary to each normal end.
    fn join_finalizer_normal_ends(
        &mut self,
        body: &[hir::Stmt],
        normal: Vec<FnCtx<'p>>,
        fx: &mut FnCtx<'p>,
    ) {
        if !super::fallthrough::sequence_can_fall_through(body) {
            return;
        }
        let mut incoming = fx.narrowed.clone();
        let mut notes = fx.ended_shared_narrowing.clone();
        for context in &normal {
            incoming.extend_facts(context.narrowed.clone());
            notes.extend_facts(context.ended_shared_narrowing.clone());
        }
        let effects = self.body_narrowing_effects(body, fx, &incoming, &notes);
        let mut edges = Vec::new();
        for mut context in normal {
            if let Some(effects) = &effects {
                self.apply_narrowing_effects(effects, &mut context);
            }
            context.narrowed.extend_facts(fx.narrowed.clone());
            edges.push(Self::flow_edge_leaving_scopes(
                &context,
                context.scopes.len(),
            ));
        }
        if !edges.is_empty() {
            Self::join_flow_edges(fx, edges);
        }
    }

    /// Hold outgoing edges until this finalizer has run, so an enclosing try
    /// sees the inner finalizer's result before applying its own (§315 rule 1a).
    fn check_finalizer(
        &mut self,
        block: &ast::BlockStatement,
        mark: FinalizerJumpMark,
        fx: &mut FnCtx<'p>,
    ) -> Vec<hir::Stmt> {
        #[cfg(test)]
        super::body_check_cost::record_finalizer();
        let pending = mark.take(fx);
        for (_, edge) in &pending {
            // Facts used while checking the finalizer must hold on every entry.
            fx.merge_finally_causes(&edge.finally_ended, &edge.facts);
            fx.narrowed.retain(|fact| edge.facts.contains(fact));
            fx.ended_shared_narrowing.extend_facts(edge.notes.clone());
        }
        let incoming = fx.narrowed.clone();
        let notes = fx.ended_shared_narrowing.clone();
        // compiler.md §397 rule 2: this finalizer does not run itself again.
        if let Some(frame) = fx.frames.last_mut() {
            frame.null_exits.finalizer_depth -= 1;
        }
        let (body, terminates) = self.check_block(&block.body, fx);
        if !terminates && !pending.is_empty() {
            let mut edge_facts = incoming;
            for (_, edge) in &pending {
                edge_facts.extend_facts(edge.facts.clone());
                edge_facts.extend_facts(edge.notes.clone());
            }
            let effects = self.body_narrowing_effects(&body, fx, &edge_facts, &notes);
            for (target, edge) in pending {
                if matches!(target, FinalizerJumpTarget::Return) {
                    // compiler.md §397 rule 2a: use the checked finalizer exit.
                    fx.collect_null_exit();
                    continue;
                }
                let mut edge_fx = fx.clone();
                let before = edge.facts.clone();
                let prior_causes = edge.finally_ended.clone();
                edge_fx.finally_ended_narrowing = edge.finally_ended;
                edge_fx.narrowed = edge.facts;
                edge_fx.ended_shared_narrowing = edge.notes;
                if let Some(effects) = &effects {
                    self.apply_narrowing_effects(effects, &mut edge_fx);
                }
                // A finalizer only ends facts on a held jump edge.
                edge_fx.narrowed.extend_facts(
                    before
                        .iter()
                        .filter(|fact| {
                            fact.narrows_type()
                                && !fact.shared
                                && !fact.contains('.')
                                && effects
                                    .as_ref()
                                    .is_none_or(|effects| !effects.nullable_store_ends(fact))
                        })
                        .cloned(),
                );
                for fact in &*before {
                    if fact.narrows_type()
                        && !fact.shared
                        && !fact.contains('.')
                        && !edge_fx.narrowed.contains(fact)
                        && effects
                            .as_ref()
                            .is_some_and(|effects| effects.nullable_store_ends(fact))
                    {
                        edge_fx
                            .finally_ended_narrowing
                            .insert((fact.key.clone(), fx.path_scope(&fact.key)));
                    }
                }
                for (path, scope) in &*prior_causes {
                    if !edge_fx.narrowed.contains(path) {
                        edge_fx
                            .finally_ended_narrowing
                            .insert((path.clone(), *scope));
                    }
                }
                let edge = super::LoopEdge {
                    facts: edge_fx.narrowed,
                    notes: edge_fx.ended_shared_narrowing,
                    finally_ended: edge_fx.finally_ended_narrowing,
                };
                match target {
                    FinalizerJumpTarget::Break(index) => fx.loop_break_facts[index].1.push(edge),
                    FinalizerJumpTarget::Continue(index) => fx.loop_break_facts[index].2.push(edge),
                    FinalizerJumpTarget::Switch(index) => fx.switch_break_facts[index].1.push(edge),
                    FinalizerJumpTarget::Return => {}
                }
            }
        }
        if let Some(frame) = fx.frames.last_mut() {
            frame.null_exits.finalizer_depth += 1;
        }
        body
    }

    /// Checks one block in its own scope.
    fn check_block(
        &mut self,
        statements: &[ast::Statement],
        fx: &mut FnCtx<'p>,
    ) -> (Vec<hir::Stmt>, bool) {
        let reachable = fx.flow_reachable;
        fx.scopes.push(Default::default());
        self.reserve_block_declarations(statements, fx);
        let mut body = Vec::new();
        for statement in statements {
            self.check_stmt(statement, fx, &mut body);
        }
        let terminates = !super::fallthrough::sequence_can_fall_through(&body);
        self.end_scope_narrowing(fx);
        fx.pop_scope();
        fx.flow_reachable = reachable;
        (body, terminates)
    }

    /// The catch binding name and position (§115.3 rule 1).
    fn catch_binding(&mut self, handler: &ast::CatchClause) -> Option<(String, Pos)> {
        let param = handler.param.as_ref()?;
        let ast::BindingPattern::BindingIdentifier(binding) = &param.pattern else {
            let any_annotation = param.type_annotation.as_ref().is_some_and(|annotation| {
                matches!(annotation.type_annotation, ast::TSType::TSAnyKeyword(_))
            });
            self.reject_subset(if any_annotation { RejectionSite::CatchBindingPattern } else { RejectionSite::CatchBindingPatternWithoutAny }, "a catch binding is one name; a binding pattern is not in the decided exception surface", self.pos(param.span));
            return None;
        };
        let pos = self.pos(binding.span);
        if let Some(annotation) = &param.type_annotation {
            let unknown = matches!(
                &annotation.type_annotation,
                ast::TSType::TSUnknownKeyword(_)
            );
            if !unknown {
                self.reject_subset(
                    if matches!(&annotation.type_annotation, ast::TSType::TSAnyKeyword(_)) {
                        RejectionSite::CatchBindingAnnotation
                    } else {
                        RejectionSite::CatchBindingInvalidAnnotation
                    },
                    "a catch binding annotation other than `unknown` is rejected; \
                     write `catch (e)` or `catch (e: unknown)`",
                    self.pos(binding.span()),
                );
            }
        }
        Some((binding.name.to_string(), pos))
    }

    /// `value instanceof C` (§115.3 rule 5).
    pub(crate) fn check_instanceof(
        &mut self,
        b: &ast::BinaryExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let mut right: &ast::Expression = &b.right;
        while let ast::Expression::ParenthesizedExpression(paren) = right {
            right = &paren.expression;
        }
        // A type-only import binding as the right operand is a value use
        // (compiler.md §134 rule 2): its S100 is the only diagnostic.
        if let ast::Expression::Identifier(id) = right {
            let name = id.name.as_ref();
            let type_only = !fx.owns_local_name(name)
                && self
                    .scope_binding(name)
                    .is_some_and(|binding| binding.type_only);
            if type_only {
                let right_pos = self.pos(id.span);
                self.scope_item(name, &right_pos, fx);
                if self.caught_operand(&b.left, fx).is_none() {
                    self.check_expr(&b.left, None, fx);
                }
                return self.err_expr(pos);
            }
        }
        let kind = match right {
            ast::Expression::Identifier(id) if self.error_name_is_ambient(id.name.as_ref(), fx) => {
                ErrorKind::from_name(id.name.as_ref())
            }
            _ => None,
        };
        let Some(kind) = kind else {
            self.reject_subset(
                if matches!(right, ast::Expression::Identifier(id) if matches!(self.peek_scope_item(id.name.as_ref()), Some(super::ScopeItem::Class(_) | super::ScopeItem::GenericClass(_) | super::ScopeItem::Func(_)))) { RejectionSite::InstanceofRightNotErrorFamily } else { RejectionSite::InstanceofRightNotClass },
                "`instanceof` requires an Error-family class as its right operand",
                pos.clone(),
            );
            return self.err_expr(pos);
        };
        let class = self.error_class;
        let value = match self.caught_operand(&b.left, fx) {
            Some(caught) => caught,
            None => self.check_expr(&b.left, None, fx),
        };
        if !matches!(self.apparent_type(&value.ty), Type::Error) && !self.is_error_type(&value.ty) {
            let found = self.type_name(&value.ty);
            self.reject_subset(
                if matches!(
                    self.apparent_type(&value.ty),
                    Type::Class(_)
                        | Type::Func(_)
                        | Type::Array(_)
                        | Type::FixedArray(..)
                        | Type::Map(..)
                        | Type::Set(_)
                ) {
                    RejectionSite::InstanceofLeftNotErrorFamily
                } else {
                    RejectionSite::InstanceofLeftPrimitive
                },
                format!(
                    "`instanceof` tests an Error-family object or a catch binding; \
                     this operand has type `{found}`"
                ),
                value.pos.clone(),
            );
            return self.err_expr(pos);
        }
        let tag = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Field {
                obj: Box::new(hir::Expr {
                    ty: Type::Class(class),
                    ..value
                }),
                name: ERROR_KIND_FIELD.to_string(),
            },
            ty: Type::U32,
            pos: pos.clone(),
        };
        let (op, constant) = match kind {
            // Every Error-family object is an `Error`.
            ErrorKind(0) => (BinOp::Lt, ERROR_CLASSES.len() as i64),
            other => (BinOp::Eq, other.tag()),
        };
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Binary {
                op,
                left: Box::new(tag),
                right: Box::new(hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Int(constant),
                    ty: Type::U32,
                    pos: pos.clone(),
                }),
            },
            ty: Type::Bool,
            pos,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_table_preserves_tags_and_names() {
        let expected = [
            "Error",
            "SyntaxError",
            "TypeError",
            "RangeError",
            "ReferenceError",
            "EvalError",
            "URIError",
        ];
        assert_eq!(ERROR_CLASSES, expected);
        for (tag, name) in expected.iter().enumerate() {
            let kind = ErrorKind::from_name(name).unwrap();
            assert_eq!(kind.tag(), tag as i64);
            assert_eq!(kind.name(), *name);
        }
        assert_eq!(ErrorKind::from_name("UnknownError"), None);
    }
}

#[cfg(test)]
mod finally_tests {
    #[test]
    fn terminating_catch_stores_reach_the_finalizer() {
        let source = r#"
class Box { n:i32=1; }
function fail():void { throw new Error("fail"); }
export function main():void {
  let x:Box|null = new Box();
  if(x != null) {
    try { fail(); } catch { x=null; return; } finally { print(`${x.n}`); }
  }
}
"#;
        let errors = crate::check_program(&[crate::SourceFile::new("narrowing.ts", source)])
            .expect_err("the finalizer can read null");
        assert!(
            errors.iter().any(|error| error.message.contains("null")),
            "{errors:?}"
        );
    }
}
