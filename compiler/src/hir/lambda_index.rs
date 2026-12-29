//! Lambda owners for consumers of defaults (compiler.md §440 rule 5).

use super::{Expr, ExprKind, ExpressionOwner, HirChild, LambdaId, Module};
use std::collections::HashMap;

impl Module {
    /// Indexes lambda owners in one walk (compiler.md §440 rule 5).
    /// Returns the second owner if two records have the same identity.
    pub fn lambda_owners(&self) -> Result<HashMap<LambdaId, &Expr>, &Expr> {
        let mut owners = HashMap::new();
        for owner in self.expression_owners() {
            match owner {
                ExpressionOwner::Expr(value) => {
                    index_lambda_owners(HirChild::Expr(value), &mut owners)?
                }
                ExpressionOwner::Body { statements, .. } => {
                    for value in statements {
                        index_lambda_owners(HirChild::Stmt(value), &mut owners)?;
                    }
                }
            }
        }
        Ok(owners)
    }
}

pub(crate) fn index_lambda_owners<'a>(
    child: HirChild<'a>,
    owners: &mut HashMap<LambdaId, &'a Expr>,
) -> Result<(), &'a Expr> {
    let children = match child {
        HirChild::Expr(value) => {
            if let ExprKind::Lambda { id, .. } = &value.kind {
                if owners.insert(*id, value).is_some() {
                    return Err(value);
                }
            }
            value.children()
        }
        HirChild::Stmt(value) => value.children(),
    };
    for child in children {
        index_lambda_owners(child, owners)?;
    }
    Ok(())
}
