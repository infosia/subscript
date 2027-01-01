//! compiler.md §416: reference optionals are undefined values; other types keep §415.
use super::*;
use crate::check::rejection::RejectionSite;
use crate::hir::ExprKind;

/// The name of the hidden presence parameter of the optional parameter
/// `name` (compiler.md §406 rule 6). The source cannot write it.
pub(crate) fn presence_name(name: &str) -> String {
    format!("[[present#{name}]]")
}

/// The optional parameter of the presence parameter `hidden`
/// (compiler.md §406 rule 6).
pub(crate) fn presence_parameter(hidden: &str) -> Option<&str> {
    hidden.strip_prefix("[[present#")?.strip_suffix("]]")
}

/// A place where a parameter can carry `?` (compiler.md §406 rules 1
/// and 8). Each place other than `Function` keeps the rejection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OptionalPlace {
    /// A function declaration, a method, or a constructor (rule 1).
    Function,
    /// A parameter of a lambda.
    Lambda,
    /// A parameter of an interface method.
    InterfaceMethod,
    /// A parameter of a mirror declaration.
    Mirror,
    /// A parameter property (§198).
    ParameterProperty,
    /// A parameter of the `get` or `set` of an index signature.
    IndexAccessor,
}

/// The site and the message of `?` on the parameter `name` of the type
/// `ty` at `place` (compiler.md §406 rule 8). `ty` is the source text of
/// the annotation, so the suggested form checks when a program writes it.
pub(crate) fn place_rejection(
    place: OptionalPlace,
    name: &str,
    ty: &str,
) -> (RejectionSite, String) {
    match place {
        OptionalPlace::Function => (
            RejectionSite::OptionalParameter,
            if ty.contains("undefined") {
                format!("an optional parameter `{name}` already permits absence; an explicit `{ty}` annotation is not supported")
            } else {
                format!("an optional parameter of type `{ty}` has a `null` absence and an `undefined` absence; write `{name}: {ty} = null`")
            },
        ),
        OptionalPlace::Lambda => (
            RejectionSite::OptionalLambdaParameter,
            format!("a lambda cannot declare the optional parameter `{name}`; give it a default value, or declare a function"),
        ),
        OptionalPlace::InterfaceMethod => (
            RejectionSite::OptionalInterfaceMethodParameter,
            format!("an interface method cannot declare the optional parameter `{name}`; declare it without `?`, and a class method that implements it can declare it optional"),
        ),
        OptionalPlace::Mirror => (
            RejectionSite::OptionalMirrorParameter,
            format!("a mirror declaration crosses the C ABI, which has no omitted argument; declare `{name}` without `?`"),
        ),
        OptionalPlace::ParameterProperty => (
            RejectionSite::OptionalParameterProperty,
            format!("the parameter property `{name}` cannot be optional; declare the field in the class body, and assign it from an optional constructor parameter"),
        ),
        OptionalPlace::IndexAccessor => (
            RejectionSite::OptionalIndexAccessorParameter,
            format!("the `get` and `set` of an index signature cannot declare the optional parameter `{name}`; declare it without `?`"),
        ),
    }
}

/// The message of a function that the host calls, with the optional
/// parameter `name` (compiler.md §406 rule 8).
pub(crate) fn host_entry_message(function: &str, name: &str) -> String {
    format!("the host calls `{function}`, and the C ABI has no omitted argument; declare `{name}` without `?`")
}

/// The message of a `Worker.spawn` entry with the optional parameter
/// `name` (compiler.md §406 rule 8).
pub(crate) fn worker_entry_message(function: &str, name: &str) -> String {
    format!("the `Worker.spawn` entry `{function}` crosses the C ABI, which has no omitted argument; declare `{name}` without `?`")
}

/// The message of a function with an optional parameter, read as a value
/// (compiler.md §406 rule 8).
pub(crate) fn function_value_message(function: &str) -> String {
    format!("`{function}` has an optional parameter, so it can only be called; pass a lambda that calls `{function}`")
}

/// The binding of an optional parameter that a name reads.
pub(crate) struct PresenceBinding {
    /// The name of the presence parameter.
    pub hidden: String,
    /// True when the read is in a lambda in the body.
    pub in_lambda: bool,
}

impl<'p> Checker<'p> {
    /// Gives a parameter its optional storage type (§416 rule 1).
    pub(crate) fn optional_storage_type(&self, ty: Type) -> Type {
        if self.allows_nullable(&ty)
            && !matches!(self.apparent_type(&ty), Type::Class(id) if self.classes[id.0].is_value)
        {
            Type::nullable_spelled(ty, crate::types::Absence::Undefined)
        } else {
            ty
        }
    }

    /// Rejects an undefined result as an optional argument (§415 rule 7).
    pub(crate) fn reject_optional_undefined_argument(&mut self, checked: &mut hir::Expr) {
        let ty = self.type_name(&checked.ty);
        self.reject_subset(
            RejectionSite::NullableNominalAssignment,
            format!("the argument has the type `{ty}`, and an optional parameter takes a value or the `undefined` token; test the value first: `const v = …; if (v !== undefined) {{ f(v); }} else {{ f(); }}`"),
            checked.pos.clone(),
        );
        checked.ty = Type::Error;
    }

    /// The top-level type parameter (compiler.md §416 rule 5).
    pub(crate) fn optional_type_parameter(&self, ty: &Type) -> Option<String> {
        if let Type::TypeParameter(parameter) = ty {
            return Some(parameter.name.clone());
        }
        None
    }

    /// Rejects `?` on the parameter `name` of the type `ty` at `place`
    /// (compiler.md §406 rule 8). `written` is the annotation; the message
    /// prints its source text. A type that already has a diagnostic gets
    /// no second one at a function.
    pub(crate) fn reject_optional_place(
        &mut self,
        place: OptionalPlace,
        name: &str,
        ty: &Type,
        written: Option<&ast::TSType<'_>>,
        pos: Pos,
    ) {
        let apparent = self.apparent_type(ty);
        if place == OptionalPlace::Function && apparent == Type::Error {
            return;
        }
        let nullable = matches!(apparent, Type::Nullable(..));
        let text = written
            .and_then(|written| self.prog.snippet(written.span()))
            .unwrap_or_else(|| self.type_name(ty));
        let parameter = self.optional_type_parameter(ty);
        let (site, message) = if place == OptionalPlace::Function && !nullable {
            let member = if matches!(apparent, Type::Func(..)) {
                format!("({text})")
            } else {
                text.clone()
            };
            let parameter = parameter.as_deref().unwrap_or(&text);
            (RejectionSite::OptionalTypeParameter,
                format!("an optional parameter of type `{text}` names the type parameter `{parameter}`, a type argument can be a value type with another form of absence; write `{name}: {member} | null = null`"))
        } else {
            place_rejection(place, name, &text)
        };
        self.reject_subset(site, message, pos);
    }

    /// Rejects a comparison of an optional parameter of a value type with null (§406 rule 5).
    pub(crate) fn reject_optional_parameter_null_test(
        &mut self,
        binary: &ast::BinaryExpression,
        fx: &FnCtx<'p>,
        pos: Pos,
    ) -> Option<hir::Expr> {
        let operand = match (
            expr::unparen_expr(&binary.left),
            expr::unparen_expr(&binary.right),
        ) {
            (ast::Expression::NullLiteral(_), ast::Expression::Identifier(name))
            | (ast::Expression::Identifier(name), ast::Expression::NullLiteral(_)) => name,
            _ => return None,
        };
        self.optional_parameter_binding(&operand.name, fx)?;
        let name = operand.name.as_str();
        self.reject_subset(
            RejectionSite::OptionalParameterNullTest,
            format!("the optional parameter `{name}` is absent or a value, never `null`; test it with `{name} === undefined`"),
            self.pos(operand.span),
        );
        Some(self.err_expr(pos))
    }

    /// Rejects an assignment of `undefined` to an optional parameter
    /// of a value type (§450 rule 7). Answers the error expression.
    pub(crate) fn reject_optional_parameter_undefined_store(
        &mut self,
        assignment: &ast::AssignmentExpression,
        fx: &FnCtx<'p>,
        pos: Pos,
    ) -> Option<hir::Expr> {
        let ast::AssignmentTarget::AssignmentTargetIdentifier(target) = &assignment.left else {
            return None;
        };
        if !self.is_undefined_token(&assignment.right, fx) {
            return None;
        }
        self.optional_parameter_binding(&target.name, fx)?;
        let name = target.name.as_str();
        self.reject_subset(
            RejectionSite::OptionalParameterUndefinedStore,
            format!("the optional parameter `{name}` becomes absent only when a call omits its argument; assign a value, or test it with `{name} === undefined`"),
            self.pos(assignment.right.span()),
        );
        Some(self.err_expr(pos))
    }

    /// The presence binding of `name` when `name` reads an optional
    /// parameter (compiler.md §406 rule 3). The scope that owns `name`
    /// records it as an optional parameter; a shadow is not one.
    pub(crate) fn optional_parameter_binding(
        &self,
        name: &str,
        fx: &FnCtx<'_>,
    ) -> Option<PresenceBinding> {
        let index = fx.scopes.iter().rposition(|scope| scope.owns(name))?;
        fx.scopes[index]
            .optional_parameters
            .contains(name)
            .then(|| PresenceBinding {
                hidden: presence_name(name),
                in_lambda: fx.scopes[index + 1..].iter().any(|scope| scope.fn_boundary),
            })
    }

    /// Rejects a read of an optional parameter with no presence fact
    /// (compiler.md §406 rule 4). Answers true for a rejection.
    pub(crate) fn reject_optional_parameter_read(
        &mut self,
        expr: &hir::Expr,
        fx: &FnCtx<'p>,
        _member: bool,
    ) -> bool {
        let ExprKind::Local(name, _, _) = &expr.kind else {
            return false;
        };
        if self.optional_parameter_binding(name, fx).is_none()
            || fx
                .narrowed
                .get(name.as_str())
                .is_some_and(|fact| fact.narrows_type())
        {
            return false;
        }
        let name = crate::hir::source_name(name);
        if self.staying.truth_identifiers.contains(&expr.pos) {
            // §447 rule 7: a scalar truth test states both alternatives.
            self.reject_truth_test(
                RejectionSite::OptionalParameterRead,
                optional_read_message(&name),
                expr.pos.clone(),
                &Type::Nullable(Box::new(expr.ty.clone()), crate::types::Absence::Undefined),
            );
        } else {
            self.reject_subset(
                RejectionSite::OptionalParameterRead,
                optional_read_message(&name),
                expr.pos.clone(),
            );
        }
        true
    }

    /// Checks a presence test of an optional parameter (compiler.md §406
    /// rule 3). The test is a read of the presence parameter, so the LIR
    /// reads no fact of the optional parameter (rule 6). Answers `None`
    /// when `operand` does not name an optional parameter.
    pub(crate) fn check_presence_test(
        &mut self,
        operand: &ast::Expression,
        negated: bool,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> Option<hir::Expr> {
        let ast::Expression::Identifier(identifier) = expr::unparen_expr(operand) else {
            return None;
        };
        let binding = self.optional_parameter_binding(&identifier.name, fx)?;
        if binding.in_lambda {
            // §406 rule 8: a lambda reads the parameter where the fact holds.
            let name = identifier.name.as_str();
            self.reject_subset(
                RejectionSite::OptionalParameterTestInLambda,
                format!("a lambda cannot test the optional parameter `{name}`; test `{name} !== undefined` in the body of the function, and read `{name}` in a lambda where the test holds"),
                self.pos(identifier.span),
            );
            return Some(self.err_expr(pos));
        }
        let present = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Local(binding.hidden, Type::Bool, true),
            ty: Type::Bool,
            pos: pos.clone(),
        };
        Some(if negated {
            present
        } else {
            hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Unary {
                    op: hir::UnOp::Not,
                    operand: Box::new(present),
                },
                ty: Type::Bool,
                pos,
            }
        })
    }

    /// Gives the presence fact at a store to an optional parameter: an
    /// assignment, a compound assignment, or an increment (compiler.md
    /// §406 rule 4). The effects of the store end the fact first.
    pub(crate) fn give_optional_parameter_fact(&self, expression: &hir::Expr, fx: &mut FnCtx<'_>) {
        let ExprKind::Assign { target, .. } = &expression.kind else {
            return;
        };
        let ExprKind::Local(name, _, _) = &target.kind else {
            return;
        };
        if self.apparent_type(&expression.ty) == Type::Error
            || self.optional_parameter_binding(name, fx).is_none()
        {
            return;
        }
        fx.narrowed.replace_fact(NarrowingFact {
            kind: narrowing_fact::FactKind::Narrowing,
            key: name.clone(),
            shared: false,
        });
    }

    /// Finishes an assignment to an optional parameter: it also stores
    /// `true` to the presence parameter (compiler.md §406 rule 6).
    pub(crate) fn finish_optional_parameter_store(
        &mut self,
        assigned: hir::Expr,
        fx: &mut FnCtx<'p>,
    ) -> hir::Expr {
        let ExprKind::Assign {
            op: None, target, ..
        } = &assigned.kind
        else {
            return assigned;
        };
        let ExprKind::Local(name, ty, annotated) = &target.kind else {
            return assigned;
        };
        if self.apparent_type(&assigned.ty) == Type::Error {
            return assigned;
        }
        let Some(binding) = self.optional_parameter_binding(name, fx) else {
            return assigned;
        };
        // The presence parameter is a binding of its own, so a lambda
        // that assigns the parameter captures it too.
        let hidden_pos = target.pos.clone();
        let _ = self.lookup_local_for_write(&binding.hidden, &hidden_pos, fx);
        let read = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Local(name.clone(), ty.clone(), *annotated),
            ty: ty.clone(),
            pos: assigned.pos.clone(),
        };
        let flag = |kind: ExprKind| hir::Expr {
            source_end: 0,
            pending_work: None,
            kind,
            ty: Type::Bool,
            pos: hidden_pos.clone(),
        };
        let store = flag(ExprKind::Assign {
            update: None,
            op: None,
            target: Box::new(flag(ExprKind::Local(binding.hidden, Type::Bool, true))),
            value: Box::new(flag(ExprKind::Bool(true))),
        });
        let pos = assigned.pos.clone();
        let ty = ty.clone();
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Seq {
                effects: vec![assigned, store],
                value: Box::new(read),
            },
            ty,
            pos,
        }
    }
}

impl<'p> Checker<'p> {
    /// Selects an absent parameter with no fact (compiler.md §412 rule 1).
    fn absent_optional(&self, name: &str, fx: &FnCtx<'_>) -> Option<PresenceBinding> {
        let binding = self.optional_parameter_binding(name, fx)?;
        (!binding.in_lambda
            && !fx
                .narrowed
                .get(name)
                .is_some_and(|fact| fact.narrows_type()))
        .then_some(binding)
    }

    /// Rejects an absent value at a default position (compiler.md §412.2).
    pub(crate) fn reject_optional_default_read(
        &mut self,
        argument: &ast::Expression,
        fx: &FnCtx<'p>,
        site: RejectionSite,
    ) -> bool {
        let ast::Expression::Identifier(id) = expr::unparen_expr(argument) else {
            return false;
        };
        if self.absent_optional(&id.name, fx).is_none() {
            return false;
        }
        let name = id.name.as_str();
        self.reject_subset(site, optional_read_message(name), self.pos(argument.span()));
        true
    }

    /// Rejects absence at a required parameter position (compiler.md §412.2).
    pub(crate) fn reject_required_absence(
        &mut self,
        argument: &ast::Expression,
        fx: &mut FnCtx<'p>,
        concrete_declaration: bool,
    ) -> bool {
        let (site, message) = if self.is_undefined_token(argument, fx) {
            (
                if concrete_declaration {
                    RejectionSite::RequiredUndefinedArgument
                } else {
                    RejectionSite::UndefinedValue
                },
                super::diagnostic_text::UNDEFINED_PLACES.to_string(),
            )
        } else if let ast::Expression::Identifier(id) = expr::unparen_expr(argument) {
            if self.absent_optional(&id.name, fx).is_none() {
                return false;
            }
            let name = id.name.as_str();
            (
                if concrete_declaration {
                    RejectionSite::RequiredOptionalArgument
                } else {
                    RejectionSite::OptionalParameterRead
                },
                optional_read_message(name),
            )
        } else {
            return false;
        };
        self.reject_subset(site, message, self.pos(argument.span()));
        true
    }

    /// Checks the explicit presence of an argument (compiler.md §412 rules 1 and 2).
    pub(crate) fn optional_call_argument(
        &mut self,
        argument: &ast::Expression,
        fx: &mut FnCtx<'p>,
    ) -> Option<(hir::Expr, Option<String>)> {
        let pos = self.pos(argument.span());
        if self.is_undefined_token(argument, fx) {
            return Some((
                hir::Expr {
                    source_end: 0,
                    pending_work: None,
                    kind: ExprKind::Bool(false),
                    ty: Type::Bool,
                    pos,
                },
                None,
            ));
        }
        let ast::Expression::Identifier(id) = expr::unparen_expr(argument) else {
            return None;
        };
        let binding = self.absent_optional(&id.name, fx)?;
        self.lookup_local(&binding.hidden, &pos, fx)?;
        Some((
            hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Local(binding.hidden, Type::Bool, true),
                ty: Type::Bool,
                pos,
            },
            Some(id.name.to_string()),
        ))
    }

    /// Checks the conditional default (compiler.md §412 rule 3).
    pub(crate) fn optional_nullish(
        &mut self,
        binary: &ast::LogicalExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> Option<hir::Expr> {
        let ast::Expression::Identifier(id) = expr::unparen_expr(&binary.left) else {
            return None;
        };
        self.absent_optional(&id.name, fx)?;
        let cond = self.check_presence_test(&binary.left, true, fx, pos.clone())?;
        let saved = self.optional_argument_read.replace(id.name.to_string());
        let value = self.check_expr(&binary.left, None, fx);
        self.optional_argument_read = saved;
        let skipped = Self::flow_edge_leaving_scopes(fx, fx.scopes.len());
        let mut fallback = if self.reject_optional_default_read(
            &binary.right,
            fx,
            RejectionSite::AbsentOptionalFallback,
        ) {
            hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: ExprKind::Zero,
                ty: Type::Error,
                pos: self.pos(binary.right.span()),
            }
        } else {
            self.check_expr(&binary.right, Some(&value.ty), fx)
        };
        self.require_expr_assignable(&mut fallback, &value.ty, fx, "the right operand");
        Self::join_skipped_operand(fx, skipped);
        Some(hir::Expr {
            source_end: 0,
            pending_work: None,
            ty: if matches!(self.apparent_type(&fallback.ty), Type::Error) {
                Type::Error
            } else {
                value.ty.clone()
            },
            pos,
            kind: ExprKind::Cond {
                cond: Box::new(cond),
                then: Box::new(value),
                els: Box::new(fallback),
            },
        })
    }

    /// Checks the default store through plain assignment (compiler.md §412 rule 4).
    pub(crate) fn optional_nullish_assign(
        &mut self,
        assignment: &ast::AssignmentExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> Option<hir::Expr> {
        use oxc_allocator::CloneIn;
        let ast::AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left else {
            return None;
        };
        let binding = self.absent_optional(&id.name, fx)?;
        self.lookup_local(&binding.hidden, &pos, fx)?;
        let local = self.lookup_local(&id.name, &pos, fx)?;
        let cond = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Local(binding.hidden, Type::Bool, true),
            ty: Type::Bool,
            pos: pos.clone(),
        };
        let read = hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Local(id.name.to_string(), local.ty.clone(), local.annotated),
            ty: local.ty.clone(),
            pos: pos.clone(),
        };
        let mut plain = assignment.clone_in(self.prog.allocator);
        plain.operator = ast::AssignmentOperator::Assign;
        let plain = ast::Expression::AssignmentExpression(oxc_allocator::Box::new_in(
            plain,
            &self.prog.allocator,
        ));
        let skipped = Self::flow_edge_leaving_scopes(fx, fx.scopes.len());
        let assigned = self.check_expr(&plain, None, fx);
        let present = fx.narrowed.get(id.name.as_str()).cloned();
        Self::join_skipped_operand(fx, skipped);
        if let Some(present) = present {
            fx.narrowed.replace_fact(present);
        }
        Some(hir::Expr {
            source_end: 0,
            pending_work: None,
            ty: local.ty,
            pos,
            kind: ExprKind::Cond {
                cond: Box::new(cond),
                then: Box::new(read),
                els: Box::new(assigned),
            },
        })
    }

    /// Checks trailing optional method parameters (compiler.md §412 rule 5).
    pub(crate) fn optional_interface_method(
        &mut self,
        id: ClassId,
        name: &str,
        found: &Type,
        required: &Type,
    ) -> bool {
        let (Type::Func(found), Type::Func(required)) =
            (self.apparent_type(found), self.apparent_type(required))
        else {
            return false;
        };
        let count = required.params.len();
        let Some(method) = self.class_sigs[id.0].methods.get(name) else {
            return false;
        };
        if method.params.len() < count || !method.params[count..].iter().all(|p| p.optional) {
            return false;
        }
        let mut prefix = found.clone();
        prefix.params.truncate(count);
        for (ty, parameter) in prefix.params.iter_mut().zip(&method.params) {
            if parameter.optional {
                if let Type::Nullable(inner, crate::types::Absence::Undefined) = ty {
                    *ty = *inner.clone();
                }
            }
        }
        self.type_fits(&Type::Func(prefix), &Type::Func(required))
    }
}

/// The read message of compiler.md §406 rule 4.
pub(crate) fn optional_read_message(name: &str) -> String {
    format!("`{name}` is an optional parameter, so a read needs the presence fact; read it where `{name} !== undefined` holds")
}

/// Builds the absent optional argument from its type (§429 rule 3).
pub(crate) fn optional_absence(ty: &Type, pos: Pos) -> hir::Expr {
    hir::Expr {
        source_end: 0,
        pending_work: None,
        kind: if ty.absence().is_some() {
            ExprKind::Null
        } else {
            ExprKind::Zero
        },
        ty: ty.clone(),
        pos,
    }
}
