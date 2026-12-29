use subscript_compiler::{check_program, hir, SourceFile};

const SUPPORT: &str = "class Box {\n\
                      \x20 v: i32;\n\
                      \x20 constructor(v: i32) { this.v = v; }\n\
                      }\n\
                      function maybe(keep: boolean): Box | null {\n\
                      \x20 return keep ? new Box(1) : null;\n\
                      }\n";

#[test]
fn switch_case_tests_without_a_prefix_check_clean() {
    let source = format!(
        "{SUPPORT}function five(): i32 {{ return 5; }}\n\
         export function main(): void {{\n\
         \x20 const fb: Box = new Box(1);\n\
         \x20 switch (0) {{\n\
         \x20   case fb.v: break;\n\
         \x20   case five(): break;\n\
         \x20   default: break;\n\
         \x20 }}\n\
         }}\n"
    );
    check_program(&[SourceFile::new("test.ts", source)])
        .expect("case tests without a synthetic prefix must check");
}

#[test]
fn a_for_condition_prefix_stays_at_the_head_of_the_guarded_body() {
    let source = format!(
        "{SUPPORT}export function main(): void {{\n\
         \x20 const fb: Box = new Box(1);\n\
         \x20 let count: i32 = 0;\n\
         \x20 for (let i: i32 = 0; i < 3 && (maybe(true) ?? fb).v > 0; i++) {{ count++; }}\n\
         }}\n"
    );
    let module =
        check_program(&[SourceFile::new("test.ts", source)]).expect("the for condition must check");
    let main = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .expect("main must exist");
    let hir::Stmt::Block(loop_block) = &main.body[2] else {
        panic!("the rewritten for must be a block: {:?}", main.body[2]);
    };
    let [hir::Stmt::Let { name: init, .. }, hir::Stmt::For {
        body,
        init: _,
        step: _,
        cond: _,
        pos: _,
    }] = loop_block.as_slice()
    else {
        panic!("the block must own the initializer and for: {loop_block:?}");
    };
    assert_eq!(init, "i");
    let [hir::Stmt::Let { name: prefix, .. }, hir::Stmt::If {
        cond: _,
        then: _,
        els: _,
        pos: _,
    }] = body.as_slice()
    else {
        panic!("the guarded body must start with the condition prefix: {body:?}");
    };
    assert!(prefix.starts_with("[["), "synthetic local: {prefix}");
}

#[test]
fn a176_and_a177_shapes_have_no_diagnostics() {
    for (name, source) in [
        (
            "a176-compound-through-accessor.ts",
            include_str!("../../corpus/accept/a176-compound-through-accessor.ts"),
        ),
        (
            "a177-nullish.ts",
            include_str!("../../corpus/accept/a177-nullish.ts"),
        ),
    ] {
        check_program(&[SourceFile::new(name, source)])
            .unwrap_or_else(|diagnostics| panic!("{name} must check: {diagnostics:?}"));
    }
}

fn synthetic_local_count(node: hir::HirChild<'_>) -> usize {
    let (own, children) = match node {
        hir::HirChild::Expr(expression) => (0, expression.children()),
        hir::HirChild::Stmt(statement) => (
            usize::from(matches!(statement, hir::Stmt::Let { name, .. } if name.starts_with("[["))),
            statement.children(),
        ),
    };
    own + children
        .into_iter()
        .map(synthetic_local_count)
        .sum::<usize>()
}

#[test]
fn owner_receiver_matrix_matches_hand_written_hir() {
    #[derive(Clone, Copy, Debug)]
    enum Expected {
        Hir { count: usize, index: usize },
        Prefix,
    }

    // Each row states the contract independently of the owner's implementation.
    let rows = [
        (
            "Statement",
            "(maybe() ?? fb).v",
            Expected::Hir { count: 1, index: 0 },
        ),
        (
            "Statement",
            "maybe()?.v ?? 0",
            Expected::Hir { count: 1, index: 0 },
        ),
        (
            "Declarator",
            "(pick(a) ?? fb).v",
            Expected::Hir { count: 1, index: 1 },
        ),
        (
            "Declarator",
            "pick(a)?.v ?? 0",
            Expected::Hir { count: 1, index: 1 },
        ),
        (
            "ForInit",
            "(maybe() ?? fb).v",
            Expected::Hir { count: 1, index: 0 },
        ),
        (
            "ForInit",
            "maybe()?.v ?? 0",
            Expected::Hir { count: 1, index: 0 },
        ),
        (
            "ForCond",
            "(maybe() ?? fb).v",
            Expected::Hir { count: 1, index: 0 },
        ),
        (
            "ForCond",
            "maybe()?.v ?? 0",
            Expected::Hir { count: 1, index: 0 },
        ),
        (
            "ForUpdate",
            "(maybe() ?? fb).v",
            Expected::Hir { count: 1, index: 0 },
        ),
        (
            "ForUpdate",
            "maybe()?.v ?? 0",
            Expected::Hir { count: 1, index: 0 },
        ),
        (
            "ArrowBody",
            "(maybe() ?? fb).v",
            Expected::Hir { count: 1, index: 0 },
        ),
        (
            "ArrowBody",
            "maybe()?.v ?? 0",
            Expected::Hir { count: 1, index: 0 },
        ),
        ("Initializer", "(maybe() ?? fb).v", Expected::Prefix),
        ("Initializer", "maybe()?.v ?? 0", Expected::Prefix),
        ("SwitchCase", "(maybe() ?? fb).v", Expected::Prefix),
        ("SwitchCase", "maybe()?.v ?? 0", Expected::Prefix),
    ];
    const MATRIX_SUPPORT: &str = "class Box { v: i32; constructor(v: i32) { this.v = v; } }\n\
        function maybe(): Box | null { return null; }\n\
        const fb: Box = new Box(1);\n";

    for (kind, receiver, expected) in rows {
        let site = match kind {
            "Statement" => format!("const value: i32 = {receiver};"),
            "Declarator" => format!("let a: Box = new Box(2), b: i32 = {receiver};"),
            "ForInit" => format!("for (let value: i32 = {receiver}; false;) {{}}"),
            "ForCond" => format!("for (; ({receiver}) > 0;) {{}}"),
            "ForUpdate" => format!("for (; false; {receiver}) {{ fb.v; }}"),
            "ArrowBody" => format!("const value: () => i32 = (): i32 => {receiver};"),
            "Initializer" => format!("value: i32 = {receiver};"),
            "SwitchCase" => format!("switch (0) {{ case {receiver}: break; }}"),
            _ => unreachable!(),
        };
        let head = if kind == "Initializer" {
            "class Holder {"
        } else {
            "export function main(): void {"
        };
        let pick = if kind == "Declarator" {
            "function pick(value: Box): Box | null { return value; }\n"
        } else {
            ""
        };
        let source = format!("{MATRIX_SUPPORT}{pick}{head}\n  {site}\n}}\n");
        let result = check_program(&[SourceFile::new("matrix.ts", source)]);
        match expected {
            Expected::Prefix => {
                let module = result.expect("expression owner checks");
                assert!(has_prefix_declaration(&module));
            }
            Expected::Hir { count, index } => {
                let module = result
                    .unwrap_or_else(|diagnostics| panic!("{kind} / {receiver}: {diagnostics:?}"));
                let main = module
                    .functions
                    .iter()
                    .find(|function| function.name == "main")
                    .expect("main must exist");
                let measured_count: usize = main
                    .body
                    .iter()
                    .map(|statement| synthetic_local_count(hir::HirChild::Stmt(statement)))
                    .sum();
                let list = match kind {
                    "Statement" => {
                        assert!(
                            matches!(&main.body[1], hir::Stmt::Let { name, .. } if name == "value")
                        );
                        &main.body
                    }
                    "Declarator" => {
                        let bindings: Vec<_> = main
                            .body
                            .iter()
                            .map(|statement| {
                                let hir::Stmt::Let { name, .. } = statement else {
                                    panic!("declarator statement must be Let: {statement:?}");
                                };
                                if name.starts_with("[[") {
                                    "synthetic Let"
                                } else {
                                    name.as_str()
                                }
                            })
                            .collect();
                        assert_eq!(
                            bindings,
                            ["a", "synthetic Let", "b"],
                            "{kind} / {receiver}: declaration order"
                        );
                        &main.body
                    }
                    "ForInit" => {
                        let hir::Stmt::For {
                            init: Some(init),
                            cond: _,
                            step: _,
                            body: _,
                            pos: _,
                        } = &main.body[1]
                        else {
                            panic!("initializer must precede a for: {:?}", main.body)
                        };
                        assert!(matches!(&**init, hir::Stmt::Let { name, .. } if name == "value"));
                        &main.body
                    }
                    "ForCond" => {
                        let [hir::Stmt::Block(block)] = main.body.as_slice() else {
                            panic!("loop block: {:?}", main.body)
                        };
                        let [hir::Stmt::For {
                            body,
                            init: _,
                            cond: _,
                            step: _,
                            pos: _,
                        }] = block.as_slice()
                        else {
                            panic!("for: {block:?}")
                        };
                        assert!(matches!(
                            &body[1],
                            hir::Stmt::If {
                                cond: _,
                                then: _,
                                els: _,
                                pos: _
                            }
                        ));
                        body
                    }
                    "ForUpdate" => {
                        let [hir::Stmt::For {
                            body,
                            step,
                            init: _,
                            cond: _,
                            pos: _,
                        }] = main.body.as_slice()
                        else {
                            panic!("for: {:?}", main.body)
                        };
                        assert!(matches!(&body[0], hir::Stmt::Expr(_)));
                        assert!(matches!(&step[1], hir::Stmt::Expr(_)));
                        step
                    }
                    "ArrowBody" => {
                        let [hir::Stmt::Let { init, .. }] = main.body.as_slice() else {
                            panic!("arrow binding: {:?}", main.body)
                        };
                        let hir::ExprKind::Lambda { body, .. } = &init.kind else {
                            panic!("lambda: {init:?}")
                        };
                        assert!(matches!(&body[1], hir::Stmt::Return { .. }));
                        body
                    }
                    _ => unreachable!(),
                };
                let indices: Vec<_> = list
                    .iter()
                    .enumerate()
                    .filter_map(|(index, statement)| {
                        matches!(statement, hir::Stmt::Let { name, .. } if name.starts_with("[["))
                            .then_some(index)
                    })
                    .collect();
                assert_eq!(measured_count, count, "{kind} / {receiver}");
                assert_eq!(indices, vec![index], "{kind} / {receiver}");
                println!("{kind} / {receiver}: expected count={count}, index={index}; measured count={measured_count}, indices={indices:?}");
            }
        }
    }
}

fn has_prefix_declaration(module: &subscript_compiler::hir::Module) -> bool {
    use subscript_compiler::hir::{ExprKind, ExpressionOwner, HirChild, Stmt};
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

// compiler.md §439 rule 5: eight checker calls compare stored and place operands. Cost: 0.03 s.
#[test]
fn prefix_keeps_initializer_read_rejections() {
    for stored in [false, true] {
        let operand = if stored { "read()" } else { "later" };
        for early in [false, true] {
            let binding = "const later: string | null = null;";
            let init = format!("const first: string = {operand} ?? \"d\";");
            let source = format!(
                "function read(): string | null {{ return later; }} {} {init} {}",
                if early { binding } else { "" },
                if early { "" } else { binding }
            );
            let result = check_program(&[SourceFile::new("test.ts", source)]);
            assert_eq!(result.is_ok(), early, "{result:?}");
            if let Err(diagnostics) = result {
                assert!(diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.message.contains("later")));
            }
        }
        let operand = if stored { "read()" } else { "absent" };
        for early in [false, true] {
            let field = "later: string | null = null;";
            let source = format!("const absent: string | null = null; function read(): string | null {{ return null; }} class C {{ {} first: string | null = {operand} ?? this.later; {} }}",
                if early { field } else { "" }, if early { "" } else { field });
            let result = check_program(&[SourceFile::new("test.ts", source)]);
            assert_eq!(result.is_ok(), early, "{result:?}");
            if let Err(diagnostics) = result {
                assert!(diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.message.contains("later")));
            }
        }
    }
}

// Four checker and warning scans; mean process cost over ten runs: 0.025 s.
#[test]
fn warnings_reach_stored_initializer_operands() {
    use subscript_compiler::{check_warnings, WarnCode};
    for release in [false, true] {
        let operand = format!(
            "run((): string | null => {{ const token: Token = new Token(); {} const value: i32 = token.value; return null; }})",
            if release { "Context.free(token);" } else { "" }
        );
        let support = "class Token { value: i32 = 1; } function run(f: () => string | null): string | null { return f(); }";
        let mut codes = Vec::new();
        for module_scope in [false, true] {
            let init = format!("const result: string = {operand} ?? \"d\";");
            let source = if module_scope {
                format!("{support} {init}")
            } else {
                format!("{support} export function main(): void {{ {init} }}")
            };
            let module = check_program(&[SourceFile::new("test.ts", source)])
                .expect("warning program checks");
            if module_scope {
                assert!(has_prefix_declaration(&module));
            }
            let warnings = check_warnings(&module);
            assert_eq!(warnings.len(), usize::from(release), "{warnings:?}");
            assert!(warnings
                .iter()
                .all(|warning| warning.code == WarnCode::W002));
            codes.push(
                warnings
                    .into_iter()
                    .map(|warning| warning.code)
                    .collect::<Vec<_>>(),
            );
        }
        assert_eq!(codes[0], codes[1]);
    }
}

// Two checker and warning scans; mean process cost over ten runs: 0.015 s.
#[test]
fn descriptor_default_holds_stored_operand() {
    for stored in [false, true] {
        let operand = if stored { "read()" } else { "absent" };
        let source = format!("const absent: string | null = null; function read(): string | null {{ return null; }} @Descriptor class Options {{ value?: string = {operand} ?? \"d\"; }}");
        let module = check_program(&[SourceFile::new("test.ts", source)])
            .expect("descriptor default checks");
        assert!(subscript_compiler::check_warnings(&module).is_empty());
        let field = &module
            .classes
            .iter()
            .find(|class| class.name == "Options")
            .expect("descriptor exists")
            .fields[0];
        assert_eq!(
            matches!(
                &field.init.as_ref().expect("default exists").kind,
                hir::ExprKind::Prefix { .. }
            ),
            stored
        );
        assert_eq!(has_prefix_declaration(&module), stored);
    }
}
