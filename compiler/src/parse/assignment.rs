//! The assignment fact of each parameter and `let` binding (compiler.md §371 rules 1 and 2).
use oxc_ast::ast::VariableDeclarationKind;
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolFlags};
use oxc_span::GetSpan;
use std::collections::HashMap;

use super::{position, SourcePosition};
use crate::diag::Pos;

/// The assignment fact of one binding (compiler.md §371 rule 1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum BindingAssignment {
    /// The binding has no source binding of its own, or it is not a
    /// parameter, a `let`, or a `catch` binding.
    #[default]
    Unknown,
    /// No assignment names the binding after its declaration.
    Unassigned,
    /// The position of the first assignment that names the binding.
    Assigned(Pos),
    /// A `let` with no initializer and no assignment.
    NoInitializer,
}

/// Records the fact of each parameter, `let`, and `catch` binding of one
/// file. The key is the position of the binding name; a parameter also
/// has the position of its parameter node. The semantic model resolves
/// each reference to its binding, so the fact is by binding, not by name
/// (compiler.md §371 rule 2).
pub(super) fn facts(
    semantic: &Semantic<'_>,
    source: &SourcePosition,
    out: &mut HashMap<Pos, BindingAssignment>,
) {
    let scoping = semantic.scoping();
    let nodes = semantic.nodes();
    for symbol in scoping.symbol_ids() {
        let flags = scoping.symbol_flags(symbol);
        let variable = flags.intersects(
            SymbolFlags::FunctionScopedVariable
                | SymbolFlags::BlockScopedVariable
                | SymbolFlags::CatchVariable,
        );
        if !variable || flags.contains(SymbolFlags::ConstVariable) {
            continue;
        }
        let declaration = scoping.symbol_declaration(symbol);
        let kind = nodes.kind(declaration);
        // A `var` is not a binding of the language; it keeps no fact.
        if matches!(kind, AstKind::VariableDeclarator(_))
            && !matches!(
                nodes.parent_kind(declaration),
                AstKind::VariableDeclaration(list) if list.kind == VariableDeclarationKind::Let
            )
        {
            continue;
        }
        let write = scoping
            .get_resolved_references(symbol)
            .filter(|reference| reference.is_write())
            .map(|reference| nodes.kind(reference.node_id()).span().start)
            .min();
        let fact = match (write, kind) {
            (Some(start), _) => BindingAssignment::Assigned(position(source, source.base + start)),
            (None, AstKind::VariableDeclarator(declarator))
                if declarator.init.is_none() && !for_in_or_of(semantic, declaration) =>
            {
                BindingAssignment::NoInitializer
            }
            (None, _) => BindingAssignment::Unassigned,
        };
        let name = scoping.symbol_span(symbol).start;
        out.insert(position(source, source.base + name), fact.clone());
        if matches!(
            kind,
            AstKind::FormalParameter(_) | AstKind::FormalParameterRest(_)
        ) {
            out.insert(position(source, source.base + kind.span().start), fact);
        }
    }
}

/// Whether the declarator is the binding of a `for…of` or a `for…in`
/// (compiler.md §371 rule 6).
fn for_in_or_of(semantic: &Semantic<'_>, declarator: NodeId) -> bool {
    let nodes = semantic.nodes();
    let declaration = nodes.parent_id(declarator);
    matches!(
        nodes.parent_kind(declaration),
        AstKind::ForOfStatement(_) | AstKind::ForInStatement(_)
    )
}
