//! The resolved uses of const lambdas (compiler.md §387 rules 1 and 2).
//!
//! Test cost (debug): 30 parses, zero checker calls, measured 0.07 s.
use std::collections::{HashMap, HashSet};

use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SymbolFlags};
use oxc_span::{GetSpan, Span};

use super::SourcePosition;

/// The parse record of called lambdas (compiler.md §387 rule 11).
#[derive(Debug, Clone, Default)]
pub(crate) struct CalledLambdas {
    /// Each candidate, keyed by its absolute literal span.
    pub candidates: HashMap<Span, Candidate>,
    /// The greatest fixed point of candidates whose uses stay local.
    pub established: HashSet<Span>,
    /// The bindings written by each called lambda, including its callees (rule 6).
    pub writes: HashMap<Span, HashSet<String>>,
    /// The write set at each resolved call.
    pub call_writes: HashMap<Span, HashSet<String>>,
    /// Shadow declarations between each call and an outer binding (rule 7a).
    pub shadows: HashMap<Span, Vec<(String, crate::diag::Pos)>>,
    /// Each called region whose writes a resolved call can execute.
    pub whole_call_writes: HashMap<Span, HashSet<String>>,
    /// The target lambda span at each resolved call (compiler.md §387 rule 6).
    pub call_targets: HashMap<Span, Span>,
    /// The write regions at each resolved call (compiler.md §387 rule 6).
    pub call_regions: HashMap<Span, HashSet<Span>>,
}

/// One const lambda and each resolved use of its binding.
#[derive(Debug, Clone)]
pub(crate) struct Candidate {
    /// Each resolved reference, including uses that disqualify the candidate.
    pub uses: HashMap<Span, (Option<Span>, Vec<Span>)>,
    /// The absolute span of each call, with its intervening lambdas.
    pub calls: Vec<(Span, Vec<Span>)>,
    /// Direct argument lambdas that the checker must establish (rule 11).
    pub assumptions: HashSet<Span>,
    /// Candidate callback argument positions (compiler.md §399 rule 1).
    pub callbacks: HashSet<Span>,
    /// True when each reference is a call or candidate callback in an allowed region.
    pub direct_only: bool,
}

/// Records candidates and solves their dependencies (compiler.md §387 rule 1).
pub(super) fn record(
    semantic: &Semantic<'_>,
    source: &SourcePosition,
    out: &mut CalledLambdas,
    assignments: &HashMap<crate::diag::Pos, super::assignment::BindingAssignment>,
    paths: &HashMap<crate::diag::Pos, Vec<super::assignment::PathCandidate>>,
) {
    let nodes = semantic.nodes();
    let scoping = semantic.scoping();
    let absolute = |span: Span| Span::new(source.base + span.start, source.base + span.end);
    let mut candidates = HashMap::new();
    for symbol in scoping.symbol_ids() {
        if !scoping
            .symbol_flags(symbol)
            .contains(SymbolFlags::ConstVariable)
        {
            continue;
        }
        let declaration = scoping.symbol_declaration(symbol);
        let AstKind::VariableDeclarator(decl) = nodes.kind(declaration) else {
            continue;
        };
        let Some(oxc_ast::ast::Expression::ArrowFunctionExpression(arrow)) = &decl.init else {
            continue;
        };
        if arrow.r#async {
            continue;
        }
        let Some(owner) = nodes.ancestor_ids(declaration).find(|id| {
            matches!(
                nodes.kind(*id),
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
            )
        }) else {
            continue;
        };
        let mut candidate = Candidate {
            callbacks: HashSet::new(),
            uses: HashMap::new(),
            calls: Vec::new(),
            assumptions: HashSet::new(),
            direct_only: true,
        };
        for reference in scoping.get_resolved_references(symbol) {
            let node = reference.node_id();
            let lambdas = nodes
                .ancestor_ids(node)
                .take_while(|id| *id != owner)
                .filter_map(|id| match nodes.kind(id) {
                    AstKind::ArrowFunctionExpression(arrow) => Some(absolute(arrow.span)),
                    _ => None,
                })
                .collect();
            let reference_span = absolute(nodes.kind(node).span());
            candidate.uses.insert(reference_span, (None, lambdas));
            let mut operand = node;
            while matches!(
                nodes.parent_kind(operand),
                AstKind::ParenthesizedExpression(_)
            ) {
                operand = nodes.parent_id(operand);
            }
            let AstKind::CallExpression(call) = nodes.parent_kind(operand) else {
                candidate.direct_only = false;
                continue;
            };
            let callback = operand == node
                && call
                    .arguments
                    .first()
                    .is_some_and(|arg| arg.span() == nodes.kind(node).span())
                && matches!(
                    call.callee,
                    oxc_ast::ast::Expression::StaticMemberExpression(_)
                );
            if callback {
                candidate.callbacks.insert(reference_span);
            }
            if call.optional || (!callback && call.callee.span() != nodes.kind(operand).span()) {
                candidate.direct_only = false;
                continue;
            }
            if let Some(usage) = candidate.uses.get_mut(&reference_span) {
                usage.0 = Some(absolute(call.span));
            }
            let mut dependencies = Vec::new();
            for ancestor in nodes.ancestor_ids(node).take_while(|id| *id != owner) {
                match nodes.kind(ancestor) {
                    AstKind::ArrowFunctionExpression(enclosing) if !enclosing.r#async => {
                        let mut position = ancestor;
                        while matches!(
                            nodes.parent_kind(position),
                            AstKind::ParenthesizedExpression(_)
                        ) {
                            position = nodes.parent_id(position);
                        }
                        if let AstKind::CallExpression(parent) = nodes.parent_kind(position) {
                            if parent.callee.span() != nodes.kind(position).span() {
                                candidate.assumptions.insert(absolute(enclosing.span));
                            }
                        } else {
                            dependencies.push(absolute(enclosing.span));
                        }
                    }
                    AstKind::ArrowFunctionExpression(_) | AstKind::Function(_) => {
                        candidate.direct_only = false;
                    }
                    _ => {}
                }
            }
            candidate.calls.push((absolute(call.span), dependencies));
        }
        candidates.insert(absolute(arrow.span), candidate);
    }
    let mut established: HashSet<_> = candidates
        .iter()
        .filter(|(_, candidate)| candidate.direct_only)
        .map(|(span, _)| *span)
        .collect();
    loop {
        let removed: Vec<_> = established
            .iter()
            .copied()
            .filter(|span| {
                candidates.get(span).is_some_and(|candidate| {
                    candidate.calls.iter().any(|(_, dependencies)| {
                        dependencies
                            .iter()
                            .any(|dependency| !established.contains(dependency))
                    })
                })
            })
            .collect();
        if removed.is_empty() {
            break;
        }
        for span in removed {
            established.remove(&span);
        }
    }
    let mut writes: HashMap<_, HashSet<String>> = established
        .iter()
        .map(|span| (*span, HashSet::new()))
        .collect();
    for symbol in scoping.symbol_ids() {
        let pos = super::position(source, source.base + scoping.symbol_span(symbol).start);
        let Some(super::assignment::BindingAssignment::Written(binding)) = assignments.get(&pos)
        else {
            continue;
        };
        for span in &established {
            if binding
                .index
                .holders
                .binary_search(&(span.start, span.end))
                .is_ok()
            {
                if let Some(set) = writes.get_mut(span) {
                    set.insert(scoping.symbol_name(symbol).to_string());
                }
            }
        }
    }
    let mut whole_writes = writes.clone();
    for symbol in scoping.symbol_ids() {
        let pos = super::position(source, source.base + scoping.symbol_span(symbol).start);
        for path in paths.get(&pos).into_iter().flatten() {
            if let Some(site) = &path.site {
                for function in &site.functions {
                    writes
                        .entry(function.span)
                        .or_default()
                        .insert(scoping.symbol_name(symbol).to_string());
                }
            }
        }
    }
    let mut callers: HashMap<Span, HashSet<Span>> = HashMap::new();
    for target in &established {
        if let Some(candidate) = candidates.get(target) {
            for (_, enclosing) in candidate.uses.values() {
                callers
                    .entry(*target)
                    .or_default()
                    .extend(enclosing.iter().copied());
            }
        }
    }
    propagate(&mut writes, &callers);
    propagate(&mut whole_writes, &callers);
    for span in &established {
        if let (Some(candidate), Some(set)) = (candidates.get(span), writes.get(span)) {
            for (call, _) in &candidate.calls {
                out.call_writes.insert(*call, set.clone());
                out.call_targets.insert(*call, *span);
                out.whole_call_writes
                    .insert(*call, whole_writes.get(span).cloned().unwrap_or_default());
            }
        }
    }
    // Whole stores need no type check. Only path candidates need regions.
    let mut regions: HashMap<Span, HashSet<Span>> = HashMap::new();
    let mut bindings: HashMap<Span, HashSet<crate::diag::Pos>> = HashMap::new();
    for (pos, assignment) in assignments {
        for site in assignment.sites() {
            for function in &site.functions {
                bindings
                    .entry(function.span)
                    .or_default()
                    .insert(pos.clone());
            }
        }
    }
    for (pos, candidates) in paths {
        for candidate in candidates {
            if let Some(site) = &candidate.site {
                for function in &site.functions {
                    regions
                        .entry(function.span)
                        .or_default()
                        .insert(function.span);
                    bindings
                        .entry(function.span)
                        .or_default()
                        .insert(pos.clone());
                }
            }
        }
    }
    propagate(&mut regions, &callers);
    propagate(&mut bindings, &callers);
    let mut call_bindings = HashMap::new();
    for span in &established {
        if let Some(candidate) = candidates.get(span) {
            let set = regions.get(span).cloned().unwrap_or_default();
            for (call, _) in &candidate.calls {
                out.call_regions.insert(*call, set.clone());
                call_bindings.insert(*call, bindings.get(span).cloned().unwrap_or_default());
            }
        }
    }
    // The typed checker selects the bindings of the write set (§387 rule 7a).
    for node in nodes.iter() {
        let AstKind::CallExpression(call) = node.kind() else {
            continue;
        };
        let call = absolute(call.span);
        if !out.call_regions.contains_key(&call) {
            continue;
        }
        let scopes: Vec<_> = scoping.scope_ancestors(node.scope_id()).collect();
        for (index, scope) in scopes.iter().enumerate() {
            for (name, inner) in scoping.get_bindings(*scope) {
                let writes_outer = scopes[index + 1..]
                    .iter()
                    .filter_map(|outer| scoping.get_binding(*outer, *name))
                    .any(|symbol| {
                        let pos = super::position(
                            source,
                            source.base + scoping.symbol_span(symbol).start,
                        );
                        call_bindings
                            .get(&call)
                            .is_some_and(|bindings| bindings.contains(&pos))
                    });
                if writes_outer {
                    let pos =
                        super::position(source, source.base + scoping.symbol_span(*inner).start);
                    out.shadows
                        .entry(call)
                        .or_default()
                        .push((name.to_string(), pos));
                }
            }
        }
    }

    out.writes.extend(writes);
    out.candidates.extend(candidates);
    out.established.extend(established);
}

#[cfg(test)]
thread_local! {
    static EDGES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// Each new fact crosses each caller edge once (compiler.md §387 rule 6).
fn propagate<T: Clone + Eq + std::hash::Hash>(
    sets: &mut HashMap<Span, HashSet<T>>,
    callers: &HashMap<Span, HashSet<Span>>,
) {
    let mut queue: std::collections::VecDeque<_> = sets
        .iter()
        .flat_map(|(span, set)| set.iter().map(|fact| (*span, fact.clone())))
        .collect();
    while let Some((target, fact)) = queue.pop_front() {
        for caller in callers.get(&target).into_iter().flatten() {
            #[cfg(test)]
            EDGES.with(|count| count.set(count.get() + 1));
            if sets.entry(*caller).or_default().insert(fact.clone()) {
                queue.push_back((*caller, fact.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EDGES;
    use crate::parse::parse_program;
    use crate::SourceFile;
    use oxc_allocator::Allocator;

    // compiler.md §387 rule 6. Cost: four parses, no checker calls.
    // The pass closure visits at least n*(n-1)/2 edges for this chain.
    #[test]
    fn closure_visits_each_chain_edge_once_per_fact() {
        for n in [150, 300] {
            for reverse in [false, true] {
                let mut declarations: Vec<_> = (0..n)
                    .map(|i| {
                        let body = if i + 1 == n {
                            "x++;".to_string()
                        } else {
                            format!("f{}();", i + 1)
                        };
                        format!("const f{i}=():void=>{{{body}}};")
                    })
                    .collect();
                if reverse {
                    declarations.reverse();
                }
                let text = format!(
                    "function run():void{{let x:i32=0;{}f0();}}",
                    declarations.join("")
                );
                EDGES.with(|count| count.set(0));
                let allocator = Allocator::default();
                let files = [SourceFile::new("chain.ts", text)];
                parse_program(&allocator, &files).expect("chain parses");
                let count = EDGES.with(std::cell::Cell::get);
                assert!(count <= 3 * n, "{n}: {count}");
                println!(
                    "{n} chain, reverse={reverse}: {count} edge visits; old closure >= {}",
                    n * (n - 1) / 2
                );
            }
        }
    }

    fn counts(body: &str) -> (usize, usize, usize) {
        let allocator = Allocator::default();
        let text = format!("function f():void {{ {body} }}");
        let files = [SourceFile::new("called.ts", &text)];
        let parsed = parse_program(&allocator, &files).expect("parse");
        let record = &parsed.paths.called;
        (
            record.candidates.len(),
            record.established.len(),
            record
                .candidates
                .values()
                .map(|c| c.assumptions.len())
                .sum(),
        )
    }

    // compiler.md §387 rule 6. Cost: six parses, no checker calls.
    #[test]
    fn write_sets_reach_a_fixed_point_in_each_declaration_order() {
        for declarations in [
            "const a=():void=>{b();}; const b=():void=>{c();}; const c=():void=>{n++;};",
            "const c=():void=>{n++;}; const b=():void=>{c();}; const a=():void=>{b();};",
            "const a=():void=>{b();}; const b=():void=>{a(); n++;};",
        ] {
            for writer in [true, false] {
                let declarations = if writer {
                    declarations.to_string()
                } else {
                    declarations.replace("n++;", "")
                };
                let text = format!("function f():void {{ let n:i32=0; {declarations} a(); }}");
                let allocator = Allocator::default();
                let files = [SourceFile::new("called.ts", &text)];
                let parsed = parse_program(&allocator, &files).expect("parse");
                let record = &parsed.paths.called;
                assert!(!record.writes.is_empty());
                for writes in record.writes.values() {
                    assert_eq!(writes.contains("n"), writer, "{text}");
                }
                assert!(record
                    .call_regions
                    .values()
                    .all(|regions| regions.is_empty()));
            }
        }
    }

    // compiler.md §387 rules 1 and 2. Cost: 12 parses, no checker calls.
    #[test]
    fn direct_calls_have_controls_for_each_other_use() {
        assert_eq!(counts("const g=():void=>{}; g(); (g)();"), (1, 1, 0));
        for usage in [
            "return g;",
            "take(g);",
            "const h=g;",
            "const xs=[g];",
            "g.call(null);",
            "`${g}`;",
            "g?.();",
        ] {
            assert_eq!(
                counts(&format!("const g=():void=>{{}}; {usage}")),
                (1, 0, 0),
                "{usage}"
            );
        }
        assert_eq!(counts("let g=():void=>{}; g();"), (0, 0, 0));
        assert_eq!(
            counts("const g=async ():Promise<void>=>{}; g();"),
            (0, 0, 0)
        );
        assert_eq!(counts("const g=():void=>{};"), (1, 1, 0));
        assert_eq!(
            counts("const g=():void=>{}; function h():void {g();}"),
            (1, 0, 0)
        );
    }

    // compiler.md §387 rule 1. Cost: six parses, no checker calls.
    #[test]
    fn the_fixed_point_removes_dependent_candidates_in_each_order() {
        for declarations in [
            "const a=():void=>{b();}; const b=():void=>{c();}; const c=():void=>{};",
            "const c=():void=>{}; const b=():void=>{c();}; const a=():void=>{b();};",
        ] {
            assert_eq!(counts(&format!("{declarations} a();")), (3, 3, 0));
            assert_eq!(counts(&format!("{declarations} take(a);")), (3, 0, 0));
            assert_eq!(counts(&format!("{declarations} a(); take(c);")), (3, 2, 0));
        }
    }

    // compiler.md §387 rules 1 and 11. Cost: six parses, no checker calls.
    #[test]
    fn recursion_and_staying_positions_keep_their_dependencies() {
        assert_eq!(counts("const g=():void=>{g();}; g();"), (1, 1, 0));
        assert_eq!(counts("const g=():void=>{g();}; take(g);"), (1, 0, 0));
        assert_eq!(
            counts("const g=():void=>{}; (():void=>{g();})();"),
            (1, 1, 0)
        );
        assert_eq!(
            counts("const g=():void=>{}; take(():void=>{g();});"),
            (1, 1, 1)
        );
        assert_eq!(
            counts("const g=():void=>{}; take(async ():Promise<void>=>{g();});"),
            (1, 0, 0)
        );
        assert_eq!(
            counts("const g=():void=>{}; const h=():void=>{g();}; take(h);"),
            (2, 0, 0)
        );
    }
}
