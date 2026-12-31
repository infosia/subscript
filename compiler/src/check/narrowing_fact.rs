//! A path fact carries its kind and shared-location class (compiler.md §161, §163).

use std::borrow::Borrow;
use std::hash::{Hash, Hasher};
use std::ops::Deref;

/// A live path fact. Its path identifies it at a flow join.
#[derive(Debug, Clone)]
pub(crate) struct NarrowingFact {
    pub key: String,
    pub shared: bool,
    pub kind: FactKind,
}

/// Element checks select a diagnostic; only narrowing facts change types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FactKind {
    Narrowing,
    /// The place holds the `null` literal (compiler.md §374 rule 16, §378
    /// rules 1 and 2). The key is [`NarrowingFact::null_key`] of the place,
    /// and `source` holds the store or test (compiler.md §403 rule 3a).
    Null {
        source: NullSource,
    },
    ElementCheck {
        receiver: String,
        key: String,
        const_bindings: Vec<(String, String)>,
    },
}

impl NarrowingFact {
    /// A fact of an inaccessible const key has no later consumer.
    pub(super) fn leaves_const_scope(
        &self,
        bindings: &std::collections::HashMap<String, String>,
    ) -> bool {
        match &self.kind {
            FactKind::ElementCheck { const_bindings, .. } => const_bindings
                .iter()
                .any(|(name, identity)| bindings.get(name) == Some(identity)),
            FactKind::Narrowing | FactKind::Null { .. } => false,
        }
    }

    pub(super) fn narrows_type(&self) -> bool {
        self.kind == FactKind::Narrowing
    }

    /// The prefix of the key of each null fact.
    pub(super) const NULL_KEY_PREFIX: &str = "[[null]]";

    /// The key of the null fact of the place with the path key `path`.
    pub(super) fn null_key(path: &str) -> String {
        format!("{}{path}", Self::NULL_KEY_PREFIX)
    }

    /// The null fact from a store of `null` (compiler.md §378 rule 2).
    #[cfg(test)]
    pub(super) fn null(path: &str, line: u32) -> Self {
        Self::null_source(path, NullSource::Store(line))
    }

    /// The null fact from a store or test (compiler.md §403 rule 3a).
    pub(super) fn null_source(path: &str, source: NullSource) -> Self {
        Self {
            key: Self::null_key(path),
            shared: false,
            kind: FactKind::Null { source },
        }
    }

    /// The place of a null fact.
    pub(super) fn null_place(&self) -> Option<NullPlace<'_>> {
        let FactKind::Null { source } = self.kind else {
            return None;
        };
        let path = self.key.strip_prefix(Self::NULL_KEY_PREFIX)?;
        Some(NullPlace { path, source })
    }

    /// True when the two kinds are one class of fact. Two null facts of
    /// one place can come from stores at two lines.
    fn same_kind(&self, other: &Self) -> bool {
        match (&self.kind, &other.kind) {
            (FactKind::Null { .. }, FactKind::Null { .. }) => true,
            (left, right) => left == right,
        }
    }
}

/// The source of a null fact (compiler.md §403 rule 3a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NullSource {
    Store(u32),
    Test(u32),
    /// §453 rule 2a: an inferred copy retains its source absence spelling.
    UndefinedStore(u32),
    UndefinedTest(u32),
}

impl NullSource {
    pub(super) fn is_undefined(self) -> bool {
        match self {
            Self::Store(_) | Self::Test(_) => false,
            Self::UndefinedStore(_) | Self::UndefinedTest(_) => true,
        }
    }

    pub(super) fn with_absence(self, absence: Option<crate::types::Absence>) -> Self {
        if absence != Some(crate::types::Absence::Undefined) {
            return self;
        }
        match self {
            Self::Store(line) => Self::UndefinedStore(line),
            Self::Test(line) => Self::UndefinedTest(line),
            Self::UndefinedStore(line) => Self::UndefinedStore(line),
            Self::UndefinedTest(line) => Self::UndefinedTest(line),
        }
    }
}

/// The place of a null fact (compiler.md §378 rule 1): a local, a field
/// path, a module global, or a static field. The path is the path key of
/// the place.
#[derive(Debug, Clone, Copy)]
pub(crate) struct NullPlace<'a> {
    pub path: &'a str,
    /// The store or test with its line (compiler.md §403 rule 3a).
    pub source: NullSource,
}

impl NullPlace<'_> {
    /// True for a local: the path has no field and no global root.
    pub(super) fn is_local(&self) -> bool {
        !self.path.contains('.') && !self.path.starts_with("[[global]]")
    }

    /// True when the binding `name` is the root of the place.
    pub(super) fn rooted_at(&self, name: &str) -> bool {
        self.path
            .strip_prefix(name)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
    }

    /// True when a store in `effects` ends the fact (compiler.md §378
    /// rule 4): a store to the local, or a store to the path or to a
    /// prefix of it. A call, and a store in a lambda, do not end it.
    pub(super) fn stored_by(&self, effects: &crate::hir::NarrowingEffects) -> bool {
        if self.is_local() {
            return effects.locals.contains(self.path);
        }
        effects.stores.iter().any(|stored| {
            self.path
                .strip_prefix(stored.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        })
    }
}

impl Deref for NarrowingFact {
    type Target = String;
    fn deref(&self) -> &String {
        &self.key
    }
}

impl Borrow<str> for NarrowingFact {
    fn borrow(&self) -> &str {
        &self.key
    }
}

impl Borrow<String> for NarrowingFact {
    fn borrow(&self) -> &String {
        &self.key
    }
}

impl PartialEq for NarrowingFact {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}
impl Eq for NarrowingFact {}
impl PartialOrd for NarrowingFact {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for NarrowingFact {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.key.cmp(&other.key)
    }
}
impl Hash for NarrowingFact {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}
impl PartialEq<String> for NarrowingFact {
    fn eq(&self, other: &String) -> bool {
        self.key == *other
    }
}
impl PartialEq<str> for NarrowingFact {
    fn eq(&self, other: &str) -> bool {
        self.key == other
    }
}

/// Checks the location class when a fact enters a set.
pub(super) trait FactSet {
    fn fact(&self, key: &str) -> Option<&NarrowingFact>;
    fn insert_fact(&mut self, fact: NarrowingFact) -> bool;
    fn replace_fact(&mut self, fact: NarrowingFact) -> Option<NarrowingFact>;

    fn assert_class(&self, fact: &NarrowingFact) {
        if let Some(existing) = self.fact(&fact.key) {
            debug_assert_eq!(existing.shared, fact.shared, "fact class: {}", fact.key);
            debug_assert!(existing.same_kind(fact), "fact kind: {}", fact.key);
        }
    }

    fn extend_facts(&mut self, facts: impl IntoIterator<Item = NarrowingFact>) {
        for fact in facts {
            self.insert_fact(fact);
        }
    }
}

impl FactSet for std::collections::BTreeSet<NarrowingFact> {
    fn fact(&self, key: &str) -> Option<&NarrowingFact> {
        self.get(key)
    }

    fn insert_fact(&mut self, fact: NarrowingFact) -> bool {
        self.assert_class(&fact);
        self.insert(fact)
    }

    fn replace_fact(&mut self, fact: NarrowingFact) -> Option<NarrowingFact> {
        self.assert_class(&fact);
        self.replace(fact)
    }
}

impl FactSet for std::collections::HashSet<NarrowingFact> {
    fn fact(&self, key: &str) -> Option<&NarrowingFact> {
        self.get(key)
    }

    fn insert_fact(&mut self, fact: NarrowingFact) -> bool {
        self.assert_class(&fact);
        self.insert(fact)
    }

    fn replace_fact(&mut self, fact: NarrowingFact) -> Option<NarrowingFact> {
        self.assert_class(&fact);
        self.replace(fact)
    }
}
