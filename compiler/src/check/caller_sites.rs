//! Source calls reaching caller-position helpers (§426).
use crate::{diag::Pos, hir};
use std::collections::{HashMap, HashSet};

/// Reaching positions and their traversal ranks (§426).
pub(super) struct Sites {
    positions: HashMap<String, Vec<Pos>>,
    ranks: HashMap<Pos, usize>,
}
impl Sites {
    /// Positions reaching the named helper.
    pub(super) fn get(&self, name: &str) -> Option<&Vec<Pos>> {
        self.positions.get(name)
    }
    /// Traversal rank of a reaching call.
    pub(super) fn rank(&self, pos: &Pos) -> usize {
        self.ranks.get(pos).copied().unwrap_or(usize::MAX)
    }
}

/// Builds the transitive source positions for each helper in the walk order of
/// the finished module (§426): functions, then each class's fields, constructor,
/// and methods, then globals, then the top level. This is independent of the
/// order in which the checker checked calls.
pub(super) fn reaching(
    functions: &[hir::Function],
    classes: &[hir::ClassDef],
    globals: &[hir::Global],
    top: &[hir::Stmt],
) -> Sites {
    fn walk(child: hir::HirChild<'_>, calls: &mut Vec<(String, Pos)>) {
        let children = match child {
            hir::HirChild::Expr(expr) => expr.children(),
            hir::HirChild::Stmt(stmt) => stmt.children(),
        };
        for child in children {
            walk(child, calls);
        }
        if let hir::HirChild::Expr(expr) = child {
            if let hir::ExprKind::Call {
                callee: hir::Callee::Func(symbol),
                ..
            } = &expr.kind
            {
                calls.push((symbol.full_text().to_owned(), expr.pos.clone()));
            }
        }
    }
    let mut edges = HashMap::new();
    let mut roots = Vec::new();
    for function in functions {
        let mut calls = Vec::new();
        for parameter in &function.params {
            if let Some(default) = &parameter.default {
                walk(hir::HirChild::Expr(default), &mut calls);
            }
        }
        for stmt in &function.body {
            walk(hir::HirChild::Stmt(stmt), &mut calls);
        }
        if function.position_source == hir::PositionSource::Caller {
            edges.insert(function.symbol.full_text().to_owned(), calls);
        } else {
            roots.extend(calls);
        }
    }
    for class in classes {
        for field in &class.fields {
            if let Some(init) = &field.init {
                walk(hir::HirChild::Expr(init), &mut roots);
            }
        }
        for function in class.ctor.iter().chain(class.methods.iter()) {
            for parameter in &function.params {
                if let Some(default) = &parameter.default {
                    walk(hir::HirChild::Expr(default), &mut roots);
                }
            }
            for stmt in &function.body {
                walk(hir::HirChild::Stmt(stmt), &mut roots);
            }
        }
    }
    for global in globals {
        walk(hir::HirChild::Expr(&global.init), &mut roots);
    }
    for stmt in top {
        walk(hir::HirChild::Stmt(stmt), &mut roots);
    }
    let mut result: HashMap<String, Vec<Pos>> = HashMap::new();
    let mut ranks = HashMap::new();
    for (rank, (root, pos)) in roots.into_iter().enumerate() {
        ranks.entry(pos.clone()).or_insert(rank);
        let mut stack = vec![root];
        let mut seen = HashSet::new();
        while let Some(name) = stack.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            if let Some(calls) = edges.get(&name) {
                let positions = result.entry(name).or_default();
                if !positions.contains(&pos) {
                    positions.push(pos.clone());
                }
                stack.extend(calls.iter().map(|(name, _)| name.clone()));
            }
        }
    }
    Sites {
        positions: result,
        ranks,
    }
}
