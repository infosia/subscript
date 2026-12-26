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
        // §418 rule 4: demand only fields on paths that path_stores reads.
        let mut pending: Vec<_> = paths
            .iter()
            .cloned()
            .map(|path| (ty.clone(), path))
            .collect();
        let mut seen = HashSet::new();
        while let Some((mut ty, path)) = pending.pop() {
            for step in &path.steps {
                if !self.is_inline_value_type(&ty) {
                    break;
                }
                match (self.apparent_type(&ty), step) {
                    (Type::Class(id), PathStep::Member(name)) => {
                        if let Some(field) = self.classes[id.0]
                            .fields
                            .iter()
                            .find(|f| f.name == *name)
                            .cloned()
                        {
                            ty = self.decide_field(id, &field.name, field.pos);
                        } else {
                            if seen.insert((id, name.clone())) {
                                if let Some(member) = self
                                    .prog
                                    .paths
                                    .members
                                    .get(&self.classes[id.0].pos)
                                    .and_then(|members| members.get(name))
                                {
                                    pending.extend(
                                        member
                                            .paths
                                            .iter()
                                            .cloned()
                                            .map(|path| (Type::Class(id), path)),
                                    );
                                }
                            }
                            break;
                        }
                    }
                    (Type::FixedArray(element, _), PathStep::Element) => ty = *element,
                    _ => break,
                }
            }
        }
        let paths = &self.prog.paths.bindings[binding];
        // The facts of a member come from the class vector and the path
        // candidates only, so they stay valid while the class vector does
        // not change. An opaque check gives a type parameter a constraint
        // that can change, so it keeps the facts of one binding only.
        let mut local = StoringMembers::default();
        let mut shared = self.storing_members.borrow_mut();
        let members = if self.opaque_params.is_empty() {
            if shared.generation != self.classes.generation() {
                *shared = StoringMembers {
                    generation: self.classes.generation(),
                    ..StoringMembers::default()
                };
            }
            &mut *shared
        } else {
            &mut local
        };
        let mut storing =
            |class: ClassId, member: &str| self.member_stores(members, (class, member.to_owned()));
        paths
            .iter()
            .filter(|path| self.path_stores(ty, path, &mut storing))
            .filter_map(|path| path.site.clone())
            .collect()
    }

    /// True when `path` from a root of type `root` stores to the storage of
    /// the root (compiler.md §375 rules 1 to 3). Each step must have an
    /// object of a value type. `storing` gives the read accessor flag of a
    /// member that stores through `this`.
    fn path_stores(
        &self,
        root: &Type,
        path: &PathCandidate,
        storing: &mut dyn FnMut(ClassId, &str) -> Option<bool>,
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
                        .and_then(|class| class.fields.iter().find(|field| field.name == *name));
                    if let Some(field) = field {
                        ty = self.decided_field_type(id, field);
                        continue;
                    }
                    // Rule 3: a read accessor that stores stores at each
                    // read; a method that stores stores when it is called.
                    return match storing(id, name) {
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
    fn member_stores(&self, members: &mut StoringMembers, key: MemberKey) -> Option<bool> {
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
    /// each path at most twice: once to find its dependency, and once
    /// when the dependency stores.
    fn resolve_storing(&self, members: &mut StoringMembers, key: MemberKey) {
        // Each member that the query reaches, with its read accessor flag.
        let mut found: HashMap<MemberKey, bool> = HashMap::new();
        // The paths that depend on each member: the dependent member and
        // the path.
        let mut dependents: HashMap<MemberKey, Vec<(MemberKey, &PathCandidate)>> = HashMap::new();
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
                .and_then(|class| self.prog.paths.members.get(&class.pos))
                .and_then(|class| class.get(&key.1));
            found.insert(key.clone(), member.is_some_and(|member| member.getter));
            let Some(member) = member else {
                continue;
            };
            let this = Type::Class(key.0);
            let mut direct = false;
            for path in &member.paths {
                let mut dependency = None;
                direct |= self.path_stores(&this, path, &mut |class, name| {
                    dependency = Some((class, name.to_owned()));
                    members.storing.get(&(class, name.to_owned())).copied()
                });
                if let Some(dependency) = dependency {
                    if !members.resolved.contains(&dependency) {
                        dependents
                            .entry(dependency.clone())
                            .or_default()
                            .push((key.clone(), path));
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
            for (dependent, path) in dependents.remove(&stored).unwrap_or_default() {
                if members.storing.contains_key(&dependent) {
                    continue;
                }
                let this = Type::Class(dependent.0);
                if self.path_stores(&this, path, &mut |class, name| {
                    members.storing.get(&(class, name.to_owned())).copied()
                }) {
                    members.storing.insert(dependent.clone(), found[&dependent]);
                    stores.push(dependent);
                }
            }
        }
        members.resolved.extend(found.into_keys());
    }
}
