//! Staying lambdas: a sync lambda that runs only during the call that
//! creates it captures an assigned binding by reference (compiler.md
//! §374 rules 1 to 4).
use oxc_ast::ast;
use oxc_span::{GetSpan, Span};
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
    /// Typed named callback positions (compiler.md §399 rule 1).
    named_callbacks: HashSet<Span>,
    /// Captures that depend on direct argument lambdas (compiler.md §387 rule 11).
    called_assumed: Vec<(HashSet<Span>, RejectionSite, String, crate::diag::Pos)>,
    /// Each sync lambda in a staying position.
    pub(super) lambdas: super::transaction::Set<hir::LambdaId>,
    /// The span of each sync lambda in a staying position.
    spans: HashSet<Span>,
    /// Each capture by value that read a lambda as a staying lambda from
    /// the parse record (compiler.md §376 rule 12).
    assumed: Vec<AssumedStaying>,
    /// Each lambda that a rejected capture of a binding with an
    /// assignment crosses (compiler.md §374 rule 15).
    pub(super) rejected: super::transaction::Set<hir::LambdaId>,
    /// The kind of use of each marked operand, by the span of the operand
    /// (compiler.md §378 rules 8 and 9).
    typed_uses: Vec<(Span, TypedUse)>,
    /// Checked defaulted member reads (§441.1a).
    pub(super) descriptor_reads: HashSet<crate::diag::Pos>,
    /// Expression operands in a truth context (§447 rule 3).
    pub(super) truth_operands: HashSet<crate::diag::Pos>,
    /// Tested operands by their never-value key (§454 rule 3).
    pub(super) never_truth_operands: HashSet<(crate::diag::Pos, u32)>,
    /// Identifier operands that have a truth test (§447 rule 7).
    pub(super) truth_identifiers: HashSet<crate::diag::Pos>,
    /// Each descriptor operand permit, by position (§441.1a).
    pub(super) descriptor_permits: HashMap<crate::diag::Pos, super::descriptor_read::Permit>,
}

impl StayingLambdas {
    /// Records a capture that read a lambda as a staying lambda
    /// (compiler.md §376 rule 12).
    pub(crate) fn assume(&mut self, assumption: AssumedStaying) {
        self.assumed.push(assumption);
    }
}

/// The use of a read of a place, for the class of the null fact site
/// (compiler.md §374 rule 17, §378 rule 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TypedUse {
    /// A use that needs the type: a member read, a call, an iteration, or
    /// a store through the local.
    Member,
    /// An operand of compiler.md §402 rules 1 and 2.
    Join,
    /// The tested receiver of an optional chain.
    Optional,
    /// A use that `tsc` accepts on `never`: an index read.
    Untyped,
    /// The whole return operand (compiler.md §383 rule 1).
    Return,
    /// An equality operand (compiler.md §395 rule 1).
    Equality,
    /// A template span or string addition operand (§452 rule 3a).
    String,
    /// An argument with a declared parameter type (compiler.md §395 rule 1).
    Argument,
    /// An annotated initializer (compiler.md §395 rule 1).
    Binding,
    /// A value stored at a declared type (compiler.md §395 rule 1).
    Store,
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
    /// Records a literal callback (compiler.md §374 rule 1) or a named
    /// callback (compiler.md §399 rule 1) of a callback built-in.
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
        if let Some(ast::Expression::Identifier(name)) = call
            .arguments
            .first()
            .and_then(ast::Argument::as_expression)
        {
            self.staying.named_callbacks.insert(name.span);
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
        if !arrow.r#async
            && (called_at_once
                || self.staying.callbacks.contains(&arrow.span)
                || self.prog.paths.called.established.contains(&arrow.span))
        {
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
        for (spans, site, message, pos) in std::mem::take(&mut self.staying.called_assumed) {
            if spans.iter().any(|span| {
                !self.staying.spans.contains(span) && !self.staying.named_callbacks.contains(span)
            }) {
                self.reject_subset(site, message, pos);
            }
        }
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

    /// Marks the read of `operand` as a use of the kind `typed_use` when
    /// `operand` is a place that the source names: a name or a member
    /// (compiler.md §378 rule 9). The mark holds until
    /// [`Self::clear_typed_use`] of the same operand.
    pub(crate) fn mark_typed_use(&mut self, operand: &ast::Expression<'_>, typed_use: TypedUse) {
        let operand = super::expr::unparen_expr(operand);
        if matches!(
            operand,
            ast::Expression::Identifier(_)
                | ast::Expression::StaticMemberExpression(_)
                | ast::Expression::ConditionalExpression(_)
                | ast::Expression::LogicalExpression(_)
                | ast::Expression::CallExpression(_)
        ) {
            self.mark_typed_use_at(operand.span(), typed_use);
        }
    }

    /// Marks the read of the operand at `span` as a use of the kind
    /// `typed_use`.
    pub(crate) fn mark_typed_use_at(&mut self, span: Span, typed_use: TypedUse) {
        self.staying.typed_uses.push((span, typed_use));
    }

    /// Ends the mark of `operand`.
    pub(crate) fn clear_typed_use(&mut self, operand: &ast::Expression<'_>) {
        self.clear_typed_use_at(super::expr::unparen_expr(operand).span());
    }

    /// Ends the mark of the operand at `span`.
    pub(crate) fn clear_typed_use_at(&mut self, span: Span) {
        if let Some(index) = self
            .staying
            .typed_uses
            .iter()
            .rposition(|(marked, _)| *marked == span)
        {
            self.staying.typed_uses.remove(index);
        }
    }

    /// The kind of use of the read of the operand at `span`, if a caller
    /// marked it.
    pub(crate) fn typed_use_at(&self, span: Span) -> Option<TypedUse> {
        self.staying
            .typed_uses
            .iter()
            .rev()
            .find(|(marked, _)| *marked == span)
            .map(|(_, typed_use)| *typed_use)
    }

    /// §378 rule 8 and §402 rule 1 identify values TypeScript types as never.
    pub(crate) fn is_never_value(&self, read: &hir::Expr, fx: &FnCtx<'p>) -> bool {
        (fx.never_values.contains_key(&read.never_key())
            && matches!(
                read.kind,
                crate::hir::ExprKind::Cond { .. } | crate::hir::ExprKind::Call { .. }
            ))
            || super::expr::path_key(read).is_some_and(|path| {
                fx.narrowed
                    .get(NarrowingFact::null_key(&path).as_str())
                    .and_then(NarrowingFact::null_place)
                    .is_some()
                    && fx
                        .narrowed
                        .get(path.as_str())
                        .is_some_and(NarrowingFact::narrows_type)
            })
    }

    /// §452 rule 3a also checks the expression forms of §402 rule 1.
    pub(crate) fn reject_string_addition_read(&mut self, read: &hir::Expr, fx: &FnCtx<'p>) {
        if super::expr::path_key(read).is_none() && self.is_never_value(read, fx) {
            self.reject_subset(
                RejectionSite::NullFactMemberUse,
                "TypeScript types this expression as never. Use a declared type.",
                read.pos.clone(),
            );
        } else {
            self.reject_null_fact_read(read, Some(TypedUse::Member), fx);
        }
    }

    /// Rejects a read of a place that has the null fact and a non-null
    /// fact together: TypeScript reads the place as `null` there
    /// (compiler.md §378 rules 8 and 9). Each read position calls this
    /// check with the kind of its use; a store target is not a read. A
    /// use that needs a type is a form that `tsc` rejects; each other
    /// read is a form that `tsc` accepts. The tested receiver of an
    /// optional chain needs the null fact alone.
    pub(crate) fn reject_null_fact_read(
        &mut self,
        read: &hir::Expr,
        typed_use: Option<TypedUse>,
        fx: &FnCtx<'p>,
    ) {
        // §454 rules 2, 4 and 5: the truth check owns the diagnostic.
        if self
            .staying
            .never_truth_operands
            .contains(&read.never_key())
        {
            return;
        }
        let Some(path) = super::expr::path_key(read) else {
            return;
        };
        let Some(place) = fx
            .narrowed
            .get(NarrowingFact::null_key(&path).as_str())
            .and_then(NarrowingFact::null_place)
        else {
            return;
        };
        let non_null = fx
            .narrowed
            .get(path.as_str())
            .is_some_and(NarrowingFact::narrows_type);
        // compiler.md §383 rules 1 and 2: require a declared result
        // type, then use the return assignability check.
        let return_fits = matches!(typed_use, Some(TypedUse::Return))
            && fx.frames.last().is_some_and(|frame| {
                self.apparent_type(&frame.ret) != Type::Error
                    && self.place_value(&mut read.clone(), &frame.ret, fx)
            });
        let site = match typed_use {
            Some(TypedUse::Return) if return_fits => return,
            Some(
                TypedUse::String
                | TypedUse::Equality
                | TypedUse::Argument
                | TypedUse::Binding
                | TypedUse::Store
                | TypedUse::Join,
            ) => return,
            Some(TypedUse::Optional) => RejectionSite::NullFactMemberUse,
            Some(TypedUse::Member) if non_null => RejectionSite::NullFactMemberUse,
            _ if non_null => RejectionSite::NullFactRead,
            _ => return,
        };
        let message = if place.source.is_undefined()
            || fx
                .scopes
                .iter()
                .rev()
                .find_map(|scope| scope.vars.get(&place_name(read)))
                .is_some_and(|local| {
                    self.apparent_type(&local.ty).absence()
                        == Some(crate::types::Absence::Undefined)
                }) {
            undefined_fact_message(&place_name(read), place.source)
        } else {
            null_fact_message(&place_name(read), place.source)
        };
        self.reject_subset(site, message, read.pos.clone());
    }

    /// Records each direct argument assumption of crossed called lambdas (compiler.md §387 rule 11).
    pub(crate) fn note_called_capture(
        &mut self,
        fx: &FnCtx<'p>,
        crossed: usize,
        rejection: (RejectionSite, String),
        pos: &crate::diag::Pos,
    ) {
        let record = &self.prog.paths.called;
        let mut pending: Vec<_> = record
            .established
            .iter()
            .copied()
            .filter(|span| {
                fx.frames
                    .iter()
                    .rev()
                    .take(crossed)
                    .any(|frame| frame.start == span.start)
            })
            .collect();
        let mut visited = HashSet::new();
        let mut assumptions = HashSet::new();
        while let Some(span) = pending.pop() {
            if !visited.insert(span) {
                continue;
            }
            if let Some(candidate) = record.candidates.get(&span) {
                assumptions.extend(candidate.assumptions.iter().copied());
                assumptions.extend(candidate.callbacks.iter().copied());
                for (_, dependencies) in &candidate.calls {
                    pending.extend(dependencies.iter().copied());
                }
            }
        }
        if !assumptions.is_empty() {
            self.staying
                .called_assumed
                .push((assumptions, rejection.0, rejection.1, pos.clone()));
        }
    }

    /// True when the outermost crossed lambda is called locally (compiler.md §387 rule 4).
    pub(crate) fn called_capture(&self, fx: &FnCtx<'p>, crossed: usize) -> bool {
        let start = super::write_position::capture_start(fx, crossed);
        self.prog
            .paths
            .called
            .established
            .iter()
            .any(|span| span.start == start)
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

/// The message of a read of a place that TypeScript reads as `null`
/// (compiler.md §378 rule 9).
pub(super) fn null_fact_message(place: &str, source: super::narrowing_fact::NullSource) -> String {
    let (origin, remedy) = match source {
        super::narrowing_fact::NullSource::UndefinedStore(_)
        | super::narrowing_fact::NullSource::UndefinedTest(_) => {
            return undefined_fact_message(place, source)
        }
        super::narrowing_fact::NullSource::Store(line) => (
            format!("store at line {line}"),
            "Write `null as T | null` in that store.",
        ),
        super::narrowing_fact::NullSource::Test(line) => (
            format!("test at line {line}"),
            "Read the value before the null test.",
        ),
    };
    format!(
        "TypeScript keeps the null fact for `{place}` from the {origin}. \
         Calls do not change that fact. Equality operands, declared parameter arguments, annotated bindings, declared field or binding stores, and direct returns accept the narrowed place. Inferred `const` copies and switch subjects also accept it. Template spans, string addition operands, and truth tests of nullable types with no false value also accept it. \
         {remedy}"
    )
}

/// The source spelling of a place that has a path key.
pub(super) fn place_name(place: &hir::Expr) -> String {
    match &place.kind {
        hir::ExprKind::Local(name, _, _) => name.clone(),
        hir::ExprKind::Global(symbol, _) => symbol.source_name(),
        hir::ExprKind::This => "this".to_string(),
        hir::ExprKind::Field { obj, name } => format!("{}.{name}", place_name(obj)),
        _ => String::new(),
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

/// §450 rule 11: the declared type supplies the absence spelling.
pub(super) fn undefined_fact_message(
    place: &str,
    source: super::narrowing_fact::NullSource,
) -> String {
    let (origin, remedy) = match source {
        super::narrowing_fact::NullSource::Store(line)
        | super::narrowing_fact::NullSource::UndefinedStore(line) => (
            format!("store at line {line}"),
            "Assign a present value before reading the place.",
        ),
        super::narrowing_fact::NullSource::Test(line)
        | super::narrowing_fact::NullSource::UndefinedTest(line) => (
            format!("test at line {line}"),
            "Read the value before the undefined test.",
        ),
    };
    format!("TypeScript keeps the undefined fact for `{place}` from the {origin}. Calls do not change that fact. Equality operands, declared parameter arguments, annotated bindings, declared binding stores, and direct returns accept the narrowed place. Inferred `const` copies and switch subjects also accept it. Template spans, string addition operands, and truth tests of nullable types with no false value also accept it. {remedy}")
}
