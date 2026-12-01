use super::*;
use crate::check::rejection::RejectionSite;
use crate::parse::assignment::BindingAssignment;

impl<'p> Checker<'p> {
    // ----- shared lookups -----

    /// Resolves a name used as a value at `pos` against the current
    /// file's top-level scope, then the global ambient scope (mirror
    /// declarations, §12.2). A type-only import binding reports S100 once
    /// per use site and resolves poisoned (compiler.md §134 rule 2).
    pub(crate) fn scope_item(
        &mut self,
        name: &str,
        pos: &Pos,
        fx: &FnCtx<'p>,
    ) -> Option<ScopeItem> {
        if self
            .rejected_local_names
            .iter()
            .any(|names| names.contains(name))
        {
            return Some(ScopeItem::Poisoned);
        }
        let type_only = self.scope_binding(name).is_some_and(|binding| {
            binding.type_only && !matches!(self.binding_item(&binding.item), ScopeItem::Poisoned)
        });
        if type_only
            && self
                .type_only_value_uses
                .insert((self.cur_file, pos.line, pos.col))
        {
            self.reject_subset(
                RejectionSite::TypeOnlyImportValueUse,
                format!(
                    "`{name}` cannot be used as a value because it was imported with `import type`"
                ),
                pos.clone(),
            );
        }
        if matches!(
            self.type_scope_item(name),
            Some(ScopeItem::Namespace { module: None, .. })
        ) {
            return Some(ScopeItem::Poisoned);
        }
        if matches!(self.type_scope_item(name), Some(ScopeItem::Interface(_))) {
            self.reject_interface_value_use(name, pos);
            return Some(ScopeItem::Poisoned);
        }
        if matches!(
            self.type_scope_item(name),
            Some(ScopeItem::Namespace { .. })
        ) {
            self.reject_subset(
                RejectionSite::NamespaceAsValue,
                format!(
                    "namespace import `{name}` is a static qualifier and cannot be used as a value"
                ),
                pos.clone(),
            );
            return Some(ScopeItem::Poisoned);
        }
        let item = self.peek_scope_item(name);
        self.reject_read_before_declaration(name, item.as_ref(), pos, fx);
        item
    }

    /// Rejects a value reference to a class, a generic class, or an enum of
    /// this file before the start of its declaration, when the reference
    /// is evaluated at once (compiler.md §241 rules 1 to 3). A reference in
    /// a deferred frame (§241 rule 2) runs after the declaration.
    fn reject_read_before_declaration(
        &mut self,
        name: &str,
        item: Option<&ScopeItem>,
        pos: &Pos,
        fx: &FnCtx<'p>,
    ) {
        if !matches!(
            item,
            Some(ScopeItem::Class(_) | ScopeItem::GenericClass(_) | ScopeItem::Enum(_))
        ) || fx.frames.iter().any(|frame| frame.deferred)
        {
            return;
        }
        let Some(start) = self
            .declaration_starts
            .get(&(self.cur_file, name.to_string()))
        else {
            return;
        };
        if (pos.line, pos.col) >= (start.line, start.col) {
            return;
        }
        self.diagnosed_class_accesses.push(pos.clone());
        self.reject_subset(
            RejectionSite::ClassReadBeforeDeclaration,
            format!("`{name}` is used before its declaration"),
            pos.clone(),
        );
    }

    /// Resolves a name as a value without a use: an existence or shadow
    /// test. A type-only import binding resolves poisoned.
    pub(crate) fn peek_scope_item(&self, name: &str) -> Option<ScopeItem> {
        match self.scope_binding(name) {
            Some(binding) if binding.type_only => Some(ScopeItem::Poisoned),
            // An interface names a type only (compiler.md §208).
            _ => match self.type_scope_item(name) {
                Some(ScopeItem::Interface(_)) => Some(ScopeItem::Poisoned),
                item => item,
            },
        }
    }

    /// Resolves a name in a type position. A type-only import binding
    /// resolves to its declaration (compiler.md §134 rule 3).
    pub(crate) fn type_scope_item(&self, name: &str) -> Option<ScopeItem> {
        if self
            .rejected_local_names
            .iter()
            .any(|names| names.contains(name))
        {
            return Some(ScopeItem::Poisoned);
        }
        self.scope_binding(name)
            .map(|binding| self.binding_item(&binding.item))
            .or_else(|| {
                self.type_aliases
                    .get(name)
                    .cloned()
                    .map(ScopeItem::TypeAlias)
            })
    }

    /// Resolves a top-level binding with its import status.
    pub(crate) fn scope_binding(&self, name: &str) -> Option<&ScopeBinding> {
        self.file_scopes
            .get(self.cur_file)
            .and_then(|scope| scope.get(name))
            .or_else(|| self.ambient_scope.get(name))
    }

    /// Whether `e`, through parentheses, is the token `undefined` of C7:
    /// the identifier `undefined` with no binding of that name in scope
    /// (compiler.md §253 rule 1). The checker admits the token in its three
    /// legal places: the result of a function with the result
    /// `T | undefined` (§195.2 rule 1), the result of a function with the
    /// result `void` (§250), and an absence comparison (§43). Each other
    /// place rejects it.
    pub(crate) fn is_undefined_token(&self, e: &ast::Expression, fx: &FnCtx) -> bool {
        super::expr::is_undefined_name(e) && !self.binds_name("undefined", fx)
    }

    /// Whether a binding of `name` is in scope: a local of a scope of
    /// `fx`, also one that a later declaration of the scope owns, or a
    /// binding of the file or of the global scope.
    pub(crate) fn binds_name(&self, name: &str, fx: &FnCtx) -> bool {
        fx.scopes.iter().any(|scope| scope.owns(name)) || self.scope_binding(name).is_some()
    }

    /// Adds the order note only when the source declaration follows this use (§308 rule 5).
    fn reject_local_order(
        &mut self,
        site: RejectionSite,
        message: String,
        pos: &Pos,
        declaration: Option<&Pos>,
    ) {
        let mut diagnostic = super::rejection::diagnostic(site, message, pos.clone());
        if matches!(
            site,
            RejectionSite::ImmediatePendingLocalRead
                | RejectionSite::ImmediateNameWriteBeforeDeclaration
        ) && declaration.is_some_and(|start| {
            start.file == pos.file && (start.line, start.col) > (pos.line, pos.col)
        }) {
            diagnostic.note = Some("Move the declaration before the code that uses it.");
        }
        self.diags.push(diagnostic);
    }

    /// Looks a name up in the local scope stack. A hit that crosses a
    /// lambda boundary is a capture: it is recorded on every crossed
    /// lambda frame. It is by value, or by reference through staying
    /// lambdas only (C5; compiler.md §371 rule 3, §374 rule 3).
    pub(crate) fn lookup_local(
        &mut self,
        name: &str,
        pos: &Pos,
        fx: &mut FnCtx<'p>,
    ) -> Option<Local> {
        self.lookup_local_access(name, pos, fx, true)
    }

    /// Looks up a local assignment target without a read-before-declaration check.
    pub(crate) fn lookup_local_for_write(
        &mut self,
        name: &str,
        pos: &Pos,
        fx: &mut FnCtx<'p>,
    ) -> Option<Local> {
        self.lookup_local_access(name, pos, fx, false)
    }

    fn lookup_local_access(
        &mut self,
        name: &str,
        pos: &Pos,
        fx: &mut FnCtx<'p>,
        for_read: bool,
    ) -> Option<Local> {
        let mut crossed = 0usize;
        let mut found: Option<(usize, Local)> = None;
        for scope in fx.scopes.iter().rev() {
            let owns_name = scope.owns(name);
            let scope_name = if scope.is_switch {
                "this switch body"
            } else {
                "this block"
            };
            if owns_name && !scope.duplicate_declarations.contains(name) {
                if let (Some(declaration_case), Some(current_case)) =
                    (scope.switch_declarations.get(name), scope.switch_case)
                {
                    if *declaration_case != current_case {
                        let message = if for_read {
                            format!("`{name}` is read from a different switch case")
                        } else {
                            format!("`{name}` is assigned in a case that does not declare it")
                        };
                        if for_read {
                            self.reject_subset(
                                if crossed > 0 {
                                    RejectionSite::SwitchCaseClosureRead
                                } else {
                                    RejectionSite::SwitchCaseRead
                                },
                                message,
                                pos.clone(),
                            );
                        } else {
                            self.reject_subset(
                                RejectionSite::SwitchCaseWriteOutsideDeclaration,
                                message,
                                pos.clone(),
                            );
                        }
                        return Some(Local {
                            annotated: false,
                            ty: Type::Error,
                            mutable: true,
                            async_origins: Default::default(),
                            caught: false,
                            function_value_required: None,
                            assignment: Default::default(),
                        });
                    }
                }
            }
            if owns_name && for_read && scope.pending.contains(name) {
                let message = format!("`{name}` is read before its declaration in {scope_name}");
                let shadows_program_item = matches!(
                    self.peek_scope_item(name),
                    Some(ScopeItem::Class(_) | ScopeItem::GenericClass(_) | ScopeItem::Func(_))
                );
                let ambient_namespace = matches!(
                    name,
                    "Math" | "Date" | "Number" | "JSON" | "Context" | "Promise"
                );
                if shadows_program_item || ambient_namespace {
                    self.reject_subset(
                        if crossed > 0 {
                            RejectionSite::BlockNameReadBeforeDeclaration
                        } else {
                            RejectionSite::ImmediateShadowedNameRead
                        },
                        message,
                        pos.clone(),
                    );
                } else {
                    self.reject_local_order(
                        if crossed == 0 {
                            RejectionSite::ImmediatePendingLocalRead
                        } else {
                            self.pending_capture_site(name, fx)
                        },
                        message,
                        pos,
                        scope.declaration_positions.get(name),
                    );
                }
                return Some(Local {
                    annotated: false,
                    ty: Type::Error,
                    mutable: true,
                    async_origins: Default::default(),
                    caught: false,
                    function_value_required: None,
                    assignment: Default::default(),
                });
            }
            if let Some(local) = scope.vars.get(name) {
                found = Some((crossed, local.clone()));
                break;
            }
            if scope.pending.contains(name) {
                self.reject_local_order(
                    if crossed > 0 {
                        RejectionSite::BlockNameWriteBeforeDeclaration
                    } else {
                        RejectionSite::ImmediateNameWriteBeforeDeclaration
                    },
                    format!("`{name}` is assigned before its declaration in {scope_name}"),
                    pos,
                    scope.declaration_positions.get(name),
                );
                return Some(Local {
                    annotated: false,
                    ty: Type::Error,
                    mutable: true,
                    async_origins: Default::default(),
                    caught: false,
                    function_value_required: None,
                    assignment: Default::default(),
                });
            }
            if scope.fn_boundary {
                crossed += 1;
            }
        }
        let (crossed, local) = found?;
        if crossed > 0 && self.apparent_type(&local.ty) == Type::TaskGroup {
            self.reject_subset(
                RejectionSite::TaskGroupPosition,
                "a lambda cannot capture a TaskGroup",
                pos.clone(),
            );
        }
        if self.apparent_type(&local.ty) == Type::Error {
            return Some(local);
        }
        if crossed > 0 {
            // compiler.md §362 rule 5: the worker entry site reports a capture.
            let crossed_lambdas: Vec<_> = fx
                .frames
                .iter()
                .rev()
                .take(crossed)
                .map(|frame| frame.lambda_id)
                .collect();
            let worker_capture = self.worker_arrow_capture(&crossed_lambdas, name, pos);
            let async_capture = !worker_capture
                && fx
                    .frames
                    .iter()
                    .rev()
                    .take(crossed)
                    .any(|frame| frame.is_lambda && frame.is_async);
            let by_value = local.captured_by_value();
            // compiler.md §374 rule 10a: `tsc` rejects a compound assignment
            // and an update of a `for…of` variable in a lambda that runs
            // later (TS2454); it reads a lambda called at once inline.
            let loop_update = local.assignment.is_loop_variable()
                && !for_read
                && fx.arithmetic_write
                && fx
                    .frames
                    .iter()
                    .rev()
                    .take(crossed)
                    .any(|frame| frame.deferred);
            // compiler.md §375 rule 7: a lambda that is not a staying lambda
            // and captures a value type binding with a path store has a site
            // of its own.
            let path_stored = matches!(local.assignment, BindingAssignment::PathStored(..));
            if async_capture && !by_value {
                if path_stored {
                    self.reject_subset(
                        RejectionSite::ValueTypePathStoreCapture,
                        path_store_capture_message("async arrow", name, &local.assignment),
                        pos.clone(),
                    );
                } else {
                    self.reject_subset(
                        if loop_update {
                            RejectionSite::LoopVariableUpdateCapture
                        } else {
                            RejectionSite::AsyncArrowCapture
                        },
                        format!(
                            "async arrow captures `{name}`, {}; copy it into a `const` first, or use a class with a field",
                            assigned_binding_text(&local.assignment)
                        ),
                        pos.clone(),
                    );
                }
            }
            if !worker_capture && self.is_context_affine_type(&local.ty) {
                self.reject_subset(RejectionSite::ContextAffineCapture, format!(
                        "lambda captures Context-affine `{name}`; Worker, Inbox, and Outbox values may not be captured"
                    ), pos.clone());
            }
            if !by_value && !async_capture && !worker_capture {
                // compiler.md §374 rules 3, 4, 10, and 10a: a capture by
                // reference crosses only staying lambdas, and it is not a
                // `for…of` variable or a binding of a counted type.
                let staying = self.crosses_only_staying_lambdas(fx, crossed);
                let loop_variable = local.assignment.is_loop_variable();
                let counted = self.apparent_type(&local.ty).counted_type().is_some();
                let message = if loop_variable {
                    Some(format!(
                        "lambda captures `{name}`, the variable of a `for…of`, {}; a lambda \
                         captures a `for…of` variable only by value; copy `{name}` into a \
                         `const`, or declare a `let` before the loop",
                        assigned_binding_text(&local.assignment)
                    ))
                } else if counted {
                    Some(format!(
                        "lambda captures `{name}`, {}; a lambda captures a binding of a \
                         counted type (an async handle, a generator, or an array of them) only \
                         by value; copy `{name}` into a `const`",
                        assigned_binding_text(&local.assignment)
                    ))
                } else if staying {
                    None
                } else if path_stored {
                    Some(path_store_capture_message(
                        "lambda",
                        name,
                        &local.assignment,
                    ))
                } else {
                    // compiler.md §374 rule 11: the message names the three
                    // accepted forms.
                    Some(format!(
                        "lambda captures `{name}`, {}; write the lambda directly as the \
                         callback of a built-in such as `forEach`, copy `{name}` into a \
                         `const`, or keep the value in a class field",
                        assigned_binding_text(&local.assignment)
                    ))
                };
                if let Some(message) = message {
                    // compiler.md §374 rule 10a: `tsc` rejects a compound
                    // assignment and an update of a `for…of` variable in a
                    // lambda (TS2454).
                    let site = if path_stored {
                        RejectionSite::ValueTypePathStoreCapture
                    } else if fx.parameter_local(name) {
                        RejectionSite::ParameterCapture
                    } else if loop_update {
                        RejectionSite::LoopVariableUpdateCapture
                    } else {
                        RejectionSite::MutableLocalCapture
                    };
                    self.reject_subset(site, message, pos.clone());
                    // compiler.md §374 rule 15: the store of a rejected
                    // capture gives no second diagnostic.
                    self.note_rejected_capture(fx, crossed);
                }
            }
            let mut remaining = crossed;
            for frame in fx.frames.iter_mut().rev() {
                if remaining == 0 {
                    break;
                }
                if frame.is_lambda {
                    if !frame.captures.iter().any(|capture| capture.name == name) {
                        frame.captures.push(local_capture(name, &local));
                    }
                    remaining -= 1;
                }
            }
        }
        Some(local)
    }
}

impl Local {
    /// True when a lambda captures this binding by value: a `const` local,
    /// or a parameter or a `let` that no assignment names (compiler.md §371
    /// rule 3), with no path store (compiler.md §375 rule 5). The capture
    /// check and the lambda entry both call it (compiler.md §372 rule 2).
    pub(crate) fn captured_by_value(&self) -> bool {
        !matches!(self.assignment, BindingAssignment::PathStored(..))
            && (!self.mutable || self.assignment == BindingAssignment::Unassigned)
    }
}

/// The text of a captured binding that is not captured by value: the
/// line of one assignment (compiler.md §371 rule 7).
fn assigned_binding_text(assignment: &BindingAssignment) -> String {
    match assignment {
        BindingAssignment::Assigned(at, _) | BindingAssignment::AssignedLoopVariable(at, _) => {
            format!("which the function assigns at line {}", at.line)
        }
        BindingAssignment::NoInitializer => "a `let` with no initializer".to_owned(),
        BindingAssignment::PathStored(at, _) => {
            format!(
                "a value type with a store to its storage at line {}",
                at.line
            )
        }
        BindingAssignment::Unknown | BindingAssignment::Unassigned => {
            "which is not a `const` local".to_owned()
        }
    }
}

/// The S009 message of a capture of a value type binding with a path
/// store by a lambda that is not a staying lambda (compiler.md §375 rule
/// 7): the binding, the line of the first store, the copy, and the three
/// forms that are accepted.
fn path_store_capture_message(lambda: &str, name: &str, assignment: &BindingAssignment) -> String {
    format!(
        "{lambda} captures `{name}`, {}; the capture is a copy; write the lambda directly as the \
         callback of a built-in such as `forEach`, copy `{name}` into a `const` before the \
         lambda if the lambda only reads it, or use a reference class",
        assigned_binding_text(assignment)
    )
}

/// The capture of the local `name` by a lambda: its storage type, not a
/// narrowed type (compiler.md §246 rule 3). A lambda written in the source
/// and the adapter of §246 rule 1 both take it. A binding that is not
/// captured by value is captured by reference (compiler.md §374 rule 7).
pub(crate) fn local_capture(name: &str, local: &Local) -> hir::Capture {
    hir::Capture {
        name: name.to_string(),
        ty: local.ty.clone(),
        by_reference: !local.captured_by_value(),
    }
}
