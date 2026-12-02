//! Staying lambdas: a sync lambda that runs only during the call that
//! creates it captures an assigned binding by reference (compiler.md
//! §374 rules 1 to 4).
use oxc_ast::ast;
use oxc_span::Span;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::rejection::RejectionSite;
use super::write_position::AssumedStaying;
use super::{Checker, FnCtx, NarrowingFact};
use crate::ambient::{arr_method, map_method, set_method};
use crate::hir;
use crate::parse::assignment::WriteIndex;
use crate::Type;

/// The lambdas that stay in their function (compiler.md §374 rule 1).
#[derive(Debug, Default)]
pub(crate) struct StayingLambdas {
    /// The span of each arrow written directly as the callback argument
    /// of a callback built-in.
    callbacks: HashSet<Span>,
    /// Each sync lambda in a staying position.
    lambdas: HashSet<hir::LambdaId>,
    /// The span of each sync lambda in a staying position.
    spans: HashSet<Span>,
    /// Each capture by value that read a lambda as a staying lambda from
    /// the parse record (compiler.md §376 rule 12).
    assumed: Vec<AssumedStaying>,
    /// Each lambda that a rejected capture of a binding with an
    /// assignment crosses (compiler.md §374 rule 15).
    rejected: HashSet<hir::LambdaId>,
    /// The kind of use of the next read of a local (compiler.md §374
    /// rule 17).
    typed_use: Option<TypedUse>,
}

impl StayingLambdas {
    /// Records a capture that read a lambda as a staying lambda
    /// (compiler.md §376 rule 12).
    pub(crate) fn assume(&mut self, assumption: AssumedStaying) {
        self.assumed.push(assumption);
    }
}

/// The use of a read of a local, for the class of the rule 17 site
/// (compiler.md §374 rule 17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TypedUse {
    /// A use that needs the type: a member read, a call, an iteration, or
    /// a store through the local.
    Member,
    /// The tested receiver of an optional chain.
    Optional,
    /// A use that `tsc` accepts on `never`: an index read.
    Untyped,
}

/// The kind of receiver of a callback built-in (compiler.md §374 rule 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallbackReceiver {
    /// An array or a `FixedArray`.
    Array,
    /// A `Map`.
    Map,
    /// A `Set`.
    Set,
}

/// True when `name` is an instance method of the receiver in the method
/// table of the checker that takes a callback and calls it only during
/// the call (compiler.md §374 rule 2). Each such method is a callback
/// built-in.
pub(crate) fn callback_builtin(receiver: CallbackReceiver, name: &str) -> bool {
    match receiver {
        CallbackReceiver::Array => arr_method(name).is_some_and(hir::ArrFn::takes_callback),
        CallbackReceiver::Map => {
            map_method(name).is_some_and(|method| method.operation().takes_callback())
        }
        CallbackReceiver::Set => {
            set_method(name).is_some_and(|method| method.operation().takes_callback())
        }
    }
}

impl<'p> Checker<'p> {
    /// Records the callback argument of a callback built-in when the
    /// source writes an arrow there directly (compiler.md §374 rule 1).
    /// The callback is the first argument of each callback built-in.
    pub(crate) fn note_staying_callback(
        &mut self,
        receiver: &Type,
        name: &str,
        call: &ast::CallExpression<'_>,
    ) {
        let receiver = match self.apparent_type(receiver) {
            Type::Array(_) | Type::FixedArray(_, _) => CallbackReceiver::Array,
            Type::Map(_, _) => CallbackReceiver::Map,
            Type::Set(_) => CallbackReceiver::Set,
            _ => return,
        };
        if !callback_builtin(receiver, name) {
            return;
        }
        if let Some(ast::Expression::ArrowFunctionExpression(arrow)) = call
            .arguments
            .first()
            .and_then(ast::Argument::as_expression)
        {
            self.staying.callbacks.insert(arrow.span);
        }
    }

    /// Records the lambda `id` as a staying lambda when it is a sync
    /// lambda in a staying position (compiler.md §374 rule 1).
    pub(crate) fn note_staying_lambda(
        &mut self,
        arrow: &ast::ArrowFunctionExpression<'_>,
        called_at_once: bool,
        id: hir::LambdaId,
    ) {
        if !arrow.r#async && (called_at_once || self.staying.callbacks.contains(&arrow.span)) {
            self.staying.lambdas.insert(id);
            self.staying.spans.insert(arrow.span);
        }
    }

    /// Rejects each capture that read a lambda as a staying lambda when the
    /// check did not establish that lambda as one (compiler.md §376 rule
    /// 12). The check of each body is complete here, so the result does
    /// not depend on the order of the bodies.
    ///
    /// The first lambda that is not established is found one time for
    /// each set of writes, not for each capture, so the cost is linear in
    /// the captures plus the lambdas.
    pub(crate) fn report_unestablished_staying_lambdas(&mut self) {
        let assumed = std::mem::take(&mut self.staying.assumed);
        // Each assumption holds its `Arc`, so no address in the map is
        // reused while the map lives.
        let mut first_unestablished: HashMap<*const WriteIndex, Option<usize>> = HashMap::new();
        let mut reported = HashSet::new();
        for assumption in &assumed {
            let index = &assumption.writes.index;
            let site = *first_unestablished
                .entry(Arc::as_ptr(index))
                .or_insert_with(|| {
                    index
                        .staying
                        .iter()
                        .find(|(lambda, _)| {
                            #[cfg(test)]
                            super::body_check_cost::record_assumed_region();
                            !self.staying.spans.contains(lambda)
                        })
                        .map(|(_, site)| *site)
                });
            let Some(site) = site else {
                continue;
            };
            let (rejection, message) = assumption.rejection(site);
            if reported.insert((assumption.pos.clone(), message.clone())) {
                self.reject_subset(rejection, message, assumption.pos.clone());
            }
        }
    }

    /// Records each lambda that a rejected capture crosses: its body
    /// reports no dropped handle for the store of that capture
    /// (compiler.md §374 rule 15).
    pub(crate) fn note_rejected_capture(&mut self, fx: &FnCtx<'p>, crossed: usize) {
        for frame in fx.frames.iter().rev().take(crossed) {
            if let Some(id) = frame.lambda_id {
                self.staying.rejected.insert(id);
            }
        }
    }

    /// True when a rejected capture crosses the lambda `id`.
    pub(crate) fn has_rejected_capture(&self, id: hir::LambdaId) -> bool {
        self.staying.rejected.contains(&id)
    }

    /// Marks the next read of a local as a use of the kind `typed_use`
    /// when `operand` is a name (compiler.md §374 rule 17).
    pub(crate) fn mark_typed_use(&mut self, operand: &ast::Expression<'_>, typed_use: TypedUse) {
        self.staying.typed_use = matches!(
            super::expr::unparen_expr(operand),
            ast::Expression::Identifier(_)
        )
        .then_some(typed_use);
    }

    /// Marks the next read of a local, a name that the caller checks next.
    pub(crate) fn mark_typed_use_name(&mut self, typed_use: TypedUse) {
        self.staying.typed_use = Some(typed_use);
    }

    /// Ends a mark that no read took.
    pub(crate) fn clear_typed_use(&mut self) {
        self.staying.typed_use = None;
    }

    /// Rejects a read of a local that has the null fact and a non-null
    /// fact together: TypeScript reads the local as `null` there
    /// (compiler.md §374 rule 17). A use that needs a type is a form that
    /// `tsc` rejects; each other read is a form that `tsc` accepts. The
    /// tested receiver of an optional chain needs the null fact alone.
    pub(crate) fn reject_null_fact_read(&mut self, read: &hir::Expr, fx: &FnCtx<'p>) {
        let typed_use = self.staying.typed_use.take();
        let hir::ExprKind::Local(name, _, _) = &read.kind else {
            return;
        };
        let null = NarrowingFact::null_key(name);
        if fx.narrowed.get(null.as_str()).is_none() {
            return;
        }
        let non_null = fx
            .narrowed
            .get(name.as_str())
            .is_some_and(NarrowingFact::narrows_type);
        let site = match typed_use {
            Some(TypedUse::Optional) => RejectionSite::NullFactMemberUse,
            Some(TypedUse::Member) if non_null => RejectionSite::NullFactMemberUse,
            _ if non_null => RejectionSite::NullFactRead,
            _ => return,
        };
        self.reject_subset(
            site,
            format!(
                "TypeScript reads `{name}` as `null` here, and a store in a callback does \
                 not change that; declare `{name}` with `null as T | null`"
            ),
            read.pos.clone(),
        );
    }

    /// True when each of the `crossed` innermost frames is a staying
    /// lambda, so a capture by reference crosses only staying lambdas
    /// (compiler.md §374 rule 4).
    pub(crate) fn crosses_only_staying_lambdas(&self, fx: &FnCtx<'p>, crossed: usize) -> bool {
        fx.frames.iter().rev().take(crossed).all(|frame| {
            frame.is_lambda
                && frame
                    .lambda_id
                    .is_some_and(|id| self.staying.lambdas.contains(&id))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hir::{ArrFn, Callee, MapFn, SetFn};

    /// The callees of the three collection tables that run script code
    /// (`Callee::runs_script`), by receiver and name.
    fn script_callees() -> Vec<(CallbackReceiver, &'static str)> {
        let helpers = HashSet::new();
        let mut out = Vec::new();
        for function in ArrFn::ALL {
            if Callee::Arr(function).runs_script(&helpers) {
                out.push((CallbackReceiver::Array, function.name()));
            }
        }
        for function in MapFn::ALL {
            if Callee::Map(function).runs_script(&helpers) {
                out.push((CallbackReceiver::Map, function.name()));
            }
        }
        for function in SetFn::ALL {
            if Callee::Set(function).runs_script(&helpers) {
                out.push((CallbackReceiver::Set, function.name()));
            }
        }
        out
    }

    // compiler.md §374 rule 2: the derived set against the callees that
    // run script code. The one difference is `Map.groupBy`: it is a
    // static method, so it is not an instance method of the table, and
    // §374.4 keeps it out. Cost: table walks only, no program.
    #[test]
    fn the_derived_callback_builtins_are_the_script_callees_except_map_group_by() {
        let script = script_callees();
        let mut derived = Vec::new();
        for function in ArrFn::ALL {
            if callback_builtin(CallbackReceiver::Array, function.name()) {
                derived.push((CallbackReceiver::Array, function.name()));
            }
        }
        for function in MapFn::ALL {
            if callback_builtin(CallbackReceiver::Map, function.name()) {
                derived.push((CallbackReceiver::Map, function.name()));
            }
        }
        for function in SetFn::ALL {
            if callback_builtin(CallbackReceiver::Set, function.name()) {
                derived.push((CallbackReceiver::Set, function.name()));
            }
        }
        let only_script: Vec<_> = script.iter().filter(|c| !derived.contains(c)).collect();
        let only_derived: Vec<_> = derived.iter().filter(|c| !script.contains(c)).collect();
        assert_eq!(only_script, vec![&(CallbackReceiver::Map, "groupBy")]);
        assert!(only_derived.is_empty(), "{only_derived:?}");
        // Control: the set is not empty, and it holds each receiver kind.
        for (receiver, name) in [
            (CallbackReceiver::Array, "forEach"),
            (CallbackReceiver::Array, "sort"),
            (CallbackReceiver::Array, "flatMap"),
            (CallbackReceiver::Map, "forEach"),
            (CallbackReceiver::Set, "forEach"),
        ] {
            assert!(derived.contains(&(receiver, name)), "{receiver:?} {name}");
        }
        // Control: a method with no callback, and a static method, are out.
        assert!(!callback_builtin(CallbackReceiver::Array, "push"));
        assert!(!callback_builtin(CallbackReceiver::Array, "indexOf"));
        assert!(!callback_builtin(CallbackReceiver::Map, "groupBy"));
        assert!(!callback_builtin(CallbackReceiver::Set, "union"));
    }

    // The table fact `takes_callback` agrees with the signature: a method
    // takes a callback if and only if a parameter has a function type.
    #[test]
    fn takes_callback_agrees_with_each_signature() {
        fn parameter_is_function(signature: &str) -> bool {
            let parameters = signature
                .rfind("): ")
                .map_or(signature, |end| &signature[..end]);
            parameters.contains("=>")
        }
        for function in ArrFn::ALL {
            assert_eq!(
                function.takes_callback(),
                parameter_is_function(function.api_signature()),
                "{}",
                function.name()
            );
        }
        for function in MapFn::ALL {
            assert_eq!(
                function.takes_callback(),
                parameter_is_function(function.api_signature()),
                "{}",
                function.name()
            );
        }
        for function in SetFn::ALL {
            assert_eq!(
                function.takes_callback(),
                parameter_is_function(function.api_signature()),
                "{}",
                function.name()
            );
        }
    }
}
