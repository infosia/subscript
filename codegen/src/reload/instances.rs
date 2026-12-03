//! Instance signatures for reload (compiler.md §393 rules 1 and 1a).
use super::*;

pub(super) fn is_instance(symbol: &hir::Symbol) -> bool {
    symbol
        .full_text()
        .starts_with(hir::INSTANCE_IDENTITY_PREFIX)
}

pub(super) fn signatures(module: &hir::Module) -> HashMap<hir::Symbol, (String, String)> {
    let entry = |function: &hir::Function, label: String| {
        let mut facts = Vec::new();
        for stmt in &function.body {
            lambda_facts(module, hir::HirChild::Stmt(stmt), &mut facts);
        }
        (
            function.symbol.clone(),
            (
                label,
                format!("{}|{}", signature_text(function), facts.join(";")),
            ),
        )
    };
    module
        .functions
        .iter()
        .filter(|f| is_instance(&f.symbol))
        .map(|f| entry(f, f.name.clone()))
        .chain(module.classes.iter().flat_map(|class| {
            class
                .ctor
                .iter()
                .chain(&class.methods)
                .filter(|f| is_instance(&f.symbol))
                .map(|f| entry(f, format!("{}.{}", class.name, f.name)))
        }))
        .collect()
}

pub(super) fn lambda_facts(m: &hir::Module, child: hir::HirChild<'_>, facts: &mut Vec<String>) {
    match child {
        hir::HirChild::Expr(expr) => {
            if let hir::ExprKind::Lambda { params, .. } = &expr.kind {
                if params.iter().any(|p| m.carries_capture(&p.ty)) {
                    facts.push(
                        params
                            .iter()
                            .map(|p| format!("{:?}", p.escape_kind))
                            .collect::<Vec<_>>()
                            .join(","),
                    );
                }
            }
            for child in expr.children() {
                lambda_facts(m, child, facts);
            }
        }
        hir::HirChild::Stmt(stmt) => {
            for child in stmt.children() {
                lambda_facts(m, child, facts);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_uses_the_symbol() {
        assert!(is_instance(&hir::Symbol::from_full_text(
            "[[identity:instance:61]]f<i32>"
        )));
        assert!(!is_instance(&hir::Symbol::from_full_text(
            "[[identity:module:61]]f"
        )));
        assert!(!is_instance(&hir::Symbol::from_full_text("f<i32>")));
    }
}
