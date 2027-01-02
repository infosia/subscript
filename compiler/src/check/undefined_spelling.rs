//! Boundary restrictions for the undefined spelling (§458.1 rule 3).

use super::rejection::{diagnostic, RejectionSite};
use super::{Checker, ScopeItem};
use crate::diag::{Diagnostic, Pos};
use crate::hir;
use crate::hir::spelling::TypeSlot;
use crate::types::Type;

/// Rejects storage and boundary slots with the undefined spelling (§458.1 rule 3).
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
    // §458.1 rule 3: descriptor type arguments keep their position restriction.
    pub(super) fn descriptor_nested_undefined(&mut self, ty: &Type) -> bool {
        fn holds(
            checker: &mut Checker<'_>,
            ty: &Type,
            seen: &mut Vec<crate::types::ClassId>,
        ) -> bool {
            let ty = checker.apparent_type(ty);
            if ty.holds_undefined() {
                return true;
            }
            if let Type::Class(id) = &ty {
                if seen.contains(id) {
                    return false;
                }
                seen.push(*id);
                if let Some((_, args)) = checker.instance_arguments.get(id).cloned() {
                    if args.iter().any(|arg| holds(checker, arg, seen)) {
                        return true;
                    }
                }
            }
            ty.contained_types()
                .iter()
                .any(|inner| holds(checker, inner, seen))
        }
        let ty = self.apparent_type(ty);
        let mut seen = Vec::new();
        if let Type::Class(id) = &ty {
            if let Some((_, args)) = self.instance_arguments.get(id).cloned() {
                return args.iter().any(|arg| holds(self, arg, &mut seen));
            }
        }
        ty.contained_types()
            .iter()
            .any(|inner| holds(self, inner, &mut seen))
    }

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
}

/// Checks one type slot using the whole-module spelling rule.
pub(super) fn type_diagnostic(ty: &Type, slot: TypeSlot, pos: &Pos) -> Option<Diagnostic> {
    if slot == TypeSlot::DefaultParameter && ty.absence() == Some(crate::types::Absence::Undefined)
    {
        let mut d = diagnostic(
            RejectionSite::UndefinedSpellingOutsideValue,
            "a default parameter cannot have the `undefined` spelling at its top level; use `T | null`",
            pos.clone(),
        );
        d.example = Some(&super::rejection::emission::DEFAULT_UNDEFINED);
        return Some(d);
    }
    if slot == TypeSlot::IndexSignature && ty.holds_undefined() {
        let mut d = diagnostic(
            RejectionSite::UndefinedSpellingOutsideValue,
            "a class index signature cannot hold the `undefined` spelling; use `T | null`",
            pos.clone(),
        );
        d.example = Some(&super::rejection::emission::INDEX_UNDEFINED);
        return Some(d);
    }
    (slot == TypeSlot::Storage && ty.holds_undefined()).then(|| {
        diagnostic(
            RejectionSite::UndefinedSpellingOutsideValue,
            OUTSIDE_VALUE_MESSAGE,
            pos.clone(),
        )
    })
}

pub(super) const OUTSIDE_VALUE_MESSAGE: &str =
    "the `undefined` spelling cannot cross a host boundary or occur in a storage-byte operation";
