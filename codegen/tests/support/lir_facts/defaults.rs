//! Shared LIR target cost (debug): 2169 checker calls, measured 11.83 s.
//! Independent synthesized default facts from checked HIR (§291 rules 1 and 3).
use super::*;

type Owners<'a> = std::collections::HashMap<hir::LambdaId, &'a hir::Expr>;
fn lambda<'a>(owners: &Owners<'a>, id: hir::LambdaId) -> Option<&'a hir::Expr> {
    owners.get(&id).copied()
}

/// An async default boundary catches defaults at the caller.
pub(super) fn async_inputs<'a>(
    hir: &hir::Module,
    owners: &Owners<'_>,
    expr: &'a hir::Expr,
) -> Option<&'a [hir::Expr]> {
    let (params, args) = match &expr.kind {
        hir::ExprKind::AsyncCall { callee, args }
        | hir::ExprKind::AsyncHandleCreate { callee, args, .. } => (
            declared_async_callee_parameters(hir, callee, &expr.pos).ok()?,
            args,
        ),
        hir::ExprKind::Call { callee, args, .. } => {
            let defaults = callee.lambda_defaults()?;
            if !matches!(
                lambda(owners, defaults.id)?.kind,
                hir::ExprKind::Lambda { is_async: true, .. }
            ) {
                return None;
            }
            (parameters(owners, defaults.id)?, args)
        }
        _ => return None,
    };
    params
        .iter()
        .skip(args.len())
        .any(|p| p.default_can_raise)
        .then_some(args)
}

/// A failed-handle helper exists once per result type that needs a boundary.
pub(super) fn failed_results(hir: &hir::Module) -> Vec<Type> {
    let owners = hir.lambda_owners().expect("unique owners");
    let mut results = Vec::new();
    walk_placed_module_expressions(hir, &mut |expr| {
        if async_inputs(hir, &owners, expr).is_some() {
            let result = match &expr.kind {
                hir::ExprKind::AsyncCall { .. } => &expr.ty,
                _ => match &expr.ty {
                    Type::AsyncHandle(result) => &**result,
                    _ => return,
                },
            };
            if !results.contains(result) {
                results.push(result.clone());
            }
        }
    });
    results
}

/// A captured default has its own lambda-ABI helper, once per owner and parameter.
pub(super) fn captured_helpers<'a>(hir: &'a hir::Module) -> Vec<&'a Pos> {
    let owners = hir.lambda_owners().expect("unique owners");
    let owners = &owners;
    let mut helpers = BTreeMap::new();
    let mut record = |expr: &'a hir::Expr| {
        let hir::ExprKind::Call { callee, args, .. } = &expr.kind else {
            return;
        };
        let Some(defaults) = callee.lambda_defaults() else {
            return;
        };
        if !matches!(lambda(owners, defaults.id).map(|e| &e.kind), Some(hir::ExprKind::Lambda { captures, .. }) if !captures.is_empty())
        {
            return;
        }
        for (index, param) in parameters(owners, defaults.id)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .skip(args.len())
        {
            if let Some(default) = &param.default {
                helpers.insert((defaults.id.0, index), &default.pos);
            }
        }
    };
    walk_placed_module_expressions(hir, &mut record);
    // compiler.md §440 rule 6: defaults can call another captured default.
    for default in omitted_lambda_defaults(hir) {
        walk_expr(hir, default, &mut record);
    }
    helpers.into_values().collect()
}

/// The default value of each lambda parameter that a call omits, once per
/// lambda and parameter, as its default helper is lowered once. The walk of
/// a lambda does not enter its defaults (compiler.md §288 rule 2), so a
/// lambda written in such a default is reached here (§371 rule 5a).
pub(crate) fn omitted_lambda_defaults(hir: &hir::Module) -> Vec<&hir::Expr> {
    let owners = hir.lambda_owners().expect("unique owners");
    let owners = &owners;
    let mut values = BTreeMap::new();
    let mut work = Vec::new();
    walk_module_expressions(hir, &mut |expr| work.push(expr));
    while let Some(expr) = work.pop() {
        let hir::ExprKind::Call { callee, args, .. } = &expr.kind else {
            continue;
        };
        let Some(defaults) = callee.lambda_defaults() else {
            continue;
        };
        for (index, param) in parameters(owners, defaults.id)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .skip(args.len())
        {
            if let Some(default) = &param.default {
                if values.insert((defaults.id.0, index), default).is_none() {
                    walk_expr(hir, default, &mut |inner| work.push(inner));
                }
            }
        }
    }
    values.into_values().collect()
}

fn parameters<'a>(owners: &Owners<'a>, id: hir::LambdaId) -> Option<&'a [hir::Param]> {
    match &lambda(owners, id)?.kind {
        hir::ExprKind::Lambda { params, .. } => Some(params),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use subscript_codegen::lir::lower_module;
    use subscript_compiler::{check_program, SourceFile};

    fn fixture() -> (hir::Module, l::Module) {
        let hir = check_program(&[SourceFile::new(
            "defaults.ts",
            r#"
            function fail(): i32 { throw new Error("failed"); }
            export async function main(): Promise<void> {
                const k: i32 = 5;
                const cap = (n: i32 = k): i32 => n;
                print(`${cap()}`);
                const al = async (n: i32 = fail()): Promise<void> => {};
                try { const p = al(); print("after"); await p; } catch (e) {}
            }
        "#,
        )])
        .expect("checks");
        let lir = lower_module(&hir).expect("lowers");
        assert!(super::super::dropped_facts(&hir, &lir).is_empty());
        (hir, lir)
    }

    #[test]
    fn removing_the_failed_handle_allocation_is_a_finding() {
        let (hir, mut lir) = fixture();
        let helper = lir
            .functions
            .iter_mut()
            .find(|f| f.source_name.starts_with("<failed async default"))
            .expect("failed handle helper");
        helper.creation_traps.clear();
        assert!(super::super::dropped_facts(&hir, &lir)
            .iter()
            .any(|f| f.contains("trap \"Allocation\"")));
    }

    #[test]
    fn removing_the_captured_default_lambda_role_is_a_finding() {
        let (hir, mut lir) = fixture();
        let helper = lir
            .functions
            .iter()
            .flat_map(|f| &f.blocks)
            .flat_map(|b| &b.instructions)
            .find_map(|i| match &i.kind {
                l::InstructionKind::Call(l::CallTarget {
                    kind: l::CallTargetKind::ClosureDefault { helper, .. },
                    ..
                }) => Some(*helper),
                _ => None,
            })
            .expect("captured default helper");
        lir.functions[helper.0 as usize].kind = l::FunctionKind::SynthesizedHelper;
        assert!(super::super::dropped_facts(&hir, &lir)
            .iter()
            .any(|f| f.contains("lambda function ids")));
    }
}
