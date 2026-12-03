//! Test file cost (debug): 95 checker calls, measured 0.52 s; no native build.
//! A lambda captures a parameter or a `let` that no assignment names, as it
//! captures a `const` local (compiler.md §371 rules 1–8).
#[path = "corpus/interop.rs"]
#[allow(dead_code)]
mod interop;

use subscript_compiler::{check_program, hir, Diagnostic, RuleCode, SourceFile};

fn check(source: &str) -> Result<(), Vec<Diagnostic>> {
    check_program(&[SourceFile::new("capture.ts", source)]).map(|_| ())
}

/// The S009 of a capture of `name` that the function assigns at `line`.
fn assigned(source: &str, name: &str, line: u32) -> Diagnostic {
    let called = source.replace(" const escaped = read;", "");
    if !source.contains("for (let x of") && !source.contains("async ()") {
        unassigned(&called);
    }
    let diagnostics = check(source).expect_err(source);
    assert_eq!(diagnostics.len(), 1, "{source}: {diagnostics:?}");
    let diagnostic = diagnostics[0].clone();
    assert_eq!(diagnostic.code, RuleCode::S009, "{source}");
    assert!(
        diagnostic.message.contains(&format!("`{name}`"))
            && diagnostic
                .message
                .contains(&format!("which the function assigns at line {line}")),
        "{source}: {}",
        diagnostic.message
    );
    diagnostic
}

fn unassigned(source: &str) {
    check(source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
}

// Cost (debug): 24 checker calls; no native build.
#[test]
fn each_assignment_form_names_the_binding() {
    for form in ["p = 2;", "p += 2;", "p -= 2;", "p <<= 1;", "p++;", "--p;"] {
        for (header, line) in [
            ("function f(p: i32): i32 {", 3),
            ("function f(): i32 {\nlet p: i32 = 1;", 4),
        ] {
            let source = format!(
                "{header}\nconst read = (): i32 => p; const escaped = read;\n{form}\nreturn read();\n}}\nexport function main(): void {{}}"
            );
            assigned(&source, "p", line);
            unassigned(&source.replace(form, ""));
        }
    }
}

// Cost (debug): 9 checker calls; no native build.
#[test]
fn an_assignment_at_each_place_of_the_function_names_the_binding() {
    // compiler.md §376 rule 6: an assignment before the lambda cannot run
    // after it, so the lambda captures by value.
    unassigned("function f(k: i32): i32 {\nlet n: i32 = 1;\nn = 3;\nconst read = (): i32 => n; const escaped = read;\nreturn read();\n}\nexport function main(): void {}");
    for (body, line) in [
        // Before the lambda and after it: the message names the write after it.
        ("n = 3;\nconst read = (): i32 => n; const escaped = read;\nn = 4;\nreturn read();", 5),
        // After the lambda.
        ("const read = (): i32 => n; const escaped = read;\nn = 3;\nreturn read();", 4),
        // In a loop that follows the lambda.
        (
            "const read = (): i32 => n; const escaped = read;\nfor (const x of [1, 2]) { n = x; }\nreturn read();",
            4,
        ),
        // In the body of another lambda.
        (
            "const read = (): i32 => k; const escaped = read;\nconst write = (): void => { const inner = (): void => { k = 4; }; inner(); };\nwrite();\nreturn read();",
            4,
        ),
    ] {
        let name = if body.contains("k =") { "k" } else { "n" };
        let source =
            format!("function f(k: i32): i32 {{\nlet n: i32 = 1;\n{body}\n}}\nexport function main(): void {{}}");
        unassigned(&source.replace(" const escaped = read;", ""));
        let diagnostics = check(&source).expect_err(&source);
        assert!(
            diagnostics.iter().any(|d| d.code == RuleCode::S009
                && d.message.contains(&format!("`{name}`, which the function assigns at line {line}"))),
            "{source}: {diagnostics:?}"
        );
        let control = body
            .replace("n = 4;", "")
            .replace("n = 3;", "")
            .replace("{ n = x; }", "{ print(`${x}`); }")
            .replace("k = 4;", "print(`${k}`);");
        unassigned(&format!(
            "function f(k: i32): i32 {{\nlet n: i32 = 1;\n{control}\n}}\nexport function main(): void {{}}"
        ));
    }
}

// Cost (debug): 3 checker calls; no native build.
#[test]
fn a_let_with_no_initializer_is_not_unassigned() {
    assigned(
        "function f(): i32 {\nlet x: i32;\nx = 4;\nconst read = (): i32 => x; const escaped = read;\nx = 5;\nreturn read();\n}\nexport function main(): void {}",
        "x",
        5,
    );
    // compiler.md §376 rules 6 and 11: an assignment on each path before
    // the lambda gives the capture by value a value.
    unassigned("function f(): i32 {\nlet x: i32;\nx = 4;\nconst read = (): i32 => x; const escaped = read;\nreturn read();\n}\nexport function main(): void {}");
    unassigned("function f(): i32 {\nlet x: i32 = 4;\nconst read = (): i32 => x; const escaped = read;\nreturn read();\n}\nexport function main(): void {}");
}

// Cost (debug): 4 checker calls; no native build.
#[test]
fn the_fact_is_by_binding_in_each_direction() {
    // The hidden binding is assigned; the binding that hides it is not.
    let hidden = "function f(): i32 {\nlet n: i32 = 1;\nn = 2;\n{\nlet n: i32 = 30;\nconst read = (): i32 => n; const escaped = read;\nreturn read();\n}\n}\nexport function main(): void {}";
    unassigned(hidden);
    // The binding that hides is assigned; the hidden binding is not.
    let hiding = "function f(): i32 {\nlet n: i32 = 1;\n{\nlet n: i32 = 30;\nn += 1;\nprint(`${n}`);\n}\nconst read = (): i32 => n; const escaped = read;\nreturn read();\n}\nexport function main(): void {}";
    unassigned(hiding);
    // Controls: the assignment names the captured binding, after the
    // lambda (compiler.md §376 rule 8).
    assigned(
        &hidden.replace("return read();", "n = 31;\nreturn read();"),
        "n",
        7,
    );
    assigned(
        &hiding.replace("return read();", "n = 5;\nreturn read();"),
        "n",
        9,
    );
}

// Cost (debug): 6 checker calls; no native build.
#[test]
fn a_for_of_binding_and_a_catch_binding_follow_rule_one() {
    let for_of = "function f(xs: i32[]): i32 {\nlet t: i32 = 0;\nfor (let x of xs) {\nconst read = (): i32 => x; const escaped = read;\nt += read();\n}\nreturn t;\n}\nexport function main(): void {}";
    unassigned(for_of);
    assigned(
        &for_of.replace("t += read();", "t += read();\nx = 0;"),
        "x",
        6,
    );
    // The counter of a `for` statement is declared in the loop, so its
    // update cannot run after a lambda of the body (compiler.md §376 rule
    // 3). An assignment in the body after the lambda can.
    let counter = "function f(): i32 {\nlet t: i32 = 0;\nfor (let i: i32 = 0; i < 3; i++) {\nconst read = (): i32 => i; const escaped = read;\nt += read();\n}\nreturn t;\n}\nexport function main(): void {}";
    unassigned(counter);
    assigned(
        &counter.replace("t += read();", "t += read();\ni += 0;"),
        "i",
        6,
    );
    // A catch binding has no assignment form: an assignment is S100.
    let catch = "function f(): string {\ntry { throw new Error(\"a\"); } catch (e) {\nif (e instanceof Error) {\nconst read = (): string => e.message; const escaped = read;\nreturn read();\n}\n}\nreturn \"\";\n}\nexport function main(): void {}";
    unassigned(catch);
    let errors = check(&catch.replace(
        "if (e instanceof",
        "e = new Error(\"b\");\nif (e instanceof",
    ))
    .unwrap_err();
    assert!(
        errors
            .iter()
            .any(|d| d.code == RuleCode::S100 && d.message.contains("`e`")),
        "{errors:?}"
    );
}

// compiler.md §376 rules 6 and 8: an assignment before the lambda cannot
// run after it; an assignment after a leaving lambda is S009. Two assignments
// after the lambda in each order give the same diagnostic, with the line
// of the first.
// Cost (debug): 6 checker calls; no native build.
#[test]
fn the_diagnostic_depends_on_the_order_of_the_write_and_the_lambda() {
    for capture in [
        "const read = (): i32 => n; const escaped = read;",
        "const read = async (): Promise<i32> => n; const escaped = read;",
    ] {
        unassigned(&format!(
            "function f(n: i32): void {{\nn = 2;\n{capture}\n}}\nexport function main(): void {{}}"
        ));
        let first = assigned(
            &format!("function f(n: i32): void {{\n{capture}\nn = 2;\nn += 1;\n}}\nexport function main(): void {{}}"),
            "n",
            3,
        );
        let second = assigned(
            &format!("function f(n: i32): void {{\n{capture}\nn += 1;\nn = 2;\n}}\nexport function main(): void {{}}"),
            "n",
            3,
        );
        assert_eq!(first.code, second.code);
        assert_eq!(first.divergence, second.divergence);
        assert_eq!(first.message, second.message);
    }
}

/// The environment kind of each capturing lambda of an accepted source.
fn owned_environments(source: &str) -> Vec<bool> {
    fn visit(child: hir::HirChild<'_>, out: &mut Vec<bool>) {
        if let hir::HirChild::Expr(expression) = &child {
            if let hir::ExprKind::Lambda {
                captures,
                owns_environment,
                ..
            } = &expression.kind
            {
                if !captures.is_empty() {
                    out.push(*owns_environment);
                }
            }
        }
        let children = match child {
            hir::HirChild::Expr(expression) => expression.children(),
            hir::HirChild::Stmt(statement) => statement.children(),
        };
        for child in children {
            visit(child, out);
        }
    }
    let module = check_program(&[SourceFile::new("capture.ts", source)])
        .unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
    let mut out = Vec::new();
    for owner in module.expression_owners() {
        match owner {
            hir::ExpressionOwner::Body { statements, .. } => {
                for statement in statements {
                    visit(hir::HirChild::Stmt(statement), &mut out);
                }
            }
            hir::ExpressionOwner::Expr(expression) => {
                visit(hir::HirChild::Expr(expression), &mut out)
            }
        }
    }
    out
}

/// The diagnostics of a source with a `const` binding and with a parameter
/// in its place are the same, with the same code and site.
fn same_as_const(constant: &str, parameter: &str) {
    let first = check(constant).expect_err(constant);
    let second = check(parameter).expect_err(parameter);
    let shape = |d: &[Diagnostic]| {
        d.iter()
            .map(|d| (d.code, d.divergence, d.message.clone(), d.pos.line))
            .collect::<Vec<_>>()
    };
    assert_eq!(shape(&first), shape(&second), "{constant}\n{parameter}");
}

// Cost (debug): 6 checker calls; no native build.
#[test]
fn each_rule_of_a_const_capture_applies_to_a_parameter() {
    // compiler.md §175 and §274: a lambda that leaves its function owns the
    // environment of a counted capture.
    let counted = |declaration: &str, parameter: &str| {
        format!("async function work(): Promise<i32> {{ return 7; }}\nfunction f({parameter}): () => Promise<i32> {{\n{declaration}\nreturn (): Promise<i32> => h;\n}}\nexport function main(): void {{}}")
    };
    assert_eq!(
        owned_environments(&counted("const h: Promise<i32> = work();", "")),
        [true]
    );
    assert_eq!(owned_environments(&counted("", "h: Promise<i32>")), [true]);
    // The same lambda in a block that a local outside the block receives.
    same_as_const(
        "async function work(): Promise<i32> { return 7; }\nfunction f(): void {\nlet g: () => Promise<i32> = (): Promise<i32> => work();\n{\nconst h: Promise<i32> = work();\ng = (): Promise<i32> => h;\n}\n}\nexport function main(): void {}",
        "async function work(): Promise<i32> { return 7; }\nfunction f(): void {\nlet g: () => Promise<i32> = (): Promise<i32> => work();\n{\nlet h: Promise<i32> = work();\ng = (): Promise<i32> => h;\n}\n}\nexport function main(): void {}",
    );
    // compiler.md §362 rule 5: a worker entry arrow captures nothing.
    let worker = |declaration: &str, parameter: &str| {
        format!(
            "class M {{ value: i32 = 0; }}\nfunction f({parameter}): void {{\n{declaration}\nconst w: Worker<M, M> = Worker.spawn((inbox: Inbox<M>, outbox: Outbox<M>): void => {{ const m: M | null = inbox.wait(); if (m !== null) {{ m.value += k; outbox.post(m); }} }});\nw.close();\nw.join();\n}}\nexport function main(): void {{}}"
        )
    };
    same_as_const(&worker("const k: i32 = 1;", ""), &worker("", "k: i32"));
    same_as_const(
        &worker("const k: i32 = 1;", ""),
        &worker("let k: i32 = 1;", ""),
    );
}

// Cost (debug): 2 checker calls with the interop mirror; no native build.
#[test]
fn a_c_callback_rejects_a_captured_parameter_as_a_captured_const() {
    let source = |declaration: &str, parameter: &str| {
        format!("function install(cb: SubLogCallback): void {{ new SubCallbackInfo(cb, null, null); }} function f({parameter}): void {{ {declaration} install((message, userdata, userparam): void => {{ print(`${{value}}`); }}); }} export function main(): void {{}}")
    };
    let run = |source: String| {
        check_program(&[
            interop::mirror("interop.generated.d.ts", SourceFile::ambient),
            SourceFile::new("capture.ts", source),
        ])
        .expect_err("a C callback parameter cannot receive a capture")
        .into_iter()
        .map(|d| (d.code, d.message))
        .collect::<Vec<_>>()
    };
    let constant = run(source("const value: i32 = 7;", ""));
    assert!(constant
        .iter()
        .any(|(code, message)| *code == RuleCode::S100 && message.contains("SubLogCallback")));
    assert_eq!(constant, run(source("", "value: i32")));
}

// Cost (debug): 9 checker calls; no native build.
#[test]
fn a_lambda_that_a_default_returns_owns_its_environment() {
    let named = "function named(): i32 { return 0; }";
    for (form, owned) in [
        ("function f(k: i32, g: () => i32 = (): i32 => k): i32 { return g(); }", vec![true]),
        ("class C { m(k: i32, g: () => i32 = (): i32 => k): i32 { return g(); } }", vec![true]),
        ("class C { v: i32 = 0; constructor(k: i32, g: () => i32 = (): i32 => k) { this.v = g(); } }", vec![true]),
        ("async function f(k: i32, g: () => i32 = (): i32 => k): Promise<i32> { return g(); }", vec![true]),
        ("function* f(k: i32, g: () => i32 = (): i32 => k): Generator<i32> { yield g(); }", vec![true]),
        ("function f(c: boolean, k: i32, g: () => i32 = c ? (): i32 => k : named): i32 { return g(); }", vec![true]),
        ("function f(k: i32, g: () => i32 = ((): i32 => k)): i32 { return g(); }", vec![true]),
        // The default calls the lambda; only its result leaves the default.
        ("function f(k: i32, v: i32 = ((): i32 => k * 2)()): i32 { return v; }", vec![false]),
        // An inner lambda's default captures a parameter of the method: the
        // inner lambda keeps its stack environment, and the default owns one.
        ("class C { m(k: i32): i32 { const g = (x: () => i32 = (): i32 => k): i32 => x(); return g(); } }", vec![false, true]),
    ] {
        let source = format!("{named}\n{form}\nexport function main(): void {{}}");
        assert_eq!(owned_environments(&source), owned, "{form}");
    }
}

// Cost (debug): 2 checker calls; no native build.
#[test]
fn a_default_that_names_a_parameter_is_not_an_escape() {
    // compiler.md §118 rule 4a: the argument lambda keeps its stack environment.
    let alias = "function twice(cb: () => i32, again: () => i32 = cb): i32 { return cb() + again(); }\nexport function main(): void { const x: i32 = 3; print(`${twice((): i32 => x)}`); }";
    assert_eq!(owned_environments(alias), [false]);
    // Control: a returned lambda with the same capture owns its environment.
    let returned = "function keep(cb: () => i32): () => i32 { return cb; }\nexport function main(): void { const x: i32 = 3; print(`${keep((): i32 => x)()}`); }";
    assert_eq!(owned_environments(returned), [true]);
}
