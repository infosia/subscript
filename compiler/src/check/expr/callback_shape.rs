//! The arity and the shape of a built-in callback (compiler.md §235 rule
//! 4, §242, §244): the parameter lists that a method accepts, and the
//! check of a checked callback value against them.

use crate::check::rejection::RejectionSite;

use crate::check::{Checker, FnCtx};
use crate::diag::Pos;
use crate::hir::{self, ArrFn};
use crate::types::Type;

use super::method::counted_method_message;
use super::CallbackSpec;

impl<'p> Checker<'p> {
    /// Uses §143 rule 1b for parameter types and exact project kinds for concrete callback types.
    fn callback_type_fits(&self, from: &Type, to: &Type) -> bool {
        if self.involves_type_parameter(from) || self.involves_type_parameter(to) {
            self.assignable(from, to)
        } else {
            // compiler.md §235 rule 4: a built-in callback takes rule 2.
            self.type_fits(from, to)
        }
    }

    /// Selects the contextual parameter list for a callback's source
    /// arity and emits the subset diagnostic when no accepted list has
    /// that length. With `fewer`, a lambda literal with fewer parameters
    /// takes the list of the smallest arity (compiler.md §244 rule 1); a
    /// function value with fewer parameters is padded by
    /// `expect_callback_shape`, or keeps this diagnostic.
    pub(super) fn callback_params_for_arity(
        &mut self,
        base: &[Type],
        (actual, fewer): (usize, bool),
        spec: CallbackSpec<'_>,
        pos: Pos,
    ) -> Option<Vec<Type>> {
        let CallbackSpec {
            method,
            q_rule,
            allow_index,
            array_container,
            ..
        } = spec;
        // compiler.md §244 rule 1: a lambda literal with fewer parameters
        // takes the place of the smallest arity.
        if actual == base.len() || (fewer && actual < base.len()) {
            return Some(base.to_vec());
        }
        if allow_index && actual == base.len() + 1 {
            let mut indexed = base.to_vec();
            indexed.push(Type::I32);
            return Some(indexed);
        }
        if allow_index && actual == base.len() + 2 {
            let actual = format!("{method} callback with the container parameter");
            let _ = self.reject_api_form("T[]", "callback(value, index, array)", &actual, pos);
            return None;
        }
        // Q27 and stdlib.md §10.4: the library callback includes the
        // container slot, except for FixedArray, sort, and Map.groupBy.
        let declared = if allow_index {
            base.len() + 1 + usize::from(array_container)
        } else if matches!(method, "Map.forEach" | "Set.forEach") {
            3
        } else {
            base.len()
        };
        if actual > declared {
            self.reject_subset(
                RejectionSite::CallbackExcessParameters,
                format!("`{method}` callback type declares {declared} parameter(s); got {actual}"),
                pos,
            );
            return None;
        }
        let diagnostic = crate::check::rejection::diagnostic(
            if method == "Set.forEach" && actual == 2 {
                RejectionSite::CallbackSetRepeatedValue
            } else {
                RejectionSite::CallbackParameterCount
            },
            if allow_index {
                format!(
                    "`{method}` callbacks take {} parameter(s), or {} with a trailing \
                     `i32` index; got {actual} (Q27)",
                    base.len(),
                    base.len() + 1,
                )
            } else if q_rule == "Q24" || q_rule == "Q27" {
                format!(
                    "`{method}` callbacks take exactly {} parameter(s); \
                     extra lib callback parameters are not accepted ({q_rule})",
                    base.len(),
                )
            } else {
                format!(
                    "`{method}` callbacks take exactly {} parameter(s); got {actual} ({q_rule})",
                    base.len(),
                )
            },
            pos,
        );
        self.diags.push(diagnostic);
        None
    }

    /// Rejects a callback value that the place takes only with an adapter
    /// it cannot have, with the cause (compiler.md §244 rule 4a, §246 rule
    /// 5, §320 rule 4): only a const local or a module `const` takes one;
    /// omitting defaults also requires a known function. Returns whether it gave
    /// the diagnostic. A lambda literal and a conditional get the type
    /// mismatch of the place or of their branches.
    fn reject_unadapted_callback(
        &mut self,
        checked: &hir::Expr,
        place: &Type,
        method: &str,
        fx: &FnCtx<'p>,
    ) -> bool {
        let defaulted = match &checked.kind {
            hir::ExprKind::FuncRef(symbol) => self
                .fn_sigs
                .get(symbol.full_text())
                .is_some_and(|sig| sig.params.iter().any(|p| p.has_default))
                .then(|| hir::source_name(symbol.full_text())),
            _ => None,
        };
        let fewer = match (self.function_of(&checked.ty), self.function_of(place)) {
            (Some(own), Some(place)) => own.params.len() < place.params.len(),
            _ => false,
        };
        let message = if let Some(name) = defaulted.filter(|_| fewer) {
            format!(
                "`{method}` callback `{name}` has fewer parameters than the place and a default parameter, which has no adapter; use a lambda that calls it"
            )
        } else if self.needs_adapter_name(checked, place, fx) {
            format!(
                "`{method}` {}",
                self.adapter_name_message(checked, place, "callback")
            )
        } else {
            return false;
        };
        self.reject_subset(
            if self
                .function_of(&checked.ty)
                .zip(self.function_of(place))
                .is_some_and(|(own, place)| own.params.len() > place.params.len())
            {
                RejectionSite::FunctionDefaultsCallbackNeedsConstName
            } else if fx.parameter_value(checked) {
                RejectionSite::CallbackParameterNeedsConstName
            } else {
                RejectionSite::CallbackFewerParametersUnadapted
            },
            message,
            checked.pos.clone(),
        );
        true
    }

    /// Validates a checked callback value against the method's accepted
    /// parameter list or lists (and return type, when it is not inferred);
    /// returns the value unchanged on success and a poisoned expression
    /// after the mismatch diagnostic otherwise.
    pub(super) fn expect_callback_shape(
        &mut self,
        mut checked: hir::Expr,
        (params, ret): (&[Type], Option<&Type>),
        spec: CallbackSpec<'_>,
        fx: &FnCtx<'p>,
    ) -> hir::Expr {
        // compiler.md §320 rule 4a: groupBy fills a defaulted index.
        // Its one-parameter library type still excludes a required index.
        let spec = CallbackSpec {
            allow_index: spec.allow_index
                || (spec.method == "Map.groupBy"
                    && self
                        .function_value_required(&checked, fx)
                        .is_some_and(|required| required <= params.len())),
            ..spec
        };
        let CallbackSpec {
            method,
            allow_index,
            ..
        } = spec;
        // compiler.md §320 rule 4a: an excluded library argument keeps
        // the pin's arity diagnostic, even when its parameter has a default.
        let excludes_filled_parameter = |arity: usize| {
            let accepted = params.len() + usize::from(allow_index);
            arity > accepted && spec.runtime_arity > accepted
        };
        // compiler.md §247 rule 1: a callback that fits a place with the
        // result `void`, except for the handle that the place drops, names
        // the handle. A counted result that is not a handle keeps §171.
        if let (Some(ret), Type::Func(own)) = (ret, self.apparent_type(&checked.ty)) {
            let mut place = params.to_vec();
            if allow_index && own.params.len() == params.len() + 1 {
                place.push(Type::I32);
            }
            let place = Type::func(place, ret.clone());
            if let Some(handle) = self.dropped_handle(&checked, &place, fx) {
                let message = format!(
                    "`{method}` {}",
                    self.dropped_handle_message(&checked, &handle, &place, "callback")
                );
                self.reject_subset(
                    if ArrFn::ALL
                        .iter()
                        .any(|operation| operation.name() == method)
                    {
                        RejectionSite::ArrayCallbackDropsAsyncHandle
                    } else {
                        RejectionSite::VoidPlaceDropsAsyncHandle
                    },
                    message,
                    checked.pos.clone(),
                );
                return self.err_expr(checked.pos);
            }
        }
        // compiler.md §244 rule 1 and §320 rule 4a: use the parameters the
        // method passes, including the index before any omitted defaults.
        if let Type::Func(own) = self.apparent_type(&checked.ty) {
            let mut place = params.to_vec();
            if allow_index && own.params.len() > params.len() {
                place.push(Type::I32);
            }
            let place = Type::func(place, ret.cloned().unwrap_or(own.ret));
            if !excludes_filled_parameter(own.params.len()) {
                self.discard_function_result(&mut checked, &place, fx);
            }
        }
        let counted_callback = matches!(method, "Map.groupBy" | "Map.forEach")
            || ArrFn::ALL.iter().any(|operation| {
                operation.name() == method
                    && operation.counted_class() == hir::CountedArrayMethod::Callback
            });
        if counted_callback {
            if let Type::Func(function) = self.apparent_type(&checked.ty) {
                // compiler.md §373 rule 1: `map` takes a callback result
                // that is a handle. Each other counted result stays
                // rejected (rule 10).
                let map_handle = method == "map"
                    && matches!(self.apparent_type(&function.ret), Type::AsyncHandle(_));
                if !map_handle
                    && !self.instance_restriction(
                        crate::check::opaque::InstanceRestriction::ArrayElementKind,
                        &function.ret,
                    )
                    && self.apparent_type(&function.ret).counted_type().is_some()
                {
                    let diagnostic = crate::check::rejection::diagnostic(
                        RejectionSite::ArrayMapResult,
                        counted_method_message(
                            &self.apparent_type(&function.ret),
                            format!("`{method}` cannot carry a counted callback result (§171)"),
                        ),
                        checked.pos.clone(),
                    );
                    self.diags.push(diagnostic);
                    return self.err_expr(checked.pos);
                }
                if let Some(parameter) = function.params.iter().find(|parameter| {
                    !self.instance_restriction(
                        crate::check::opaque::InstanceRestriction::ArrayElementKind,
                        parameter,
                    ) && self.apparent_type(parameter).counted_type().is_some()
                }) {
                    self.reject_subset(
                        RejectionSite::ArrayElementDomain,
                        counted_method_message(
                            &self.apparent_type(parameter),
                            format!("`{method}` cannot carry a counted callback parameter (§171)"),
                        ),
                        checked.pos.clone(),
                    );
                    return self.err_expr(checked.pos);
                }
            }
        }
        let ok = match &self.apparent_type(&checked.ty) {
            Type::Error => true,
            Type::Func(ft) => {
                let indexed = allow_index
                    && ft.params.len() == params.len() + 1
                    && ft.params[..params.len()]
                        .iter()
                        .zip(params)
                        .all(|(actual, expected)| self.callback_type_fits(expected, actual))
                    && ft.params.last() == Some(&Type::I32);
                ((ft.params.len() == params.len()
                    && ft
                        .params
                        .iter()
                        .zip(params)
                        .all(|(actual, expected)| self.callback_type_fits(expected, actual)))
                    || indexed)
                    && ret.is_none_or(|r| self.callback_type_fits(&ft.ret, r))
            }
            _ => false,
        };
        if ok {
            return self.place_callback_value(checked, params, ret, fx);
        }
        if let Type::Func(ft) = &self.apparent_type(&checked.ty) {
            let accepted_arity = ft.params.len() == params.len()
                || (allow_index && ft.params.len() == params.len() + 1);
            // compiler.md §244 rule 4a: a value with fewer parameters that
            // rule 1 does not take names its cause, or gets the type
            // mismatch of the place below. Only a value with more
            // parameters than the place allows reaches the arity diagnostic.
            let mut place = params.to_vec();
            if allow_index && ft.params.len() > params.len() {
                place.push(Type::I32);
            }
            let place = Type::func(place, ret.cloned().unwrap_or(ft.ret.clone()));
            if !excludes_filled_parameter(ft.params.len())
                && self.reject_unadapted_callback(&checked, &place, method, fx)
            {
                return self.err_expr(checked.pos);
            }
            if ft.params.len() > params.len() && !accepted_arity {
                let pos = checked.pos.clone();
                let _ = self.callback_params_for_arity(
                    params,
                    (ft.params.len(), false),
                    spec,
                    pos.clone(),
                );
                return self.err_expr(pos);
            }
        }
        let got = self.type_name(&checked.ty);
        let wanted: Vec<String> = params.iter().map(|t| self.type_name(t)).collect();
        let wanted = if allow_index {
            format!("({}) or ({}, i32)", wanted.join(", "), wanted.join(", "))
        } else {
            format!("({})", wanted.join(", "))
        };
        let ret_n = match ret {
            Some(r) => self.type_name(r),
            None => "…".to_string(),
        };
        self.reject_subset(
            if matches!(self.apparent_type(&checked.ty), Type::Func(_)) {
                RejectionSite::CollectionCallbackTypeMismatch
            } else {
                RejectionSite::CollectionCallbackNotFunction
            },
            format!(
                "type mismatch: the `{}` callback expects `{}` => {}, got `{}`",
                method, wanted, ret_n, got
            ),
            checked.pos.clone(),
        );
        self.err_expr(checked.pos)
    }
}
