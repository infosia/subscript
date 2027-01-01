//! Checks short-circuit logical expressions (compiler.md §232 and §300).
use super::*;
use crate::check::{rejection::RejectionSite, FnCtx};
impl<'p> Checker<'p> {
    pub(super) fn check_logical(
        &mut self,
        b: &ast::LogicalExpression<'_>,
        ctx: Option<&Type>,
        fx: &mut FnCtx<'p>,
        pos: Pos,
    ) -> hir::Expr {
        let void_leaves = self.void_leaf_place.take();
        if b.operator == ast::LogicalOperator::Coalesce {
            return self.check_nullish(b, ctx, fx, pos);
        }
        let tested = self.staying.descriptor_permits.get(&self.pos(b.span))
            == Some(&crate::check::descriptor_read::Permit::Test);
        let discarded_right = void_leaves == Some(super::VoidLeafPlace::Statement);
        let truth_test = tested || self.staying.truth_operands.contains(&self.pos(b.span));
        if tested {
            self.permit_descriptor(&b.left, crate::check::descriptor_read::Permit::Test);
            self.permit_descriptor(&b.right, crate::check::descriptor_read::Permit::Test);
        } else if discarded_right {
            // §448: the left operand in a statement place is a test (§441).
            self.permit_descriptor(&b.left, crate::check::descriptor_read::Permit::Test);
        } else if b.operator == ast::LogicalOperator::Or {
            self.permit_descriptor(&b.left, crate::check::descriptor_read::Permit::Value);
        }
        if truth_test || discarded_right {
            self.mark_truth_operand(&b.left);
            self.permit_never_truth_operand(&b.left);
        }
        if truth_test && !discarded_right {
            self.mark_truth_operand(&b.right);
            self.permit_never_truth_operand(&b.right);
        }
        // §232 rules 1 and 4: each operand of `||` and the right
        // operand of `&&` keep the context.
        let left_ctx = (b.operator == ast::LogicalOperator::Or)
            .then(|| self.operand_context(&b.left, ctx))
            .flatten();
        let left = self.check_expr(&b.left, left_ctx.as_ref(), fx);
        let left = if truth_test || discarded_right {
            self.nullable_truth_test(left, fx)
        } else {
            left
        };
        let right_ctx = self.operand_context(&b.right, ctx);
        let right = self.check_logical_right(&left, b, right_ctx.as_ref(), void_leaves, fx);
        let right = if truth_test && !discarded_right {
            self.nullable_truth_test(right, fx)
        } else {
            right
        };
        // compiler.md §300 rules 1 and 2: only the left operand
        // is a truth test when the right operand is discarded.
        self.require_logical_bool(&left, truth_test || discarded_right);
        if !discarded_right {
            self.require_logical_bool(&right, truth_test);
        }
        let ty = if discarded_right {
            Type::Void
        } else if self.involves_type_parameter(&left.ty) || self.involves_type_parameter(&right.ty)
        {
            if b.operator == ast::LogicalOperator::And
                && self.apparent_type(&(right.ty)) == Type::Bool
                && !matches!(self.apparent_type(&left.ty), Type::Nullable(_, _))
            {
                Type::Bool
            } else {
                self.generic_union(&left.ty, &right.ty)
            }
        } else {
            Type::Bool
        };
        let op = if b.operator == ast::LogicalOperator::And {
            BinOp::And
        } else {
            BinOp::Or
        };
        hir::Expr {
            source_end: 0,
            pending_work: None,
            kind: ExprKind::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            },
            ty,
            pos,
        }
    }

    fn require_logical_bool(&mut self, side: &hir::Expr, truth_test: bool) {
        if !self.instance_restriction(
            crate::check::opaque::InstanceRestriction::BooleanContext,
            &side.ty,
        ) && !matches!(self.apparent_type(&side.ty), Type::Bool | Type::Error)
        {
            let name = self.type_name(&side.ty);
            if truth_test {
                self.reject_truth_test(
                    RejectionSite::LogicalNonBooleanOperand,
                    format!("logical operators require booleans, got `{}`", name),
                    side.pos.clone(),
                    &side.ty,
                );
            } else {
                self.reject_subset(
                    RejectionSite::LogicalNonBooleanOperand,
                    format!("logical operators require booleans, got `{}`", name),
                    side.pos.clone(),
                );
            }
        }
    }
}
