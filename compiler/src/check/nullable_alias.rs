//! The positions of `A | null` for a string-literal alias `A`
//! (compiler.md §433 and §407 rule 8).

use std::collections::HashSet;

use super::rejection::{diagnostic, RejectionSite};

use crate::diag::{Diagnostic, Pos};
use crate::hir;
use crate::hir::nullable_alias::nested_alias;
use crate::types::Type;

/// The S011 text of a boundary `A | null` (§407 rule 8). `declaration`
/// names the declaration that crosses the C boundary.
pub(super) fn boundary_message(name: &str, declaration: &str) -> String {
    format!(
        "unions are limited to `Ref | null`; {declaration} crosses the C boundary, and `{name}` of a string-literal alias has no C form"
    )
}

/// The S011 text of an `A | null` field of a `@ValueType` class (§407
/// rule 8). `name` is the alias, `field` the field, and `class` the class.
pub(super) fn value_field_message(name: &str, field: &str, class: &str) -> String {
    format!(
        "unions are limited to `Ref | null`; the field `{field}` of the value class `{class}` cannot have the type `{name} | null`: a value class has the layout of its C struct, and has no nullable alias field"
    )
}

/// Collects the diagnostics, one for each declaration: the annotation
/// and the initializer of one declaration give one diagnostic, and two
/// declarations on one line give two.
struct Report {
    reported: HashSet<Pos>,
    diagnostics: Vec<Diagnostic>,
}

impl Report {
    /// Adds the diagnostic of the declaration at `pos` once.
    fn push(&mut self, message: String, pos: &Pos) {
        if !self.reported.insert(pos.clone()) {
            return;
        }
        self.diagnostics.push(diagnostic(
            RejectionSite::NullableNonReference,
            message,
            pos.clone(),
        ));
    }
}

/// The nullable alias of `ty` in any position, a value position
/// included: a boundary has no C form for it (§407 rule 8).
pub(super) fn boundary_type(ty: &Type) -> Option<&Type> {
    nested_alias(ty)
}

/// Rejects each boundary position (§407 rule 8), then maps the module
/// to the representation of §407 rule 10, and runs its total check on the mapped
/// module. Returns the diagnostics; the module is mapped only if no
/// position is rejected.
pub(super) fn represent(module: &mut hir::Module) -> Vec<Diagnostic> {
    let mut report = Report {
        reported: HashSet::new(),
        diagnostics: Vec::new(),
    };
    let aliases = module.string_aliases.clone();
    // §407 rule 8: a descriptor crosses the C boundary by value. The
    // class check rejects a field of a value class, and the mirror check
    // a member of a boundary class.
    for class in module.classes.iter().filter(|class| class.is_descriptor) {
        for field in &class.fields {
            if let Some(nullable) = boundary_type(&field.ty) {
                let declaration = format!(
                    "the field `{}` of `{}`",
                    hir::source_name(&field.name),
                    hir::source_name(&class.name)
                );
                report.push(
                    boundary_message(
                        &hir::nullable_alias::type_text(&aliases, nullable),
                        &declaration,
                    ),
                    &field.pos,
                );
            }
        }
    }
    // §407 rule 8: a foreign signature crosses the C boundary.
    for foreign in &module.foreign_fns {
        let nullable = foreign
            .params
            .iter()
            .map(|parameter| &parameter.ty)
            .chain(std::iter::once(&foreign.ret))
            .find_map(boundary_type);
        if let Some(nullable) = nullable {
            let declaration = format!("the foreign function `{}`", foreign.name);
            report.push(
                boundary_message(
                    &hir::nullable_alias::type_text(&aliases, nullable),
                    &declaration,
                ),
                &foreign.pos,
            );
        }
    }
    if !report.diagnostics.is_empty() {
        return report.diagnostics;
    }
    let invalid_zeros = hir::nullable_alias_flow::nullable_zeros(module);
    if !invalid_zeros.is_empty() {
        return invalid_zeros.into_iter().map(|pos| diagnostic(
            RejectionSite::NullableAliasNullFlow,
            "internal error: a nullable string-literal alias has a Zero expression (compiler.md §429 rule 3)".to_owned(), pos)).collect();
    }
    let invalid_switches = hir::nullable_alias_flow::switch_exits(module);
    if !invalid_switches.is_empty() {
        return invalid_switches.into_iter().map(|pos| diagnostic(
            RejectionSite::NullableAliasNullFlow,
            "internal error: a nullable alias switch has no null exit (compiler.md §428 rule 9)".to_owned(), pos)).collect();
    }
    let invalid_flows = hir::nullable_alias::represent(module);
    // §407 rule 10: a `null` reaches an alias place only as the reserved
    // discriminant. A hit is a form that the mapping does not read.
    invalid_flows
        .into_iter()
        .map(|pos| {
            diagnostic(
                RejectionSite::NullableAliasNullFlow,
                "internal error: a `null` reaches a string-literal alias place with no reserved discriminant (compiler.md §407 rule 10)".to_owned(),
                pos,
            )
        })
        .collect()
}
