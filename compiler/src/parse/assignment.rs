//! The assignment fact of each parameter and `let` binding (compiler.md §371 rules 1 and 2),
//! the write sites of each binding (compiler.md §376 rule 2), and the path
//! candidates of each binding (compiler.md §375 rule 9).
use oxc_ast::ast::{MethodDefinitionKind, PropertyKey, VariableDeclarationKind};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolFlags};
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;
use std::sync::Arc;

use super::{position, SourcePosition};
use crate::diag::Pos;

/// The assignment fact of one binding (compiler.md §371 rule 1).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum BindingAssignment {
    /// The binding has no source binding of its own, or it is not a
    /// parameter, a `let`, or a `catch` binding.
    #[default]
    Unknown,
    /// No write names the binding after its declaration.
    Unassigned,
    /// A `let` with no initializer and no write.
    NoInitializer,
    /// The binding has at least one write (compiler.md §376 rules 1, 2,
    /// and 13).
    Written(Writes),
}

/// The writes of one binding: each whole assignment and each path store,
/// in source order (compiler.md §376 rules 2 and 13). The parse stage
/// records the whole assignments; the checker adds each path store after
/// it reads the types of the path (compiler.md §375 rules 1 to 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Writes {
    /// The write sites, in source order.
    pub sites: Arc<Vec<WriteSite>>,
    /// True for the variable of a `for…of` or a `for…in` (compiler.md §374
    /// rule 10).
    pub loop_variable: bool,
    /// The regions of the sites, for a test at a point that does not visit
    /// each site (compiler.md §376.2 item 11).
    pub index: Arc<WriteIndex>,
}

/// The distinct regions of the write sites of one binding. Each region
/// has the first site that has it, by its index in source order.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct WriteIndex {
    /// Each loop of a site.
    pub loops: Regions,
    /// Each `case` test of a `switch` of a site (compiler.md §376 rule 4).
    pub case_tests: Regions,
    /// The first site with a function that cannot be a staying lambda.
    pub unconditional: Option<usize>,
    /// Each span of a function that can be a staying lambda, and each span
    /// of its call.
    pub functions: Regions,
    /// Each function that can be a staying lambda (compiler.md §376 rule
    /// 12).
    pub staying: Vec<(Span, usize)>,
    /// True when a function encloses an assignment (compiler.md §376
    /// problem 4).
    pub assigned_in_function: bool,
    /// The largest end of the statement of an assignment that `tsc`
    /// reads (compiler.md §376 problem 4).
    pub tsc_end: Option<u32>,
    /// The start and the end of each function that holds a site, sorted
    /// and with no copy (compiler.md §377 rule 7).
    pub holders: Vec<(u32, u32)>,
}

/// Spans with the first site of each, for a test of the spans that
/// contain a point. The spans come from the syntax tree, so two spans are
/// disjoint or one holds the other. Each span that contains a point holds
/// the last span that starts at the point or before it, so the test reads
/// only that span and its enclosing spans up to the first one that
/// contains the point.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Regions {
    /// Each span, sorted by start; an enclosing span is first.
    spans: Vec<Span>,
    /// The index of the nearest span that holds each span.
    parent: Vec<Option<usize>>,
    /// The first site of each span and of each span that holds it.
    first: Vec<usize>,
}

impl Regions {
    /// The spans `spans` with their sites.
    fn new(mut spans: Vec<(Span, usize)>) -> Self {
        spans.sort_by_key(|(span, _)| (span.start, std::cmp::Reverse(span.end)));
        let mut regions = Self::default();
        let mut open: Vec<usize> = Vec::new();
        for (index, (span, site)) in spans.into_iter().enumerate() {
            while open.last().is_some_and(|top| {
                regions
                    .spans
                    .get(*top)
                    .is_none_or(|top| top.end <= span.start)
            }) {
                open.pop();
            }
            let parent = open.last().copied();
            let enclosing = parent.and_then(|parent| regions.first.get(parent).copied());
            regions.spans.push(span);
            regions.parent.push(parent);
            regions
                .first
                .push(enclosing.map_or(site, |enclosing| enclosing.min(site)));
            open.push(index);
        }
        regions
    }

    /// The first site of the spans that contain `at`, if a span contains
    /// it. `visit` is called one time for each span that the test reads.
    pub(crate) fn first_site_at(&self, at: u32, mut visit: impl FnMut()) -> Option<usize> {
        let mut index = self
            .spans
            .partition_point(|span| span.start <= at)
            .checked_sub(1)?;
        loop {
            visit();
            if at < self.spans.get(index)?.end {
                return self.first.get(index).copied();
            }
            index = (*self.parent.get(index)?)?;
        }
    }
}

impl Writes {
    /// The writes `sites` with their regions. The sites must be in source
    /// order.
    pub(crate) fn new(sites: Vec<WriteSite>, loop_variable: bool) -> Self {
        let mut index = WriteIndex::default();
        let mut seen = std::collections::HashSet::new();
        let mut loops = Vec::new();
        let mut case_tests = Vec::new();
        let mut functions = Vec::new();
        for (position, site) in sites.iter().enumerate() {
            for span in &site.loops {
                if seen.insert((0u8, *span)) {
                    loops.push((*span, position));
                }
            }
            for (switch, tests) in &site.switches {
                if seen.insert((3, *switch)) {
                    case_tests.extend(tests.iter().map(|test| (*test, position)));
                }
            }
            index
                .holders
                .extend(site.functions.iter().map(|f| (f.span.start, f.span.end)));
            for function in &site.functions {
                let Some(call) = function.call else {
                    index.unconditional.get_or_insert(position);
                    continue;
                };
                for span in [function.span, call] {
                    if seen.insert((1, span)) {
                        functions.push((span, position));
                    }
                }
                if seen.insert((2, function.span)) {
                    index.staying.push((function.span, position));
                }
            }
            if site.kind == WriteKind::Assignment {
                index.assigned_in_function |= !site.functions.is_empty();
                index.tsc_end = index.tsc_end.max(Some(site.tsc_end));
            }
        }
        index.holders.sort_unstable();
        index.holders.dedup();
        index.loops = Regions::new(loops);
        index.case_tests = Regions::new(case_tests);
        index.functions = Regions::new(functions);
        Self {
            sites: Arc::new(sites),
            loop_variable,
            index: Arc::new(index),
        }
    }
}

/// The kind of one write (compiler.md §376 rule 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WriteKind {
    /// An assignment of compiler.md §371 rule 1.
    Assignment,
    /// A path store of compiler.md §375 rule 1.
    PathStore,
}

/// One write of a binding (compiler.md §376 rule 2). Each offset and span
/// is absolute: it has the base of its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WriteSite {
    /// The kind of the write.
    pub kind: WriteKind,
    /// The position of the start of the write: the line that a message
    /// names (compiler.md §376 rule 8).
    pub pos: Pos,
    /// The offset of the write: the end of the expression that does the
    /// store (compiler.md §376 rule 2).
    pub at: u32,
    /// Each loop that encloses the write and not the declaration, and the
    /// head of a `for` that declares the binding (compiler.md §376 rule 3).
    pub loops: Vec<Span>,
    /// Each `switch` that encloses the write and not the declaration, with
    /// the span of each `case` test of it (compiler.md §376 rule 4). The
    /// tests of one `switch` are shared by each site of the file.
    pub switches: Vec<(Span, Arc<[Span]>)>,
    /// Each function that encloses the write and not the declaration.
    pub functions: Vec<FunctionSite>,
    /// The end of the outermost statement that encloses the write and not
    /// the declaration, of the kinds that `tsc` reads; the offset of the
    /// write if no such statement exists (compiler.md §376 problem 4).
    pub tsc_end: u32,
}

/// The `case` tests of each `switch` of one file, by the node of the
/// `switch`, with absolute spans. Each `switch` gives its tests one time,
/// so the sites of a file hold no copy of them (compiler.md §376 rule 4).
#[derive(Default)]
struct SwitchCases(HashMap<NodeId, Arc<[Span]>>);

/// A function that encloses a write and not the declaration of the
/// binding (compiler.md §376 rule 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FunctionSite {
    /// The span of the function.
    pub span: Span,
    /// The span of the call that has the function as its direct callee or
    /// a direct argument, for a sync arrow. A function with no such call
    /// cannot be a staying lambda (compiler.md §374 rule 1).
    pub call: Option<Span>,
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
    let mut cases = SwitchCases::default();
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
        let mut sites: Vec<WriteSite> = scoping
            .get_resolved_references(symbol)
            .filter(|reference| reference.is_write())
            .map(|reference| {
                let node = reference.node_id();
                let end = store_end(semantic, node);
                write_site(
                    semantic,
                    source,
                    &mut cases,
                    node,
                    declaration,
                    (WriteKind::Assignment, end),
                )
            })
            .collect();
        sites.sort_by_key(|site| site.at);
        let loop_variable =
            matches!(kind, AstKind::VariableDeclarator(_)) && for_in_or_of(semantic, declaration);
        let fact = match kind {
            _ if !sites.is_empty() => BindingAssignment::Written(Writes::new(sites, loop_variable)),
            AstKind::VariableDeclarator(declarator)
                if declarator.init.is_none() && !loop_variable =>
            {
                BindingAssignment::NoInitializer
            }
            _ => BindingAssignment::Unassigned,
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
        matches!(self, Self::Written(writes)
            if writes.loop_variable
                && writes.sites.iter().any(|site| site.kind == WriteKind::Assignment))
    }

    /// The write sites of the binding, in source order; empty for a
    /// binding with no write (compiler.md §376 rule 2).
    pub(crate) fn sites(&self) -> &[WriteSite] {
        match self {
            Self::Written(writes) => &writes.sites,
            Self::Unknown | Self::Unassigned | Self::NoInitializer => &[],
        }
    }

    /// The fact with the path stores `paths` added to its sites, in source
    /// order (compiler.md §376 rule 13). A fact with no write and no path
    /// store does not change.
    pub(crate) fn with_path_stores(self, paths: Vec<WriteSite>) -> Self {
        if paths.is_empty() {
            return self;
        }
        let (mut sites, loop_variable) = match self {
            Self::Written(writes) => (writes.sites.as_ref().clone(), writes.loop_variable),
            Self::Unknown | Self::Unassigned | Self::NoInitializer => (Vec::new(), false),
        };
        sites.extend(paths);
        sites.sort_by_key(|site| site.at);
        Self::Written(Writes::new(sites, loop_variable))
    }
}

/// The write site of the reference `node` of a binding that `declaration`
/// declares (compiler.md §376 rule 2). `end` is the offset in the file of
/// the end of the expression that does the store, and `kind` is the kind
/// of the write. `cases` holds the `case` tests of each `switch` of the
/// file.
fn write_site(
    semantic: &Semantic<'_>,
    source: &SourcePosition,
    cases: &mut SwitchCases,
    node: NodeId,
    declaration: NodeId,
    (kind, end): (WriteKind, u32),
) -> WriteSite {
    let nodes = semantic.nodes();
    let declared = nodes.kind(declaration).span();
    let absolute = |span: Span| Span::new(source.base + span.start, source.base + span.end);
    let start = nodes.kind(node).span().start;
    let mut loops: Vec<Span> = for_head(semantic, declaration)
        .map(absolute)
        .into_iter()
        .collect();
    let mut functions = Vec::new();
    let mut switches = Vec::new();
    let mut tsc_end = end;
    for ancestor in nodes.ancestor_ids(node) {
        let ancestor_kind = nodes.kind(ancestor);
        let span = ancestor_kind.span();
        // compiler.md §376 rule 3: a loop or a function that encloses the
        // declaration is not a site of the write; a binding of a `for`
        // head is declared in that loop.
        if span.start <= declared.start && declared.end <= span.end {
            break;
        }
        match ancestor_kind {
            AstKind::ForStatement(_)
            | AstKind::ForInStatement(_)
            | AstKind::ForOfStatement(_)
            | AstKind::WhileStatement(_)
            | AstKind::DoWhileStatement(_) => loops.push(absolute(span)),
            // compiler.md §376 rule 4: a `case` test after a `default` runs
            // before the body of the `default`.
            AstKind::SwitchStatement(statement) => {
                let tests = cases.0.entry(ancestor).or_insert_with(|| {
                    statement
                        .cases
                        .iter()
                        .filter_map(|case| case.test.as_ref())
                        .map(|test| absolute(test.span()))
                        .collect()
                });
                switches.push((absolute(span), Arc::clone(tests)));
            }
            AstKind::ArrowFunctionExpression(arrow) => functions.push(FunctionSite {
                span: absolute(span),
                call: (!arrow.r#async)
                    .then(|| direct_call(semantic, ancestor))
                    .flatten()
                    .map(absolute),
            }),
            // A class member body runs later than the code around it.
            AstKind::Function(_)
            | AstKind::PropertyDefinition(_)
            | AstKind::AccessorProperty(_)
            | AstKind::StaticBlock(_) => functions.push(FunctionSite {
                span: absolute(span),
                call: None,
            }),
            _ => {}
        }
        // compiler.md §376 problem 4: the statements whose end `tsc` takes
        // as the position of an assignment. A bare block is not one.
        let statement = matches!(
            ancestor_kind,
            AstKind::VariableDeclaration(_)
                | AstKind::ExpressionStatement(_)
                | AstKind::IfStatement(_)
                | AstKind::DoWhileStatement(_)
                | AstKind::WhileStatement(_)
                | AstKind::ForStatement(_)
                | AstKind::ForInStatement(_)
                | AstKind::ForOfStatement(_)
                | AstKind::SwitchStatement(_)
                | AstKind::TryStatement(_)
        ) || matches!(ancestor_kind, AstKind::Class(class) if class.is_declaration());
        if statement && span.start > declared.start {
            tsc_end = span.end;
        }
    }
    WriteSite {
        kind,
        pos: position(source, source.base + start),
        at: source.base + end,
        loops,
        switches,
        functions,
        tsc_end: source.base + tsc_end,
    }
}

/// The head of the `for` whose initializer declares the binding
/// `declaration`: the span from the start of the `for` to the start of its
/// body. For a lambda in the head, the `for` is a loop of each write
/// (compiler.md §376 rule 3).
fn for_head(semantic: &Semantic<'_>, declaration: NodeId) -> Option<Span> {
    let nodes = semantic.nodes();
    if !matches!(nodes.kind(declaration), AstKind::VariableDeclarator(_)) {
        return None;
    }
    let list = nodes.parent_id(declaration);
    let AstKind::ForStatement(statement) = nodes.parent_kind(list) else {
        return None;
    };
    let init = statement.init.as_ref()?.span();
    (init == nodes.kind(list).span())
        .then(|| Span::new(statement.span.start, statement.body.span().start))
}

/// The end of the expression that stores to the target that holds the
/// node `target`: an assignment expression with its right side, an update
/// expression, or the right side of the head of a `for…of` or a `for…in`
/// (compiler.md §376 rule 2). The store runs after each part of that
/// expression.
fn store_end(semantic: &Semantic<'_>, target: NodeId) -> u32 {
    let nodes = semantic.nodes();
    for ancestor in nodes.ancestor_ids(target) {
        match nodes.kind(ancestor) {
            AstKind::AssignmentExpression(expression) => return expression.span.end,
            AstKind::UpdateExpression(expression) => return expression.span.end,
            AstKind::ForOfStatement(statement) => return statement.right.span().end,
            AstKind::ForInStatement(statement) => return statement.right.span().end,
            AstKind::ArrowFunctionExpression(_) | AstKind::Function(_) => break,
            _ => {}
        }
    }
    nodes.kind(target).span().end
}

/// The span of the call that has the node `function` as its direct callee
/// or a direct argument. Parentheses are not a step (compiler.md §376 rule
/// 2).
fn direct_call(semantic: &Semantic<'_>, function: NodeId) -> Option<Span> {
    let nodes = semantic.nodes();
    let mut current = function;
    loop {
        let parent = nodes.parent_id(current);
        if parent == current {
            return None;
        }
        match nodes.kind(parent) {
            AstKind::ParenthesizedExpression(_) => current = parent,
            AstKind::CallExpression(call) => return Some(call.span),
            _ => return None,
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
    /// The write site of a path with the root of a binding; `None` for a
    /// path with the root `this` (compiler.md §376 rule 2).
    pub site: Option<WriteSite>,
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
    /// The called lambdas and their resolved uses (compiler.md §387 rules 1 and 2).
    pub called: super::called_lambda::CalledLambdas,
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
    let mut cases = SwitchCases::default();
    for symbol in scoping.symbol_ids() {
        let flags = scoping.symbol_flags(symbol);
        if !flags.intersects(
            SymbolFlags::FunctionScopedVariable
                | SymbolFlags::BlockScopedVariable
                | SymbolFlags::CatchVariable,
        ) {
            continue;
        }
        let declaration = scoping.symbol_declaration(symbol);
        let mut paths: Vec<(u32, PathCandidate)> = scoping
            .get_resolved_references(symbol)
            .filter_map(|reference| {
                let (start, end, mut path) = path_from(semantic, reference.node_id(), source)?;
                path.site = Some(write_site(
                    semantic,
                    source,
                    &mut cases,
                    reference.node_id(),
                    declaration,
                    (WriteKind::PathStore, end),
                ));
                Some((start, path))
            })
            .collect();
        if paths.is_empty() {
            continue;
        }
        paths.sort_by_key(|(start, _)| *start);
        let paths: Vec<_> = paths.into_iter().map(|(_, path)| path).collect();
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
        let Some((_, _, path)) = path_from(semantic, node.id(), source) else {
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

/// The path that starts at `root`, its start offset, and the offset of the
/// end of the expression that stores if the path stores: each member and
/// index step with the root as its object, and the use of the last one.
/// The expression is the assignment or the update of a store, the call of
/// a call, and the member read of a read (compiler.md §376 rule 2).
fn path_from(
    semantic: &Semantic<'_>,
    root: NodeId,
    source: &SourcePosition,
) -> Option<(u32, u32, PathCandidate)> {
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
    let stored_at = match (end, nodes.parent_kind(current)) {
        (PathEnd::Store, _) => store_end(semantic, current),
        (PathEnd::Call, AstKind::CallExpression(call)) => call.span.end,
        (PathEnd::Call | PathEnd::Read, _) => span.end,
    };
    Some((
        span.start,
        stored_at,
        PathCandidate {
            steps,
            end,
            at: position(source, source.base + span.start),
            site: None,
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
