//! Parameter-default owners (compiler.md §439 rule 2).
//! Cost: 66 in-process checker calls; measured test time: 0.10 seconds.

use crate::{check_program, SourceFile};

#[test]
fn parameter_defaults_hold_prefix_declarations() {
    let prefix = r#"
class K { s: string | null = null; b: boolean = false; n: i32 = 0; }
function gns(): string | null { return null; }
function gk(): K { return new K(); }
function maybe(): K | null { return null; }
const xs: i32[] = [];
function gx(): i32[] { return xs; }
function next(): i32 { return 1; }
const N: string | null = null;
function dflt(): string { return gns() ?? "d"; }
"#;
    // This table lists stored operand kinds and operator controls by hand.
    let cases = [
        ("string", "gns() ?? \"d\"", true),
        ("string", "maybe()?.s ?? \"d\"", true),
        ("boolean", "(gk().b ||= true)", true),
        ("boolean", "(gk().b &&= true)", true),
        ("string", "(gk().s ??= \"d\")", true),
        ("i32", "(gk().n += 1)", false),
        ("i32", "gx().push(1, 2)", true),
        ("i32", "xs.push(next(), 2)", true),
        ("i32", "gx().push(1)", false),
        ("string", "N ?? \"d\"", false),
        ("string", "dflt()", false),
    ];
    for (ty, expr, prefix_needed) in cases {
        let param = format!("v: {ty} = {expr}");
        let owners = [
            format!("function f({param}): {ty} {{ return v; }}"),
            format!("const f = ({param}): {ty} => v;"),
            format!("function outer(): void {{ const f = ({param}): {ty} => v; }}"),
            format!("const f = async ({param}): Promise<{ty}> => v;"),
            format!("class C {{ f = ({param}): {ty} => v; }}"),
            format!(
                "function call(f: (v: {ty}) => {ty}, value: {ty}): {ty} {{ return f(value); }}\n\
                 function outer(value: {ty}): {ty} {{ return call(({param}): {ty} => v, value); }}"
            ),
        ];
        for owner in owners {
            let module = check_program(&[SourceFile::new("test.ts", format!("{prefix}{owner}"))])
                .expect(&owner);
            if prefix_needed {
                assert!(has_prefix_declaration(&module), "{owner}");
            }
        }
    }
}

fn has_prefix_declaration(module: &crate::hir::Module) -> bool {
    use crate::hir::{ExprKind, ExpressionOwner, HirChild, Stmt};
    fn visit(child: HirChild<'_>) -> bool {
        let children = match child {
            HirChild::Expr(expr) => {
                if matches!(&expr.kind, ExprKind::Prefix { statements, .. } if matches!(statements.first(), Some(Stmt::Let { .. })))
                {
                    return true;
                }
                expr.children()
            }
            HirChild::Stmt(stmt) => stmt.children(),
        };
        children.into_iter().any(visit)
    }
    module.expression_owners().any(|owner| match owner {
        ExpressionOwner::Expr(expr) => visit(HirChild::Expr(expr)),
        ExpressionOwner::Body { statements, .. } => {
            statements.iter().any(|stmt| visit(HirChild::Stmt(stmt)))
        }
    })
}
