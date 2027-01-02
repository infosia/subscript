//! `Promise.resolve(value)` (compiler.md §366).
//!
//! The call has the meaning of a call of
//! `async function r(v: T): Promise<T> { return v; }` (rule 2). The
//! checker builds one HIR async function with that body for each `T`,
//! and the call is a held call of it. So each rule of an async call
//! applies with no new form: the handle must reach an `await` or a
//! holder, and a waiter continues as at any other async call.
//! `Promise.resolve()` is a held call of the async function with an
//! empty body (rule 4).

use super::*;
use crate::check::{rejection::RejectionSite, FnCtx, ParamSig};

impl<'p> Checker<'p> {
    /// Checks `Promise.resolve(...)` (compiler.md §366 rules 1–6).
    pub(super) fn check_promise_resolve(
        &mut self,
        call: &ast::CallExpression,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        // Rule 6: one type argument at most.
        let type_argument = match &call.type_arguments {
            None => None,
            Some(arguments) => {
                let [argument] = arguments.params.as_slice() else {
                    self.reject_subset(
                        RejectionSite::PromiseResolveTypeArguments,
                        "Promise.resolve takes at most one type argument",
                        pos.clone(),
                    );
                    return self.err_expr(pos);
                };
                Some(argument)
            }
        };
        let arguments = call.arguments.as_slice();
        // Rule 6: one argument at most, and a type argument needs one. The
        // arity is checked before the type argument is resolved, so a
        // rejected form gives one diagnostic.
        if arguments.len() > 1 || (arguments.is_empty() && type_argument.is_some()) {
            self.reject_subset(
                RejectionSite::PromiseResolveArguments,
                "Promise.resolve takes one argument, or no argument and no type argument for `Promise<void>`",
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let explicit = type_argument.map(|argument| self.resolve_type(argument));
        let Some(argument) = arguments.first() else {
            // Rule 4: the async function with an empty body.
            let symbol = self.promise_turn(&pos);
            return self.promise_resolve_call(symbol, Vec::new(), Type::Void, fx, pos);
        };
        if matches!(argument, ast::Argument::SpreadElement(_)) {
            self.reject_subset(
                RejectionSite::PromiseResolveSpread,
                "Promise.resolve takes one argument, not a spread argument",
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        // Rule 3: a type argument, or else the place `Promise<U>`, gives `T`.
        let place = explicit.or_else(|| self.promise_resolve_place());
        let checked = self.check_storage_initializer(
            crate::check::argument_expression(argument),
            place.as_ref(),
            fx,
        );
        // Rule 5: a handle argument is not flattened. The call consumes the
        // handle, so the diagnostic is the only one.
        if matches!(self.apparent_type(&checked.ty), Type::AsyncHandle(_)) {
            let origins = self.expr_async_origins(&checked, fx);
            fx.handle_async_origins(&origins);
            self.reject_subset(
                RejectionSite::PromiseResolveHandle,
                "Promise.resolve takes a value, not an async handle; use the handle itself",
                pos.clone(),
            );
            return self.err_expr(pos);
        }
        let value = place.unwrap_or_else(|| checked.ty.clone());
        match self.apparent_type(&value) {
            Type::Error => {
                return self.err_expr(pos);
            }
            Type::Null => {
                self.reject_subset(
                    RejectionSite::GenericInferenceNoCandidate,
                    "cannot infer type parameter `T` of `Promise.resolve`: no candidate; use explicit type arguments",
                    pos.clone(),
                );
                return self.err_expr(pos);
            }
            _ => {}
        }
        let params = [ParamSig::positional(value.clone())];
        let args = self.check_args_with_arguments(
            RejectionSite::PromiseResolveArguments,
            &params,
            arguments,
            fx,
            &pos,
            "Promise.resolve",
            Some(vec![Some(crate::check::inference::CheckedArgument {
                value: checked,
                presence: None,
            })]),
            false,
        );
        if args
            .iter()
            .any(|arg| self.apparent_type(&arg.ty) == Type::Error)
        {
            return self.err_expr(pos);
        }
        let symbol = self.promise_resolve_helper(&value, &pos);
        self.promise_resolve_call(symbol, args, value, fx, pos)
    }

    /// The value type `U` of the place `Promise<U>` of the active call
    /// (compiler.md §366 rule 3).
    fn promise_resolve_place(&self) -> Option<Type> {
        let context = self.active_call_context.as_ref()?;
        match self.apparent_type(context) {
            Type::AsyncHandle(value) => Some(*value),
            _ => None,
        }
    }

    /// A held call of the helper `symbol`.
    fn promise_resolve_call(
        &mut self,
        symbol: String,
        args: Vec<hir::Expr>,
        value: Type,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let origin = fx.register_async_origin(pos.clone());
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: hir::ExprKind::AsyncHandleCreate {
                callee: hir::AsyncCallee::Function(hir::Symbol::from_full_text(symbol)),
                args,
                origin,
            },
            ty: Type::async_handle(value),
            pos,
        }
    }

    /// Returns the symbol of `async function r(v: T): Promise<T> { return v; }`
    /// for `value`, and builds it on first use (compiler.md §366 rule 2).
    fn promise_resolve_helper(&mut self, value: &Type, pos: &Pos) -> String {
        let key = format!("promise-resolve:{value:?}");
        if let Some(symbol) = self.instance_symbols.get(&key) {
            return symbol.clone();
        }
        let name = format!("[[Promise.resolve]]<{}>", self.type_name(value));
        let symbol = crate::check::identity::instance_symbol(&key, &name);
        let parameter = hir::Param {
            optional: false,
            escape_kind: crate::hir::EscapeKind::None,
            default_can_raise: false,
            name: "v".to_string(),
            ty: value.clone(),
            default: None,
            foreign_provenance: None,
            pos: pos.clone(),
        };
        let body = vec![hir::Stmt::Return {
            value: Some(hir::Expr {
                source_end: 0,
                pending_work: None,
                kind: hir::ExprKind::Local("v".to_string(), value.clone(), true),
                ty: value.clone(),
                pos: pos.clone(),
            }),
            pos: pos.clone(),
        }];
        self.functions.push(hir::Function {
            position_source: crate::hir::PositionSource::Own,
            symbol: hir::Symbol::from_full_text(symbol.clone()),
            synthesized_helper: false,
            name,
            exported: false,
            is_generator: false,
            is_async: true,
            params: vec![parameter],
            ret: value.clone(),
            body,
            can_raise: false,
            pos: pos.clone(),
        });
        self.instance_symbols.insert(key, symbol.clone());
        symbol
    }
}
