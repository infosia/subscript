//! The facts of the top level of a module (compiler.md §379, §380).

use super::narrowing_fact::FactKind;
use super::{Checker, FactSet, FnCtx, NarrowingFact};
use crate::hir;
use crate::types::Type;

/// The facts that the top level of a module carries from one statement to
/// the next (compiler.md §379 rule 1, §380 rule 1): the null facts and the
/// non-null facts of a place with a global root, and the notes of the
/// facts of such a place that a call ended. A note selects the C17
/// diagnostic at a later read, as it does in a function body (§380 rule 3).
#[derive(Debug, Default)]
pub(super) struct TopLevelFacts {
    facts: Vec<NarrowingFact>,
    ended: Vec<NarrowingFact>,
}

impl TopLevelFacts {
    /// Gives the carried facts to `fx`, the context of the next statement.
    pub(super) fn enter(&mut self, fx: &mut FnCtx) {
        fx.narrowed.extend_facts(std::mem::take(&mut self.facts));
        fx.ended_shared_narrowing
            .extend_facts(std::mem::take(&mut self.ended));
    }

    /// Takes the facts of a place with a global root from `fx`, the
    /// context of a statement that ends. A local of a top-level statement
    /// leaves scope at the end of the statement, and a function body
    /// starts with no fact (§379 rule 3, §380 rule 5).
    pub(super) fn leave(&mut self, fx: &FnCtx) {
        self.facts = fx
            .narrowed
            .iter()
            .filter(|fact| carried(fact))
            .cloned()
            .collect();
        self.ended = fx
            .ended_shared_narrowing
            .iter()
            .filter(|fact| carried(fact))
            .cloned()
            .collect();
    }

    /// True when the top level carries no fact and no note.
    pub(super) fn is_empty(&self) -> bool {
        self.facts.is_empty() && self.ended.is_empty()
    }
}

/// True for a fact that the top level carries: a null fact or a non-null
/// fact of a place with a global root. An element check names an index,
/// and it stays in its statement.
fn carried(fact: &NarrowingFact) -> bool {
    let path = match fact.kind {
        FactKind::Narrowing => fact.key.as_str(),
        FactKind::Null { .. } => match fact.null_place() {
            Some(place) => place.path,
            None => return false,
        },
        FactKind::ElementCheck { .. } => return false,
    };
    path.starts_with(super::expr::GLOBAL_KEY_PREFIX)
}

impl Checker<'_> {
    /// True when the declaration of a binding of the type `declared` with
    /// the initializer `init` gives the binding the non-null fact: a
    /// value that cannot be null for a nullable type (compiler.md §162,
    /// §380 rule 2). A local and a module global share this rule.
    pub(super) fn initializer_gives_non_null(&self, declared: &Type, init: &hir::Expr) -> bool {
        !matches!(init.kind, hir::ExprKind::Unassigned)
            && matches!(self.apparent_type(declared), Type::Nullable(_, _))
            && !matches!(
                self.apparent_type(&init.ty),
                Type::Nullable(_, _) | Type::Null | Type::Error
            )
    }

    /// Applies to the carried facts `facts` the code that the class
    /// declaration runs: the initializers of the static fields in
    /// `self.globals[first..]` (compiler.md §380 rule 4). A store or a
    /// call in an initializer ends a fact as in a function body. A class
    /// with no static initializer runs no code and ends nothing.
    pub(super) fn run_static_initializers(&self, first: usize, facts: &mut TopLevelFacts) {
        if facts.is_empty() || first >= self.globals.len() {
            return;
        }
        let mut fx = FnCtx::new(
            Type::Void,
            false,
            None,
            super::Evaluation::AtOnce,
            self.diags.clone(),
        );
        facts.enter(&mut fx);
        for global in &self.globals[first..] {
            self.apply_narrowing_effects(
                &global.init.narrowing_effects(
                    self.narrowing_classes(),
                    self.narrowing_helpers(),
                    hir::StoreTypes::Checked(&|ty| self.apparent_type(ty)),
                ),
                &mut fx,
            );
        }
        facts.leave(&fx);
    }
}
