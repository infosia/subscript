//! A store to the storage of a value type binding is an assignment of the
//! binding for the capture rule (compiler.md §375 rules 1 to 5 and 9).
use std::collections::{HashMap, HashSet};

use super::Checker;
use crate::diag::Pos;
use crate::parse::assignment::{PathCandidate, PathEnd, PathStep, WriteSite};
use crate::types::{ClassId, Type};

/// One member of a value class: the class and the member name.
type MemberKey = (ClassId, String);

/// The storing member facts (compiler.md §375 rule 4). `storing` holds
/// each member that stores through `this`, with its read accessor flag.
/// `resolved` holds each member whose fact is final. `generation` is the
/// generation of the class vector that the facts come from.
#[derive(Default)]
pub(super) struct StoringMembers {
    storing: HashMap<MemberKey, bool>,
    resolved: HashSet<MemberKey>,
    generation: u64,
}

impl Checker<'_> {
    /// The path store sites of a binding of type `ty` whose name is at
    /// `binding`, in source order: empty if the type is not a value type
    /// or the binding has no path store (compiler.md §375 rules 1 to 3, 5,
    /// and 9; §376 rule 13).
    pub(crate) fn path_store_sites(&mut self, ty: &Type, binding: &Pos) -> Vec<WriteSite> {
        if !self.is_inline_value_type(ty) {
            return Vec::new();
        }
        let Some(paths) = self.prog.paths.bindings.get(binding) else {
            return Vec::new();
        };
        // The facts of a member come from the class vector and the path
        // candidates only, so they stay valid while the class vector does
        // not change. An opaque check gives a type parameter a constraint
        // that can change, so it keeps the facts of one binding only.
        let mut local = StoringMembers::default();
        let mut shared = std::mem::take(&mut self.storing_members);
        let members = if self.opaque_params.is_empty() {
            if shared.generation != self.classes.generation() {
                shared = StoringMembers {
                    generation: self.classes.generation(),
                    ..StoringMembers::default()
                };
            }
            &mut shared
        } else {
            &mut local
        };
        let mut sites = Vec::new();
        for path in paths {
            let mut key = None;
            let direct = self.path_stores(ty, path, &mut |class, name, terminal| {
                key = Some(((class, name.to_owned()), terminal));
                None
            });
            let stores = key.is_some_and(|(key, terminal)| {
                self.member_stores(members, key)
                    .is_some_and(|getter| getter || (terminal && path.end == PathEnd::Call))
            });
            if direct || stores {
                sites.extend(path.site.clone());
            }
        }
        self.storing_members = shared;
        sites
    }

    /// True when `path` from a root of type `root` stores to the storage of
    /// the root (compiler.md §375 rules 1 to 3). Each step must have an
    /// object of a value type. `storing` gives the read accessor flag of a
    /// member that stores through `this`.
    fn path_stores(
        &mut self,
        root: &Type,
        path: &PathCandidate,
        storing: &mut dyn FnMut(ClassId, &str, bool) -> Option<bool>,
    ) -> bool {
        #[cfg(test)]
        super::body_check_cost::record_path();
        let mut ty = root.clone();
        let last = path.steps.len().saturating_sub(1);
        for (index, step) in path.steps.iter().enumerate() {
            // Rule 2: a step through a reference ends the path.
            if !self.is_inline_value_type(&ty) {
                return false;
            }
            match (self.apparent_type(&ty), step) {
                (Type::Class(id), PathStep::Member(name)) => {
                    let field = self
                        .classes
                        .get(id.0)
                        .and_then(|class| class.fields.iter().find(|field| field.name == *name))
                        .map(crate::check::initializer::field_input);
                    if let Some(field) = field {
                        ty = self.field_type(id, &field);
                        continue;
                    }
                    // Rule 3: a read accessor that stores stores at each
                    // read; a method that stores stores when it is called.
                    return match storing(id, name, index == last) {
                        Some(true) => true,
                        Some(false) => path.end == PathEnd::Call && index == last,
                        None => false,
                    };
                }
                (Type::FixedArray(element, _), PathStep::Element) => ty = *element,
                // Problem 8: no member of a `FixedArray` stores to its
                // receiver.
                _ => return false,
            }
        }
        path.end == PathEnd::Store
    }

    /// The read accessor flag of `key` if the member stores through `this`
    /// (compiler.md §375 rule 4). The fact comes from the path candidates
    /// of each member and the class shapes, not from a checked body.
    fn member_stores(&mut self, members: &mut StoringMembers, key: MemberKey) -> Option<bool> {
        if !members.resolved.contains(&key) {
            self.resolve_storing(members, key.clone());
        }
        members.storing.get(&key).copied()
    }

    /// Computes the fact of `key` and of each member that it depends on,
    /// and marks each of them resolved (compiler.md §375 rule 4). A path
    /// depends on at most one member: the first step that is not a field.
    /// The facts are the least fixed point over these dependencies, so
    /// recursion between members has a total fact. A worklist evaluates
    /// each path once to find its dependency. A dependent keeps whether
    /// it calls the terminal member, so propagation needs no second scan.
    fn resolve_storing(&mut self, members: &mut StoringMembers, key: MemberKey) {
        let prog = self.prog;
        // Each member that the query reaches, with its read accessor flag.
        let mut found: HashMap<MemberKey, bool> = HashMap::new();
        // Each dependency keeps its dependent member and terminal call flag.
        let mut dependents: HashMap<MemberKey, Vec<(MemberKey, bool)>> = HashMap::new();
        let mut stores: Vec<MemberKey> = Vec::new();
        let mut pending = vec![key];
        while let Some(key) = pending.pop() {
            if members.resolved.contains(&key) || found.contains_key(&key) {
                continue;
            }
            let member = self
                .classes
                .get(key.0 .0)
                .filter(|class| class.is_value)
                .and_then(|class| prog.paths.members.get(&class.pos))
                .and_then(|class| class.get(&key.1));
            found.insert(key.clone(), member.is_some_and(|member| member.getter));
            let Some(member) = member else {
                continue;
            };
            let this = Type::Class(key.0);
            let mut direct = false;
            for path in &member.paths {
                let mut dependency = None;
                direct |= self.path_stores(&this, path, &mut |class, name, terminal| {
                    dependency = Some(((class, name.to_owned()), terminal));
                    members.storing.get(&(class, name.to_owned())).copied()
                });
                if let Some((dependency, terminal)) = dependency {
                    if !members.resolved.contains(&dependency) {
                        dependents
                            .entry(dependency.clone())
                            .or_default()
                            .push((key.clone(), terminal && path.end == PathEnd::Call));
                        pending.push(dependency);
                    }
                }
            }
            if direct {
                stores.push(key);
            }
        }
        for key in &stores {
            members.storing.insert(key.clone(), found[key]);
        }
        while let Some(stored) = stores.pop() {
            for (dependent, call) in dependents.remove(&stored).unwrap_or_default() {
                if members.storing.contains_key(&dependent) {
                    continue;
                }
                // The first scan carries the terminal call fact.
                let getter = members.storing[&stored];
                if getter || call {
                    members.storing.insert(dependent.clone(), found[&dependent]);
                    stores.push(dependent);
                }
            }
        }
        members.resolved.extend(found.into_keys());
    }
}
