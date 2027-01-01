//! The positions of the `undefined` spelling (compiler.md §195.1 rule 6,
//! §195.6 rule 1).

use super::rejection::{diagnostic, RejectionSite};
use super::{Checker, ScopeItem};
use crate::diag::{Diagnostic, Pos};
use crate::hir;
use crate::hir::spelling::TypeSlot;
use crate::types::Type;

/// Rejects each type that holds the `undefined` spelling outside the whole
/// type of a value, a local, or a function result (§195.1 rule 6).
///
/// The walk reads every type slot of the module, so an inferred type
/// argument, an array element, a closure result, and inferred storage each
/// reach it. A position reports once.
pub(super) fn outside_value_diagnostics(module: &mut hir::Module) -> Vec<Diagnostic> {
    let mut reported: Vec<Pos> = Vec::new();
    let mut diagnostics = Vec::new();
    hir::spelling::classes_and_globals(module, &mut |ty, slot, pos| {
        if let Some(diagnostic) = type_diagnostic(ty, slot, pos) {
            if !reported.contains(pos) {
                reported.push(pos.clone());
                diagnostics.push(diagnostic);
            }
        }
    });
    let mut functions = std::mem::take(&mut module.functions);
    let mut sites = None;
    let mut function_faults = Vec::new();
    for function in &mut functions {
        let mut faults = Vec::new();
        hir::spelling::function(function, &mut |ty, slot, pos| {
            if let Some(diagnostic) = type_diagnostic(ty, slot, pos) {
                faults.push(diagnostic);
            }
        });
        function_faults.push((
            function.position_source,
            function.symbol.full_text().to_owned(),
            faults,
        ));
    }
    let mut expanded: Vec<Diagnostic> = Vec::new();
    for (source, symbol, faults) in function_faults {
        if source != hir::PositionSource::Caller {
            if let Some(sites) = &sites {
                expanded.sort_by_key(|d| super::caller_sites::Sites::rank(sites, &d.pos));
            }
            diagnostics.append(&mut expanded);
            for diagnostic in faults {
                if !reported.contains(&diagnostic.pos) {
                    reported.push(diagnostic.pos.clone());
                    diagnostics.push(diagnostic);
                }
            }
            continue;
        }
        if faults.is_empty() {
            continue;
        }
        let sites = sites.get_or_insert_with(|| {
            super::caller_sites::reaching(
                &functions,
                &module.classes,
                &module.globals,
                &module.top_level,
            )
        });
        if let Some(positions) = sites.get(&symbol) {
            for diagnostic in faults {
                for pos in positions {
                    if !reported.contains(pos) {
                        reported.push(pos.clone());
                        let mut d = diagnostic.clone();
                        d.pos = pos.clone();
                        d.note = None;
                        expanded.push(d);
                    }
                }
            }
        }
    }
    if let Some(sites) = &sites {
        expanded.sort_by_key(|d| sites.rank(&d.pos));
    }
    diagnostics.append(&mut expanded);
    hir::spelling::for_each_type(module, &mut |ty, slot, pos| {
        if let Some(diagnostic) = type_diagnostic(ty, slot, pos) {
            if !reported.contains(pos) {
                reported.push(pos.clone());
                diagnostics.push(diagnostic);
            }
        }
    });
    module.functions = functions;
    diagnostics
}

impl Checker<'_> {
    /// Rejects a host entry whose signature holds the `undefined` spelling
    /// (§195.6 rule 1): C has one null pointer.
    pub(super) fn reject_undefined_host_entries(
        &mut self,
        exports: &[(String, ScopeItem, Pos, Option<Pos>)],
    ) {
        let mut function_indices = std::collections::HashMap::new();
        for (index, function) in self.functions.iter().enumerate() {
            function_indices
                .entry(function.symbol.full_text().to_string())
                .or_insert(index);
        }
        for (name, target, pos, _) in exports {
            let ScopeItem::Func(symbol) = target else {
                continue;
            };
            let Some(function) = function_indices
                .get(symbol)
                .and_then(|index| self.functions.get(*index))
            else {
                continue;
            };
            if self.apparent_type(&function.ret).holds_undefined()
                || function
                    .params
                    .iter()
                    .any(|param| !param.optional && self.apparent_type(&param.ty).holds_undefined())
            {
                let detail = if let Some(parameter) = function.params.iter().find(|param| {
                    !param.optional && self.apparent_type(&param.ty).holds_undefined()
                }) {
                    format!(
                        "has parameter `{}` of type `{}`",
                        parameter.name,
                        self.type_name(&parameter.ty)
                    )
                } else {
                    format!("returns `{}`", self.type_name(&function.ret))
                };
                self.reject_subset(
                    RejectionSite::UndefinedResultHostEntry,
                    format!(
                        "a function that crosses the C boundary has no `T | undefined`; entry export `{name}` {detail}"
                    ),
                    pos.clone(),
                );
            }
        }
    }

    /// Whether a function value of this signature result is rejected
    /// (§195.6 rule 2).
    pub(super) fn undefined_result_value(&mut self, result: &Type, pos: &Pos) -> bool {
        if !self.apparent_type(result).holds_undefined() {
            return false;
        }
        self.reject_subset(
            RejectionSite::UndefinedResultFunctionValue,
            "a function whose result is `T | undefined` may only be called",
            pos.clone(),
        );
        true
    }
}

/// Checks one type slot using the whole-module spelling rule.
pub(super) fn type_diagnostic(ty: &Type, slot: TypeSlot, pos: &Pos) -> Option<Diagnostic> {
    let outside = match slot {
        TypeSlot::Expression | TypeSlot::Local | TypeSlot::FunctionResult => {
            ty.holds_nested_undefined()
        }
        TypeSlot::Storage => ty.holds_undefined(),
        TypeSlot::Field | TypeSlot::Parameter | TypeSlot::Global => ty.holds_nested_undefined(),
    };
    outside.then(|| {
        diagnostic(
            RejectionSite::UndefinedSpellingOutsideValue,
            OUTSIDE_VALUE_MESSAGE,
            pos.clone(),
        )
    })
}

pub(super) const OUTSIDE_VALUE_MESSAGE: &str = "the `undefined` spelling is legal only as the whole type of a value, of a local, of a field, of a required parameter, of a module variable, or of a function result";
