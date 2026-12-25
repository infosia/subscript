//! Parameter contracts in checked HIR.
use super::{Expr, ForeignTypeProvenance};
use crate::{diag::Pos, types::Type};

/// Parameter escape destination (compiler.md §274 rule 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[non_exhaustive]
pub enum EscapeKind {
    /// The value stays in the call.
    #[default]
    None,
    /// Managed storage retains the value.
    Managed,
    /// A C callback boundary receives the value.
    CCallback,
}

/// One function parameter.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Param {
    /// Parameter name.
    pub name: String,
    /// True when the declaration has the optional `?` token (§416).
    pub optional: bool,
    /// Resolved type.
    pub ty: Type,
    /// Checked default value, when declared (`a11`).
    pub default: Option<Expr>,
    /// Whether the caller-evaluated default can raise an exception (§156).
    pub default_can_raise: bool,
    /// C spelling absorbed at this foreign boundary parameter.
    pub foreign_provenance: Option<ForeignTypeProvenance>,
    /// Escape destination of this parameter (compiler.md §274 rule 6).
    pub escape_kind: EscapeKind,
    /// Position of the parameter.
    pub pos: Pos,
}

impl Param {
    /// Creates a required parameter with its declared type and source position.
    #[must_use]
    pub fn new(name: impl Into<String>, ty: Type, pos: Pos) -> Self {
        Self {
            name: name.into(),
            ty,
            pos,
            optional: false,
            default: None,
            default_can_raise: false,
            foreign_provenance: None,
            escape_kind: EscapeKind::None,
        }
    }
}

impl super::Module {
    /// Whether this type can carry a closure environment (compiler.md §118).
    #[must_use]
    pub fn carries_capture(&self, ty: &Type) -> bool {
        fn carries(
            m: &super::Module,
            ty: &Type,
            seen: &mut std::collections::HashSet<usize>,
        ) -> bool {
            match ty {
                Type::Func(_) | Type::Generator(_) => true,
                Type::Array(t)
                | Type::FixedArray(t, _)
                | Type::Set(t)
                | Type::Nullable(t, _)
                | Type::IterResult(t) => carries(m, t, seen),
                Type::Map(k, v) => carries(m, k, seen) || carries(m, v, seen),
                Type::Class(id) => {
                    seen.insert(id.0)
                        && m.classes
                            .get(id.0)
                            .is_some_and(|c| c.fields.iter().any(|f| carries(m, &f.ty, seen)))
                }
                _ => false,
            }
        }
        carries(self, ty, &mut std::collections::HashSet::new())
    }
}
