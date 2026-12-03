//! Normal exits of an immediate sync lambda (compiler.md §386 rules 1 and 2).
use super::{FnCtx, NarrowingFact};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default)]
pub(super) struct NullExits {
    enabled: bool,
    scope_start: usize,
    pub(super) finalizer_depth: usize,
    pub(super) returns: Vec<super::LoopEdge>,
    exits: Option<BTreeSet<NarrowingFact>>,
}

impl NullExits {
    pub(super) fn new(enabled: bool, scope_start: usize) -> Self {
        Self {
            enabled,
            scope_start,
            ..Self::default()
        }
    }

    pub(super) fn facts(&self) -> Option<BTreeSet<NarrowingFact>> {
        self.enabled.then(|| self.exits.clone()).flatten()
    }
}

impl FnCtx<'_> {
    pub(super) fn collect_null_exit(&mut self) {
        let Some(frame) = self.frames.last_mut() else {
            return;
        };
        let exits = &mut frame.null_exits;
        if !self.flow_reachable {
            return;
        }
        let facts: BTreeSet<_> = self
            .narrowed
            .iter()
            .filter(|fact| {
                fact.null_place().is_some_and(|place| {
                    !self.scopes[exits.scope_start..]
                        .iter()
                        .any(|scope| scope.vars.keys().any(|name| place.rooted_at(name)))
                })
            })
            .cloned()
            .collect();
        // compiler.md §397 rule 2a: hold returns until their finalizers finish.
        if exits.finalizer_depth != 0 {
            exits.returns.push(super::LoopEdge {
                facts: self.narrowed.clone(),
                notes: self.ended_shared_narrowing.clone(),
                finally_ended: self.finally_ended_narrowing.clone(),
            });
            return;
        }
        if !exits.enabled {
            return;
        }
        match &mut exits.exits {
            Some(joined) => joined.retain(|fact| facts.contains(fact)),
            None => exits.exits = Some(facts),
        }
    }
}
