//! The positions of `A | null` for a string-literal alias `A`
//! (compiler.md §407 rules 7, 8, and 11).

use std::collections::HashSet;

use super::rejection::{diagnostic, RejectionSite};

use crate::diag::{Diagnostic, Pos};
use crate::hir;
use crate::hir::nullable_alias::nested_position;
use crate::types::Type;

/// The S011 text of a nested `A | null` (§407 rules 7 and 11). `name`
/// is the nullable type, and `position` is the text of its position.
pub(super) fn nested_message(name: &str, position: &str) -> String {
    format!(
        "unions are limited to `Ref | null`; a string-literal alias `{name}` is legal only as the whole type of a value, not as {position}"
    )
}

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
    /// Adds the diagnostic at `pos` once for the declaration at `key`.
    fn push_for(&mut self, message: String, pos: &Pos, key: &Pos) {
        if !self.reported.insert(key.clone()) {
            return;
        }
        self.diagnostics.push(diagnostic(
            RejectionSite::NullableNonReference,
            message,
            pos.clone(),
        ));
    }

    /// Adds the diagnostic of the declaration at `pos`.
    fn push(&mut self, message: String, pos: &Pos) {
        self.push_for(message, pos, pos);
    }
}

/// The declaration that holds each type slot of a declaration walk: an
/// expression slot on the line of the last declaration, at or after its
/// column, is a part of its initializer.
#[derive(Default)]
struct DeclarationKey {
    declaration: Option<Pos>,
    expression: Option<(u32, u32)>,
}

impl DeclarationKey {
    /// The key of the slot at `pos`. A slot that is not an expression
    /// starts a declaration, unless it is the binding type of the
    /// expression at the same position (a read or a capture).
    fn key(&mut self, slot: hir::spelling::TypeSlot, pos: &Pos) -> Option<Pos> {
        if slot == hir::spelling::TypeSlot::Expression {
            self.expression = Some((pos.line, pos.col));
            return self
                .declaration
                .as_ref()
                .filter(|declaration| {
                    declaration.file == pos.file
                        && declaration.line == pos.line
                        && declaration.col <= pos.col
                })
                .cloned();
        }
        if self.expression != Some((pos.line, pos.col)) {
            self.declaration = Some(pos.clone());
        }
        None
    }
}

/// The position of each read of a declared value: a binding, a field, an
/// element, a length, and a call result. Its type is the type of a
/// declaration that the check visits. The position of a binding that the
/// checker makes for such a read, as the subject of a `for…of`, is a
/// read too: the source declares no binding there.
fn read_positions(module: &hir::Module) -> HashSet<Pos> {
    fn statement(value: &hir::Stmt, reads: &mut HashSet<Pos>) {
        if let hir::Stmt::Let { name, pos, .. } = value {
            if name.starts_with("[[") {
                reads.insert(pos.clone());
            }
        }
        children(value.children(), reads);
    }
    fn expression(value: &hir::Expr, reads: &mut HashSet<Pos>) {
        if matches!(
            value.kind,
            hir::ExprKind::Local(..)
                | hir::ExprKind::Global(..)
                | hir::ExprKind::Field { .. }
                | hir::ExprKind::Index { .. }
                | hir::ExprKind::Call { .. }
                | hir::ExprKind::AsyncCall { .. }
        ) {
            reads.insert(value.pos.clone());
        }
        children(value.children(), reads);
    }
    fn children(nodes: Vec<hir::HirChild<'_>>, reads: &mut HashSet<Pos>) {
        for child in nodes {
            match child {
                hir::HirChild::Expr(child) => expression(child, reads),
                hir::HirChild::Stmt(child) => statement(child, reads),
            }
        }
    }
    let mut reads = HashSet::new();
    let declared = module.functions.iter().chain(
        module
            .classes
            .iter()
            .flat_map(|class| class.ctor.iter().chain(&class.methods)),
    );
    for function in declared {
        for default in function
            .params
            .iter()
            .filter_map(|param| param.default.as_ref())
        {
            expression(default, &mut reads);
        }
        for value in &function.body {
            statement(value, &mut reads);
        }
    }
    let initializers = module
        .classes
        .iter()
        .flat_map(|class| class.fields.iter().filter_map(|field| field.init.as_ref()))
        .chain(module.globals.iter().map(|global| &global.init));
    for init in initializers {
        expression(init, &mut reads);
    }
    for value in &module.top_level {
        statement(value, &mut reads);
    }
    reads
}

/// The nullable alias of `ty` in any position, a value position
/// included: a boundary has no C form for it (§407 rule 8).
pub(super) fn boundary_type(ty: &Type) -> Option<&Type> {
    nested_position(ty, Some(hir::nullable_alias::TYPE_ARGUMENT)).map(|(_, ty)| ty)
}

/// Rejects each nested `A | null` (§407 rule 7) and each boundary
/// position (§407 rule 8), then maps the module to the representation of
/// §407 rule 10, and runs the total check of that rule on the mapped
/// module. Returns the diagnostics; the module is mapped only if no
/// position is rejected.
pub(super) fn represent(module: &mut hir::Module) -> Vec<Diagnostic> {
    let mut report = Report {
        reported: HashSet::new(),
        diagnostics: Vec::new(),
    };
    let aliases = module.string_aliases.clone();
    let mut found: Vec<(String, &'static str, Pos, Pos)> = Vec::new();
    let mut declarations = DeclarationKey::default();
    hir::spelling::for_each_type(module, &mut |ty, slot, pos| {
        let key = declarations.key(slot, pos);
        if let Some((position, nullable)) = nested_position(ty, None) {
            found.push((
                hir::nullable_alias::type_text(&aliases, nullable),
                position,
                pos.clone(),
                key.unwrap_or_else(|| pos.clone()),
            ));
        }
    });
    // §407 rule 7: one declaration gives one diagnostic, so a read of the
    // declared value gives none.
    let reads = if found.is_empty() {
        HashSet::new()
    } else {
        read_positions(module)
    };
    for (name, position, pos, key) in found.iter().filter(|(_, _, pos, _)| !reads.contains(pos)) {
        report.push_for(nested_message(name, position), pos, key);
    }
    // §407 rule 7: the result of an async function is `Promise<T>`.
    let async_functions = module
        .functions
        .iter()
        .chain(module.classes.iter().flat_map(|class| &class.methods))
        .filter(|declared| declared.is_async);
    for declared in async_functions {
        if let Some((position, nullable)) =
            nested_position(&declared.ret, Some("the result of an async function"))
        {
            report.push(
                nested_message(
                    &hir::nullable_alias::type_text(&aliases, nullable),
                    position,
                ),
                &declared.pos,
            );
        }
    }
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
    hir::nullable_alias::represent(module);
    // §407 rule 10: a `null` reaches an alias place only as the reserved
    // discriminant. A hit is a form that the mapping does not read.
    hir::nullable_alias_flow::null_flows(module)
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
