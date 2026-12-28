//! Element representation compatibility for spread sources (§433, §434).
use super::*;

pub(super) fn kind_matches(kind: l::SpreadKind, source: &Type) -> bool {
    matches!(
        (kind, source),
        (l::SpreadKind::Array, Type::Array(_))
            | (l::SpreadKind::FixedArray, Type::FixedArray(..))
            | (l::SpreadKind::SetValues, Type::Set(_))
            | (l::SpreadKind::StringCodePoints, Type::Str)
    )
}

pub(super) fn accepts(
    source: &Type,
    destination: &Type,
    is_value: &impl Fn(ClassId) -> bool,
) -> Result<(), &'static str> {
    let element = match source {
        Type::Array(t) | Type::FixedArray(t, _) | Type::Set(t) => t.as_ref(),
        Type::Str => &Type::Str,
        _ => return Err("invalid spread source kind"),
    };
    if element == destination
        || (matches!(destination, Type::Nullable(inner, _) if inner.as_ref() == element)
            && !matches!(element, Type::Class(id) if is_value(*id)))
        || (element == &Type::Null
            && matches!(destination, Type::Nullable(..))
            && hir::same_null_representation(element, destination))
    {
        Ok(())
    } else {
        Err("spread element representations disagree")
    }
}
