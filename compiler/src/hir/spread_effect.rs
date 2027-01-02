//! Write classification for spread operands (§434).
use super::{Expr, ExprKind as K, HirChild};

/// Whether a spread must read its source before a later writer (§434).
fn requires_ordered_spread(elements: &[super::ArrayLitElem]) -> bool {
    elements.iter().enumerate().any(|(index, element)| {
        element.spread.is_some()
            && elements[index + 1..]
                .iter()
                .any(|later| later.expr.can_write_spread_source())
    })
}

impl Expr {
    /// Whether this literal requires reads at each spread position (§434).
    pub fn requires_ordered_spread(&self) -> bool {
        matches!(&self.kind, K::ArraySpreadLit(elements) if requires_ordered_spread(elements))
    }

    /// Whether evaluation can write memory held by a spread source (§434).
    pub fn can_write_spread_source(&self) -> bool {
        match &self.kind {
            K::Int(_)
            | K::Float(_)
            | K::Bool(_)
            | K::Str(_)
            | K::Null
            | K::This
            | K::Local(..)
            | K::Global(..)
            | K::FuncRef(_)
            | K::EnumMember { .. }
            | K::Unassigned
            | K::Zero
            | K::RawNew { .. }
            | K::LambdaMember(_)
            | K::Lambda { .. } => false,
            K::Unary { .. }
            | K::Binary { .. }
            | K::AbsenceTest { .. }
            | K::Cast(_)
            | K::BoxValue(_)
            | K::Field { .. }
            | K::Length(_)
            | K::Index { .. }
            | K::ArrayLit(_)
            | K::ArraySpreadLit(_)
            | K::Template(_)
            | K::Cond { .. }
            | K::Prefix { .. }
            | K::Seq { .. } => self.children().into_iter().any(|child| match child {
                HirChild::Expr(expr) => expr.can_write_spread_source(),
                HirChild::Stmt(statement) => statement.can_write_spread_source(),
            }),
            K::Assign { .. }
            | K::Call { .. }
            | K::New { .. }
            | K::DescriptorLit { .. }
            | K::Yield(_)
            | K::AsyncSuspend
            | K::AsyncCall { .. }
            | K::AsyncHandleCreate { .. }
            | K::TaskGroup { .. }
            | K::AsyncAll { .. }
            | K::AsyncHandleAwait(_)
            | K::AsyncHandleTransfer { .. } => true,
        }
    }
}

impl super::Stmt {
    fn can_write_spread_source(&self) -> bool {
        self.children().into_iter().any(|child| match child {
            HirChild::Expr(expr) => expr.can_write_spread_source(),
            HirChild::Stmt(stmt) => stmt.can_write_spread_source(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hir::*;
    use crate::types::{ClassId, EnumId, Type};

    fn expr(kind: K) -> Expr {
        Expr {
            source_end: 0,
            pending_work: None,
            kind,
            ty: Type::I32,
            pos: crate::diag::Pos::new("spread.ts", 1, 1),
        }
    }

    #[test]
    fn each_expression_kind_has_a_write_row() {
        for call_child in [false, true] {
            let leaf = || {
                Box::new(expr(if call_child {
                    K::Call {
                        reference_writes: vec![],
                        empty_removal: crate::hir::EmptyRemoval::Trap,
                        box_fill: false,
                        callee: Callee::Func(Symbol::from_full_text("child")),
                        args: vec![],
                    }
                } else {
                    K::Int(1)
                }))
            };
            let sym = || Symbol::from_full_text("test");
            let class = ClassId(0);
            let rows = vec![
                (K::Int(1), false),
                (K::Float(1.0), false),
                (K::Bool(true), false),
                (K::Str(String::new()), false),
                (K::Null, false),
                (K::This, false),
                (K::Local("x".into(), Type::I32, false), false),
                (K::Global(sym(), false), false),
                (K::FuncRef(sym()), false),
                (
                    K::EnumMember {
                        id: EnumId(0),
                        member: "x".into(),
                        value: 0,
                    },
                    false,
                ),
                (
                    K::Unary {
                        op: UnOp::Neg,
                        operand: leaf(),
                    },
                    false,
                ),
                (
                    K::Binary {
                        op: BinOp::Add,
                        left: leaf(),
                        right: leaf(),
                    },
                    false,
                ),
                (
                    K::AbsenceTest {
                        value: leaf(),
                        negated: false,
                    },
                    false,
                ),
                (
                    K::Assign {
                        update: None,
                        op: None,
                        target: leaf(),
                        value: leaf(),
                    },
                    true,
                ),
                (K::Cast(leaf()), false),
                (K::BoxValue(leaf()), false),
                (
                    K::Call {
                        reference_writes: vec![],
                        empty_removal: crate::hir::EmptyRemoval::Trap,
                        box_fill: false,
                        callee: Callee::Func(sym()),
                        args: vec![],
                    },
                    true,
                ),
                (
                    K::New {
                        class,
                        args: vec![],
                    },
                    true,
                ),
                (
                    K::DescriptorLit {
                        class,
                        fields: vec![],
                    },
                    true,
                ),
                (K::Unassigned, false),
                (K::Zero, false),
                (K::RawNew { class }, false),
                (
                    K::Field {
                        obj: leaf(),
                        name: "x".into(),
                    },
                    false,
                ),
                (K::Length(leaf()), false),
                (
                    K::Index {
                        obj: leaf(),
                        index: leaf(),
                        element_key: None,
                        checked: true,
                    },
                    false,
                ),
                (K::ArrayLit(vec![*leaf()]), false),
                (
                    K::ArraySpreadLit(vec![ArrayLitElem {
                        box_value: false,
                        expr: *leaf(),
                        spread: None,
                    }]),
                    false,
                ),
                (K::Template(vec![TplPart::Expr(*leaf())]), false),
                (K::LambdaMember(LambdaId(0)), false),
                (
                    K::Lambda {
                        called: false,
                        group: None,
                        id: LambdaId(0),
                        params: vec![],
                        is_async: false,
                        owns_environment: false,
                        ret: Type::Void,
                        body: vec![],
                        captures: vec![],
                        can_raise: false,
                    },
                    false,
                ),
                (K::Yield(None), true),
                (K::AsyncSuspend, true),
                (
                    K::AsyncCall {
                        callee: AsyncCallee::Function(sym()),
                        args: vec![],
                    },
                    true,
                ),
                (
                    K::AsyncHandleCreate {
                        callee: AsyncCallee::Function(sym()),
                        args: vec![],
                        origin: 0,
                    },
                    true,
                ),
                (
                    K::TaskGroup {
                        operation: TaskGroupOperation::Create,
                        args: vec![],
                        origin: None,
                    },
                    true,
                ),
                (
                    K::AsyncAll {
                        mode: AsyncAggregate::All,
                        jobs: leaf(),
                        origin: 0,
                    },
                    true,
                ),
                (K::AsyncHandleAwait(leaf()), true),
                (
                    K::AsyncHandleTransfer {
                        value: leaf(),
                        origin: 0,
                    },
                    true,
                ),
                (
                    K::Cond {
                        cond: leaf(),
                        then: leaf(),
                        els: leaf(),
                    },
                    false,
                ),
                (
                    K::Prefix {
                        statements: vec![],
                        value: leaf(),
                    },
                    false,
                ),
                (
                    K::Seq {
                        effects: vec![],
                        value: leaf(),
                    },
                    false,
                ),
            ];
            let declaration = include_str!("../hir.rs")
                .split("pub enum ExprKind {")
                .nth(1)
                .unwrap()
                .split("\n}\n")
                .next()
                .unwrap();
            let variants = declaration
                .lines()
                .filter(|line| {
                    line.starts_with("    ")
                        && !line.starts_with("     ")
                        && !line.trim().starts_with("///")
                        && line.trim().chars().next().is_some_and(char::is_uppercase)
                })
                .count();
            assert_eq!(rows.len(), variants, "each expression kind needs a row");
            let mut seen = std::collections::HashSet::new();
            for (kind, expected) in rows {
                let depends = matches!(
                    &kind,
                    K::Unary { .. }
                        | K::Binary { .. }
                        | K::AbsenceTest { .. }
                        | K::Cast(_)
                        | K::BoxValue(_)
                        | K::Field { .. }
                        | K::Length(_)
                        | K::Index { .. }
                        | K::ArrayLit(_)
                        | K::ArraySpreadLit(_)
                        | K::Template(_)
                        | K::Cond { .. }
                        | K::Prefix { .. }
                        | K::Seq { .. }
                );
                let expected = expected || (depends && call_child);
                assert!(seen.insert(std::mem::discriminant(&kind)));
                assert_eq!(
                    expr(kind.clone()).can_write_spread_source(),
                    expected,
                    "{kind:?}"
                );
                let nested = expr(K::ArrayLit(vec![expr(kind)]));
                assert_eq!(nested.can_write_spread_source(), expected);
            }
        }
    }
}
