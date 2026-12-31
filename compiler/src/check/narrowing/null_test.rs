//! compiler.md §403 rules 1 to 3: facts from a null test.
use super::*;

/// Narrowing facts derived from a checked leaf condition: paths known
/// non-null or known present when the condition is true / false.
/// `Checker::narrowing_paths` splits `&&` and `||` and applies the kills
/// of compiler.md §124 before it reaches a leaf.
pub(in crate::check) fn leaf_paths(
    cond: &hir::Expr,
    apparent_type: impl Fn(&Type) -> Type,
    classes: &[hir::ClassDef],
    defaulted_read: impl Fn(&hir::Expr) -> bool,
) -> (Vec<NarrowingFact>, Vec<NarrowingFact>) {
    fn const_bindings(value: &hir::Expr) -> Vec<(String, String)> {
        let mut bindings = Vec::new();
        let mut receiver = value;
        loop {
            match &receiver.kind {
                ExprKind::Index {
                    obj,
                    index,
                    element_key,
                    ..
                } => {
                    if let (ExprKind::Local(name, _, _), Some(identity)) =
                        (&index.kind, element_key)
                    {
                        if identity.starts_with("const:") {
                            bindings.push((name.clone(), identity.clone()));
                        }
                    }
                    receiver = obj;
                }
                ExprKind::Field { obj, .. } => receiver = obj,
                _ => break,
            }
        }
        bindings
    }
    let fact = |value: &hir::Expr| {
        let key = path_key(value)?;
        let kind = match &value.kind {
            ExprKind::Index {
                obj,
                element_key: Some(element),
                ..
            } => crate::check::narrowing_fact::FactKind::ElementCheck {
                receiver: path_key(obj)?,
                key: element.clone(),
                const_bindings: const_bindings(value),
            },
            _ => crate::check::narrowing_fact::FactKind::Narrowing,
        };
        Some(NarrowingFact {
            key,
            kind,
            shared: value.is_shared_location(classes),
        })
    };
    if let Some(value) = crate::check::exception::instanceof_narrowed_value(cond) {
        return (fact(value).into_iter().collect(), Vec::new());
    }
    // compiler.md §406 rule 4: a read of a presence parameter is the
    // presence test of its optional parameter.
    if let ExprKind::Local(name, _, _) = &cond.kind {
        if let Some(parameter) = crate::check::presence_parameter(name) {
            let fact = NarrowingFact {
                key: parameter.to_string(),
                kind: crate::check::narrowing_fact::FactKind::Narrowing,
                shared: false,
            };
            return (vec![fact], Vec::new());
        }
    }
    if let ExprKind::AbsenceTest { value, negated } = &cond.kind {
        if let Some(key) = fact(value) {
            return if *negated {
                (vec![key], Vec::new())
            } else {
                (Vec::new(), vec![key])
            };
        }
        return (Vec::new(), Vec::new());
    }
    if let ExprKind::Binary { op, left, right } = &cond.kind {
        // The fact of `operand` when `operand` can be absent.
        let nullable_fact = |operand: &hir::Expr| {
            let target = assignment_target(operand);
            let compared_type = if matches!(target.kind, ExprKind::Index { .. }) {
                &target.ty
            } else {
                &operand.ty
            };
            matches!(apparent_type(compared_type), Type::Nullable(_, _))
                .then(|| fact(target))
                .flatten()
        };
        let equal = matches!(op, BinOp::Eq | BinOp::StrEq);
        match op {
            BinOp::Eq | BinOp::Ne | BinOp::StrEq | BinOp::StrNe => {
                let null_test = if matches!(left.kind, ExprKind::Null) {
                    Some(right)
                } else if matches!(right.kind, ExprKind::Null) {
                    Some(left)
                } else {
                    None
                };
                if let Some(tested) = null_test {
                    // compiler.md §403 rules 1 and 3: the null arm carries
                    // the null fact, with the line of the test.
                    let null = path_key(assignment_target(tested))
                        .filter(|_| {
                            !matches!(assignment_target(tested).kind, ExprKind::Index { .. })
                        })
                        .map(|key| {
                            NarrowingFact::null_source(
                                &key,
                                super::super::narrowing_fact::NullSource::Test(cond.pos.line)
                                    .with_absence(apparent_type(&tested.ty).absence()),
                            )
                        })
                        .into_iter()
                        .collect();
                    let present = nullable_fact(tested).into_iter().collect();
                    return if equal {
                        (null, present)
                    } else {
                        (present, null)
                    };
                }
                // §219.1 rule 4: equality with a value that has no absence
                // shows that the other operand is present.
                let present = |value: &hir::Expr, other: &hir::Expr| {
                    has_no_absence(&value.ty, &apparent_type)
                        && (!defaulted_read(value)
                            || matches!(
                                apparent_type(&other.ty),
                                Type::Nullable(_, crate::types::Absence::Null)
                            ))
                };
                let tested = if present(right, left) {
                    nullable_fact(left)
                } else if present(left, right) {
                    nullable_fact(right)
                } else {
                    None
                };
                match tested {
                    Some(key) if equal => (vec![key], Vec::new()),
                    Some(key) => (Vec::new(), vec![key]),
                    None => (Vec::new(), Vec::new()),
                }
            }
            _ => (Vec::new(), Vec::new()),
        }
    } else {
        (Vec::new(), Vec::new())
    }
}
