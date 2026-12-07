use super::*;
#[test]
fn nullable_source_value_class_uses_verified_box() {
    let hir = check_program(&[SourceFile::entry("value.ts", "@ValueType class V { x: i32 = 1; } function f(): V | null { return new V(); } export function main(): void { const x = f(); if (x !== null) print(`${x.x}`); }")]).expect("nullable value checks");
    let module = lower_module(&hir).expect("nullable value lowers");
    verify_module(&module).expect("nullable value verifies");
    assert!(module
        .functions
        .iter()
        .flat_map(|f| &f.blocks)
        .flat_map(|b| &b.instructions)
        .any(|i| matches!(i.kind, InstructionKind::BoxValue { .. })));
}

#[test]
fn nullable_value_copy_fill_spread_and_default_interpret() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../corpus/accept");
    let module = lower_entry(&root, "a553-a-nullable-value-class-copies");
    verify_module(&module).expect("nullable flows verify");
    assert_eq!(
        interpret(&module).expect("nullable flows interpret"),
        include_bytes!("../../../corpus/accept/a553-a-nullable-value-class-copies.expected")
    );
}

#[test]
fn nullable_value_hir_flow_sites_have_explicit_boxes() {
    use subscript_compiler::hir::{Expr, ExprKind, HirChild, Stmt};
    fn expr(e: &Expr) -> usize {
        usize::from(matches!(e.kind, ExprKind::BoxValue(_)))
            + e.children()
                .into_iter()
                .map(|c| match c {
                    HirChild::Expr(e) => expr(e),
                    HirChild::Stmt(s) => stmt(s),
                })
                .sum::<usize>()
    }
    fn stmt(s: &Stmt) -> usize {
        s.children()
            .into_iter()
            .map(|c| match c {
                HirChild::Expr(e) => expr(e),
                HirChild::Stmt(s) => stmt(s),
            })
            .sum()
    }
    fn at_site(e: &Expr, name: &str) -> bool {
        let boxed = |v: &Expr| matches!(v.kind, ExprKind::BoxValue(_));
        let here = match (&e.kind, name) {
            (
                ExprKind::Assign { value, .. },
                "field" | "static" | "element" | "coalesce assignment",
            ) => boxed(value),
            (
                ExprKind::Call { args, .. },
                "argument" | "builtin" | "method" | "function value" | "standard",
            ) => args.iter().any(boxed),
            (
                ExprKind::AsyncCall { args, .. } | ExprKind::AsyncHandleCreate { args, .. },
                "async",
            ) => args.iter().any(boxed),
            (ExprKind::New { args, .. }, "constructor") => args.iter().any(boxed),
            (ExprKind::ArrayLit(elements), "array") => elements.iter().any(boxed),
            (ExprKind::Cond { then, els, .. }, "conditional") => boxed(then) || boxed(els),
            (ExprKind::Cond { els, .. }, "coalesce") => boxed(els),
            (
                ExprKind::Cond { then, .. },
                "nullable coalesce" | "optional coalesce" | "nullable assignment",
            ) => {
                assert!(
                    expr(then) == 0,
                    "nullable left arm must preserve its reference"
                );
                true
            }
            (ExprKind::Cond { then, .. }, "value coalesce") => boxed(then),
            (ExprKind::Yield(Some(v)), "yield") => boxed(v),
            (ExprKind::ArraySpreadLit(elements), "spread") => elements.iter().any(|e| e.box_value),
            (ExprKind::Call { box_fill, args, .. }, "fill") => *box_fill && !boxed(&args[1]),
            _ => false,
        };
        here || e.children().into_iter().any(|c| match c {
            HirChild::Expr(e) => at_site(e, name),
            HirChild::Stmt(s) => statement_site(s, name),
        })
    }
    fn statement_site(s: &Stmt, name: &str) -> bool {
        match (s, name) {
            (Stmt::Let { init, .. }, "local") if matches!(init.kind, ExprKind::BoxValue(_)) => true,
            (Stmt::Return { value: Some(v), .. }, "return")
                if matches!(v.kind, ExprKind::BoxValue(_)) =>
            {
                true
            }
            _ => s.children().into_iter().any(|c| match c {
                HirChild::Expr(e) => at_site(e, name),
                HirChild::Stmt(s) => statement_site(s, name),
            }),
        }
    }
    let cases = [
        ("local", "let x: V | null = new V();"),
        (
            "nullable coalesce",
            "let x: V | null = null; let d: V | null = null; const y: V | null = x ?? d;",
        ),
        (
            "optional coalesce",
            "let h: H | null = new H(); let d: V | null = null; const y: V | null = h?.v ?? d;",
        ),
        (
            "nullable assignment",
            "let x: V | null = null; let d: V | null = null; const y: V | null = (x ??= d);",
        ),
        (
            "value coalesce",
            "let x: V | null = null; const y: V | null = x ?? new V();",
        ),
        ("global", ""),
        ("return", ""),
        ("yield", ""),
        ("default", ""),
        ("field", "const h = new H(); h.v = new V();"),
        ("static", "H.s = new V();"),
        ("element", "const a: (V | null)[] = [null]; a[0] = new V();"),
        ("argument", "take(new V());"),
        ("method", "new H().take(new V());"),
        (
            "function value",
            "const f: (v: V | null) => void = take; f(new V());",
        ),
        ("constructor", "new C(new V());"),
        ("async", "const handle = asyncTake(new V()); await handle;"),
        (
            "spread",
            "const a: V[] = [new V()]; const b: (V | null)[] = [...a];",
        ),
        ("fill", "const a: (V | null)[] = [null]; a.fill(new V());"),
        (
            "builtin",
            "const m = new Map<i32, V | null>(); m.getOr(2, new V());",
        ),
        ("array", "const a: (V | null)[] = [new V()];"),
        ("conditional", "const x: V | null = true ? new V() : null;"),
        (
            "coalesce",
            "let x: V | null = null; const y: V | null = x ?? new V();",
        ),
        (
            "coalesce assignment",
            "let x: V | null = null; x ??= new V();",
        ),
    ];
    for (name, body) in cases {
        let global = match name {
            "global" => "let g: V | null = new V();",
            "return" => "function result(): V | null { return new V(); }",
            "yield" => "function* result(): Generator<V | null> { yield new V(); }",
            "default" => "function result(v: V | null = new V()): void {}",
            _ => "",
        };
        let async_main = if name == "async" { "async " } else { "" };
        let main_ret = if name == "async" {
            "Promise<void>"
        } else {
            "void"
        };
        let source = format!("@ValueType class V {{ n: i32 = 1; }} class H {{ v: V | null = null; static s: V | null = null; take(v: V | null): void {{}} }} class C {{ constructor(public v: V | null) {{}} }} async function asyncTake(v: V | null): Promise<void> {{}} function take(v: V | null): void {{}} {global} export {async_main}function main(): {main_ret} {{ {body} }}");
        let module = check_program(&[SourceFile::entry("flow.ts", source)])
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let defaults: usize = module
            .functions
            .iter()
            .flat_map(|f| &f.params)
            .filter_map(|p| p.default.as_ref())
            .map(expr)
            .sum();
        let count: usize = defaults
            + module
                .functions
                .iter()
                .chain(
                    module
                        .classes
                        .iter()
                        .flat_map(|c| c.methods.iter().chain(&c.ctor)),
                )
                .flat_map(|f| &f.body)
                .map(stmt)
                .sum::<usize>()
            + module.globals.iter().map(|g| expr(&g.init)).sum::<usize>()
            + module.top_level.iter().map(stmt).sum::<usize>();
        assert!(
            count > 0
                || matches!(
                    name,
                    "spread"
                        | "fill"
                        | "nullable coalesce"
                        | "optional coalesce"
                        | "nullable assignment"
                ),
            "{name} lacks an explicit box"
        );
        let site = match name {
            "global" => module
                .globals
                .iter()
                .any(|g| matches!(g.init.kind, ExprKind::BoxValue(_))),
            "default" => module.functions.iter().flat_map(|f| &f.params).any(|p| {
                p.default
                    .as_ref()
                    .is_some_and(|v| matches!(v.kind, ExprKind::BoxValue(_)))
            }),
            _ => module
                .functions
                .iter()
                .flat_map(|f| &f.body)
                .any(|s| statement_site(s, name)),
        };
        assert!(
            site,
            "{name}: conversion absent at its flow site: {:?}",
            module.functions
        );
        let lir = lower_module(&module).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        verify_module(&lir).expect("explicit boxes verify");
    }
}

#[test]
fn nullable_value_verifier_rejects_unboxed_consumers() {
    let cases = [
        ("store", "let x: V | null = null; export function main(): void { x = new V(); }"),
        ("argument", "function take(x: V | null): void {} export function main(): void { take(new V()); }"),
        ("result", "function get(): V | null { return new V(); } export function main(): void { get(); }"),
        ("yield", "function* get(): Generator<V | null> { yield new V(); } export function main(): void { for (const x of get()) {} }"),
        ("array element", "export function main(): void { const xs: (V | null)[] = [new V()]; }"),
    ];
    for (name, body) in cases {
        let source = format!("@ValueType class V {{ n: i32 = 1; }} {body}");
        let hir =
            check_program(&[SourceFile::entry("consumer.ts", source)]).expect("consumer checks");
        let mut module = lower_module(&hir).expect("boxed consumer lowers");
        verify_module(&module).expect("boxed positive control verifies");
        let mut changed = 0;
        for function in &mut module.functions {
            for block in &mut function.blocks {
                for instruction in &mut block.instructions {
                    if let InstructionKind::BoxValue { payload } = instruction.kind {
                        let result = instruction.result.expect("box result");
                        function.values[result.0 as usize].ty =
                            ValueType::Data(Type::Class(payload));
                        instruction.kind = InstructionKind::Coerce;
                        changed += 1;
                    }
                }
            }
        }
        assert!(changed > 0, "{name} has no positive box");
        let errors = verify_module(&module).expect_err("unboxed consumer rejected");
        let expected = match name {
            "store" => "global store signature is invalid",
            "argument" => "call signature disagrees with its target",
            "result" => "return has type Data(Class(",
            "yield" => "yield type disagrees with generator element",
            "array element" => "array literal signature is invalid",
            _ => unreachable!(),
        };
        assert!(
            errors.iter().any(|e| e.message.contains(expected)),
            "{name}: {errors:?}"
        );
    }
}

#[test]
fn fill_range_boxes_values_and_preserves_nullable_aliases() {
    let source = "@ValueType class V { n: i32 = 3; } function nullable(): V | null { return new V(); } export function main(): void { const v = new V(); const a: (V | null)[] = [null, null, null, null]; a.fill(v, -3, -1); const x = a[1]; if (x !== null) x.n = 10; for (const e of a) if (e !== null) print(`${e.n}`); print(`${v.n}`); const n = nullable(); const b: (V | null)[] = [null, null]; b.fill(n); const y = b[0]; if (y !== null) y.n = 20; for (const e of b) if (e !== null) print(`${e.n}`); }";
    let hir = check_program(&[SourceFile::entry("fill.ts", source)]).expect("fill checks");
    let module = lower_module(&hir).expect("fill lowers");
    verify_module(&module).expect("fill verifies");
    assert_eq!(
        interpret(&module).expect("fill interprets"),
        b"10\n3\n3\n20\n20\n"
    );
}
