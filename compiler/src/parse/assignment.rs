//! The assignment fact of each parameter and `let` binding (compiler.md §371 rules 1 and 2),
//! and the path candidates of each binding (compiler.md §375 rule 9).
use oxc_ast::ast::{MethodDefinitionKind, PropertyKey, VariableDeclarationKind};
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
    /// The positions of the first and the last assignment that name the
    /// binding (compiler.md §374 rule 15).
    Assigned(Pos, Pos),
    /// The variable of a `for…of` with an assignment: the positions of the
    /// first and the last assignment (compiler.md §374 rule 10).
    AssignedLoopVariable(Pos, Pos),
    /// A `let` with no initializer and no assignment.
    NoInitializer,
    /// A binding of a value type with no assignment of its own and a path
    /// store: the positions of the first and the last path store
    /// (compiler.md §375 rules 5 and 9).
    PathStored(Pos, Pos),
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
        let writes = || {
            scoping
                .get_resolved_references(symbol)
                .filter(|reference| reference.is_write())
                .map(|reference| nodes.kind(reference.node_id()).span().start)
        };
        let write = writes().min().zip(writes().max());
        let at = |start: u32| position(source, source.base + start);
        let fact = match (write, kind) {
            (Some((first, last)), AstKind::VariableDeclarator(_))
                if for_in_or_of(semantic, declaration) =>
            {
                BindingAssignment::AssignedLoopVariable(at(first), at(last))
            }
            (Some((first, last)), _) => BindingAssignment::Assigned(at(first), at(last)),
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

impl BindingAssignment {
    /// True for the variable of a `for…of` with an assignment
    /// (compiler.md §374 rule 10).
    pub(crate) fn is_loop_variable(&self) -> bool {
        matches!(self, Self::AssignedLoopVariable(..))
    }

    /// The position of the last assignment, if the binding has one.
    pub(crate) fn last_assignment(&self) -> Option<&Pos> {
        match self {
            Self::Assigned(_, last)
            | Self::AssignedLoopVariable(_, last)
            | Self::PathStored(_, last) => Some(last),
            Self::Unknown | Self::Unassigned | Self::NoInitializer => None,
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

/// One step of a path from its root (compiler.md §375 rule 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PathStep {
    /// A named member: a field, a method, or a read accessor.
    Member(String),
    /// An element at an index.
    Element,
}

/// The use of a path at its end (compiler.md §375 rules 1 and 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PathEnd {
    /// The target of an assignment, a compound assignment, `++`, or `--`.
    Store,
    /// The callee of a call. The last step names the method.
    Call,
    /// Each other use. Only a read accessor can store in this use.
    Read,
}

/// A path that the parse stage records for the checker: the steps from
/// the root, the use at the end, and the position of the path. The
/// checker reads the type of each step (compiler.md §375 rule 9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PathCandidate {
    /// The steps from the root, in source order.
    pub steps: Vec<PathStep>,
    /// The use of the path.
    pub end: PathEnd,
    /// The position of the path.
    pub at: Pos,
}

/// The paths with the root `this` in one instance method or read
/// accessor (compiler.md §375 rule 4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct MemberPaths {
    /// True for a read accessor.
    pub getter: bool,
    /// The paths, in source order.
    pub paths: Vec<PathCandidate>,
}

/// The path candidates of a program (compiler.md §375 rule 9).
#[derive(Debug, Clone, Default)]
pub(crate) struct PathCandidates {
    /// The paths of each binding, in source order, by the position of the
    /// binding name. A parameter also has the position of its parameter
    /// node.
    pub bindings: HashMap<Pos, Vec<PathCandidate>>,
    /// The paths with the root `this` of each instance method and read
    /// accessor, by the position of the class name, then by member name.
    pub members: HashMap<Pos, HashMap<String, MemberPaths>>,
}

/// Records the path candidates of one file: each path with a binding of
/// the file or `this` as its root (compiler.md §375 rules 1, 3, and 9).
/// A read with no named member is not a candidate: only a read accessor
/// stores in a read.
pub(super) fn path_candidates(
    semantic: &Semantic<'_>,
    source: &SourcePosition,
    out: &mut PathCandidates,
) {
    let scoping = semantic.scoping();
    let nodes = semantic.nodes();
    let at = |start: u32| position(source, source.base + start);
    for symbol in scoping.symbol_ids() {
        let flags = scoping.symbol_flags(symbol);
        if !flags.intersects(
            SymbolFlags::FunctionScopedVariable
                | SymbolFlags::BlockScopedVariable
                | SymbolFlags::CatchVariable,
        ) {
            continue;
        }
        let mut paths: Vec<(u32, PathCandidate)> = scoping
            .get_resolved_references(symbol)
            .filter_map(|reference| path_from(semantic, reference.node_id(), source))
            .collect();
        if paths.is_empty() {
            continue;
        }
        paths.sort_by_key(|(start, _)| *start);
        let paths: Vec<_> = paths.into_iter().map(|(_, path)| path).collect();
        let declaration = scoping.symbol_declaration(symbol);
        let kind = nodes.kind(declaration);
        if matches!(
            kind,
            AstKind::FormalParameter(_) | AstKind::FormalParameterRest(_)
        ) {
            out.bindings.insert(at(kind.span().start), paths.clone());
        }
        out.bindings
            .insert(at(scoping.symbol_span(symbol).start), paths);
    }
    for node in nodes.iter() {
        if !matches!(node.kind(), AstKind::ThisExpression(_)) {
            continue;
        }
        let Some((class, name, getter)) = this_member(semantic, node.id()) else {
            continue;
        };
        let Some((_, path)) = path_from(semantic, node.id(), source) else {
            continue;
        };
        let member = out
            .members
            .entry(at(class))
            .or_default()
            .entry(name)
            .or_default();
        member.getter = getter;
        member.paths.push(path);
    }
    for members in out.members.values_mut() {
        for member in members.values_mut() {
            member.paths.sort_by_key(|path| (path.at.line, path.at.col));
        }
    }
}

/// The path that starts at `root` and its start offset: each member and
/// index step with the root as its object, and the use of the last one.
fn path_from(
    semantic: &Semantic<'_>,
    root: NodeId,
    source: &SourcePosition,
) -> Option<(u32, PathCandidate)> {
    let nodes = semantic.nodes();
    let mut current = root;
    let mut steps = Vec::new();
    loop {
        let span = nodes.kind(current).span();
        let parent = nodes.parent_id(current);
        if parent == current {
            break;
        }
        match nodes.kind(parent) {
            AstKind::StaticMemberExpression(member) if member.object.span() == span => {
                steps.push(PathStep::Member(member.property.name.to_string()));
            }
            AstKind::ComputedMemberExpression(member) if member.object.span() == span => {
                steps.push(PathStep::Element);
            }
            AstKind::PrivateFieldExpression(member) if member.object.span() == span => {
                steps.push(PathStep::Member(super::private_name::member_name(
                    &member.field,
                )));
            }
            AstKind::ParenthesizedExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSSatisfiesExpression(_) => {}
            _ => break,
        }
        current = parent;
    }
    if steps.is_empty() {
        return None;
    }
    let span = nodes.kind(current).span();
    let end = match nodes.parent_kind(current) {
        AstKind::AssignmentExpression(assignment) if assignment.left.span() == span => {
            PathEnd::Store
        }
        AstKind::UpdateExpression(_)
        | AstKind::ArrayAssignmentTarget(_)
        | AstKind::AssignmentTargetRest(_)
        | AstKind::AssignmentTargetPropertyProperty(_) => PathEnd::Store,
        AstKind::AssignmentTargetWithDefault(target) if target.binding.span() == span => {
            PathEnd::Store
        }
        AstKind::ForOfStatement(statement) if statement.left.span() == span => PathEnd::Store,
        AstKind::ForInStatement(statement) if statement.left.span() == span => PathEnd::Store,
        AstKind::CallExpression(call) if call.callee.span() == span => PathEnd::Call,
        _ => PathEnd::Read,
    };
    if end == PathEnd::Read && !steps.iter().any(|step| matches!(step, PathStep::Member(_))) {
        return None;
    }
    Some((
        span.start,
        PathCandidate {
            steps,
            end,
            at: position(source, source.base + span.start),
        },
    ))
}

/// The class name offset, the member name, and the read accessor flag of
/// the instance method or read accessor whose `this` is the node `this`.
/// An arrow function has the `this` of its function.
fn this_member(semantic: &Semantic<'_>, this: NodeId) -> Option<(u32, String, bool)> {
    let nodes = semantic.nodes();
    let function = nodes
        .ancestor_ids(this)
        .find(|id| is_this_scope(nodes.kind(*id)))?;
    let AstKind::Function(_) = nodes.kind(function) else {
        return None;
    };
    let method_id = nodes.parent_id(function);
    let AstKind::MethodDefinition(method) = nodes.kind(method_id) else {
        return None;
    };
    let getter = match method.kind {
        MethodDefinitionKind::Method => false,
        MethodDefinitionKind::Get => true,
        MethodDefinitionKind::Constructor | MethodDefinitionKind::Set => return None,
    };
    if method.r#static {
        return None;
    }
    let name = match &method.key {
        PropertyKey::StaticIdentifier(key) => key.name.to_string(),
        PropertyKey::PrivateIdentifier(key) => super::private_name::member_name(key),
        _ => return None,
    };
    let body = nodes.parent_id(method_id);
    let AstKind::Class(class) = nodes.parent_kind(body) else {
        return None;
    };
    Some((class.id.as_ref()?.span.start, name, getter))
}

/// True for a node that gives `this` its value: a function, a class, a
/// static block, and a field initializer.
fn is_this_scope(kind: AstKind<'_>) -> bool {
    matches!(
        kind,
        AstKind::Function(_)
            | AstKind::Class(_)
            | AstKind::StaticBlock(_)
            | AstKind::PropertyDefinition(_)
            | AstKind::AccessorProperty(_)
    )
}
