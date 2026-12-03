//! Test file cost (debug): 139 checker calls, measured 0.52 s; no native build.
//! A lambda that stays in its function captures an assigned binding by
//! reference (compiler.md §374 rules 1 to 10a and 14 to 18). Each case
//! has a control of the same shape that gives the other result.
//!
//! Cost (debug): about 130 checker calls in the test process, measured
//! 0.08 s; no native build.

use subscript_compiler::{check_program, divergence::Divergence, Diagnostic, RuleCode, SourceFile};

const PRELUDE: &str = "class A { x: i32 = 1; }\n\
class N { next: N | null = null; v: i32 = 0; }\n\
function mk(): A | null { return new A(); }\n\
function run(f: () => void): void { f(); }\n\
class Bag { forEach(f: (x: i32) => void): void { f(1); } }\n\
async function job(): Promise<i32> { return 1; }\n\
function* gen(): Generator<i32> { yield 1; }\n";

fn check(source: &str) -> Result<(), Vec<Diagnostic>> {
    check_program(&[SourceFile::new("staying.ts", source)]).map(|_| ())
}

/// The program with `body` as the body of an async `main`.
fn program(body: &str) -> String {
    format!("{PRELUDE}export async function main(): Promise<void> {{\nconst xs: i32[] = [1, 2];\n{body}\n}}\n")
}

fn codes(body: &str) -> Vec<RuleCode> {
    match check(&program(body)) {
        Ok(()) => Vec::new(),
        Err(diagnostics) => diagnostics.iter().map(|d| d.code).collect(),
    }
}

fn messages(body: &str) -> Vec<String> {
    match check(&program(body)) {
        Ok(()) => Vec::new(),
        Err(diagnostics) => diagnostics.iter().map(|d| d.message.clone()).collect(),
    }
}

fn accepted(body: &str) {
    let source = program(body);
    check(&source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
}

fn rejected(body: &str, code: RuleCode) {
    let found = codes(body);
    assert!(
        !found.is_empty() && found.iter().all(|found| *found == code),
        "{}: {found:?}",
        program(body)
    );
}

// Rule 1: each staying position is accepted, and the same lambda in a
// `const` with a value use is S009. Each other position is S009, and its
// control is the same lambda with a local of its own.
// Cost (debug): 31 checker calls; no native build.
#[test]
fn rule_1_each_position() {
    // (setup, the call with the lambda at `ARG` or `(CALLEE)`, the lambda)
    let staying = [
        ("", "xs.forEach(ARG);", "(x: i32): void => { acc += x; }"),
        ("", "(CALLEE)();", "(): void => { acc += 1; }"),
        (
            "",
            "const r: i32 = (CALLEE)();\nprint(`${r}`);",
            "(): i32 => { acc += 1; return acc; }",
        ),
        (
            "const m = new Map<i32, i32>();\nm.set(1, 2);\n",
            "m.forEach(ARG);",
            "(v: i32, k: i32): void => { acc += v + k; }",
        ),
        (
            "const s = new Set<i32>();\ns.add(3);\n",
            "s.forEach(ARG);",
            "(v: i32): void => { acc += v; }",
        ),
        (
            "const f: FixedArray<i32, 2> = [1, 2];\n",
            "f.forEach(ARG);",
            "(x: i32): void => { acc += x; }",
        ),
        (
            "",
            "const r: i32 = xs.reduce((a: i32, x: i32): i32 => a + x, (CALLEE)());\nprint(`${r}`);",
            "(): i32 => { acc += 1; return 0; }",
        ),
    ];
    for (setup, call, lambda) in staying {
        let body = |call: &str| format!("let acc: i32 = 0;\n{setup}{call}\nprint(`${{acc}}`);");
        accepted(&body(
            &call.replace("CALLEE", lambda).replace("ARG", lambda),
        ));
        // Control: the same lambda with a value use (compiler.md §387 rule 2).
        let leaving = format!(
            "const g = {lambda}; const escaped = g;\n{}",
            call.replace("(CALLEE)", "g").replace("ARG", "g")
        );
        if call.contains("CALLEE") {
            accepted(&body(&leaving.replace(" const escaped = g;", "")));
        }
        rejected(&body(&leaving), RuleCode::S009);
    }
    for leaving in [
        // A lambda in parentheses.
        "xs.forEach(((x: i32): void => { ACC += x; }));",
        // A lambda in a `const`.
        "const g = (x: i32): void => { ACC += x; }; const escaped = g;\ng(1);",
        // An argument of a user function.
        "run((): void => { ACC += 1; });",
        // An argument of a user method with the name `forEach`.
        "new Bag().forEach((x: i32): void => { ACC += x; });",
        // An async arrow.
        "await (async (): Promise<void> => { ACC += 1; })();",
        // A `then` callback.
        "await job().then((v: i32): i32 => { ACC += v; return v; });",
    ] {
        let body = format!(
            "let acc: i32 = 0;\n{}\nprint(`${{acc}}`);",
            leaving.replace("ACC", "acc")
        );
        rejected(&body, RuleCode::S009);
        // Control: the lambda assigns a local of its own.
        let control = format!(
            "let acc: i32 = 0;\nacc = 2;\n{}\nprint(`${{acc}}`);",
            leaving.replace("ACC += ", "let own: i32 = 0; own += ")
        );
        accepted(&control);
    }
    // A lambda that the function returns is S009 if an assignment can run
    // after it (compiler.md §376 rule 8).
    let returned = "function make(): () => i32 {\nlet n: i32 = 0;\nconst g = (): i32 => n;\nn = 3;\nreturn g;\n}\nexport function main(): void { print(`${make()()}`); }";
    let found = check(&format!("{PRELUDE}{returned}")).expect_err("S009");
    assert!(found.iter().all(|d| d.code == RuleCode::S009), "{found:?}");
    // Control: with no assignment, the lambda captures by value.
    check(&format!("{PRELUDE}{}", returned.replace("n = 3;\n", ""))).expect("by value");
    // Control: with the assignment before the lambda, the lambda captures
    // by value (compiler.md §376 rule 6).
    let before = "function make(): () => i32 {\nlet n: i32 = 0;\nn = 3;\nreturn (): i32 => n;\n}\nexport function main(): void { print(`${make()()}`); }";
    check(&format!("{PRELUDE}{before}")).expect("by value");
}

// Rule 1: the S009 message of a binding with an assignment names the three
// accepted forms (rule 11); the async arrow keeps its own alternatives.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_11_the_message_names_the_accepted_forms() {
    let found = messages(
        "let acc: i32 = 0;\nconst g = (): void => { acc += 1; }; const escaped = g;\ng();",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("which the function assigns at line")
            && found[0].contains("callback of a built-in such as `forEach`")
            && found[0].contains("copy `acc` into a `const`")
            && found[0].contains("class field"),
        "{found:?}"
    );
    let found = messages("let acc: i32 = 0;\nawait (async (): Promise<void> => { acc += 1; })();");
    assert!(
        found
            .iter()
            .any(|m| m.starts_with("async arrow captures `acc`")),
        "{found:?}"
    );
}

// Rule 4: a capture by reference crosses only staying lambdas.
// Cost (debug): 4 checker calls; no native build.
#[test]
fn rule_4_a_leaving_lambda_and_a_staying_lambda_nested() {
    // A leaving lambda in a staying lambda.
    rejected(
        "let acc: i32 = 0;\nxs.forEach((x: i32): void => { const f = (): void => { acc += x; }; const escaped = f; f(); });",
        RuleCode::S009,
    );
    // Control: a staying lambda in a staying lambda.
    accepted(
        "let acc: i32 = 0;\nxs.forEach((x: i32): void => { [1].forEach((y: i32): void => { acc += x * y; }); });\nprint(`${acc}`);",
    );
    // A staying lambda in a leaving lambda, with the binding outside both.
    rejected(
        "let acc: i32 = 0;\nconst f = (): void => { xs.forEach((x: i32): void => { acc += x; }); }; const escaped = f;\nf();",
        RuleCode::S009,
    );
    // Control: the binding is a local of the leaving lambda.
    accepted(
        "const f = (): i32 => { let inner: i32 = 0; xs.forEach((x: i32): void => { inner += x; }); return inner; };\nprint(`${f()}`);",
    );
}

// Rule 6: an assignment in a staying lambda is an assignment for each
// other lambda. In a staying lambda before the other lambda, the
// assignment cannot run after it (compiler.md §376 rule 4).
// Cost (debug): 4 checker calls; no native build.
#[test]
fn rule_6_an_assignment_in_a_staying_lambda_in_each_order() {
    for (body, assigned) in [
        ("let n: i32 = 0;\nconst g = (): i32 => n; const escaped = g;\nxs.forEach((x: i32): void => { STORE });\nprint(`${g()}`);", false),
        ("let n: i32 = 0;\nxs.forEach((x: i32): void => { STORE });\nconst g = (): i32 => n;\nprint(`${g()}`);", true),
    ] {
        let store = body.replace("STORE", "n = x;");
        if assigned {
            accepted(&store);
        } else {
            accepted(&store.replace(" const escaped = g;", ""));
            rejected(&store, RuleCode::S009);
        }
        // Control: the staying lambda only reads.
        accepted(&body.replace("STORE", "print(`${n + x}`);"));
    }
}

// Rule 8: the narrowing rows. Each rejected row has a control of the same
// shape with a null test where the read is.
// Cost (debug): 17 checker calls; no native build.
#[test]
fn rule_8_narrowing_of_a_binding_captured_by_reference() {
    let rows = [
        // A store of null in the callback, then a read after the call.
        "let a: A | null = new A();\nxs.forEach((v: i32): void => { a = null; });\nREAD",
        // A fact before the callback and a read in it.
        "let a: A | null = new A();\nif (a !== null) {\nxs.forEach((v: i32): void => { READ a = mk(); });\n}",
        // A test, a store, and a read in the callback.
        "let a: A | null = new A();\nxs.forEach((v: i32): void => { if (a !== null) { a = mk(); READ } });",
        // A loop head.
        "let a: A | null = new A();\nfor (const k of [1, 2]) {\nREAD\nxs.forEach((v: i32): void => { a = null; });\n}",
        // An immediate call.
        "let a: A | null = new A();\n((): void => { a = null; })();\nREAD",
        // A string.
        "let s: string | null = \"x\";\nxs.forEach((v: i32): void => { s = null; });\nprint(`${s.length}`);",
    ];
    for row in rows {
        let read = row.replace("READ", "print(`${a.x}`);");
        rejected(&read, RuleCode::S011);
        let control = row
            .replace("READ", "if (a !== null) { print(`${a.x}`); }")
            .replace(
                "print(`${s.length}`);",
                "if (s !== null) { print(`${s.length}`); }",
            );
        if row.contains("((): void =>") {
            // compiler.md §386 rule 1; tsc 5.9.2 gives TS2339 for the plain null store.
            rejected(&control, RuleCode::S011);
            accepted(&control.replace("a = null;", "a = null as A | null;"));
        } else {
            accepted(&control);
        }
    }
    // A field path: a store to the binding ends the fact of `a.next`.
    let path = "let a: N = new N();\na.next = new N();\nif (a.next !== null) {\nxs.forEach((x: i32): void => { STORE });\nprint(`${a.next.v}`);\n}";
    rejected(&path.replace("STORE", "a = new N();"), RuleCode::S011);
    // Control: the read is before the callback.
    accepted(
        "let a: N = new N();\na.next = new N();\nif (a.next !== null) {\nprint(`${a.next.v}`);\nxs.forEach((x: i32): void => { a = new N(); });\n}",
    );
    // The accepted row: a test, then a store, in the callback.
    accepted(
        "let a: A | null = new A();\nxs.forEach((v: i32): void => { if (a !== null) { print(`${a.x}`); } a = mk(); });",
    );
    // Control: the read after the store in the callback is S011.
    rejected(
        "let a: A | null = new A();\nxs.forEach((v: i32): void => { a = mk(); print(`${a.x}`); });",
        RuleCode::S011,
    );
}

// Rule 9: definite assignment of a `let` with no initializer.
// Cost (debug): 12 checker calls; no native build.
#[test]
fn rule_9_definite_assignment_through_a_callback() {
    // A read in the callback before a store in the function.
    rejected(
        "let x: i32;\nxs.forEach((v: i32): void => { print(`${x}`); });\nx = 1;",
        RuleCode::S100,
    );
    // Control: the store is before the callback.
    accepted("let x: i32;\nx = 1;\nxs.forEach((v: i32): void => { print(`${x}`); x = v; });\nprint(`${x}`);");
    // A store then a read in the callback is accepted.
    accepted("let x: i32;\nxs.forEach((v: i32): void => { x = v; print(`${x}`); });");
    // Control: a read then a store in the callback.
    rejected(
        "let x: i32;\nxs.forEach((v: i32): void => { print(`${x}`); x = v; });",
        RuleCode::S100,
    );
    // A store in the callback does not reach the read after the call.
    rejected(
        "let x: i32;\nxs.forEach((v: i32): void => { x = v; });\nprint(`${x}`);",
        RuleCode::S100,
    );
    // Control: a store after the call.
    accepted("let x: i32;\nxs.forEach((v: i32): void => { x = v; });\nx = 0;\nprint(`${x}`);");
    // A `const` assignment in a callback is rejected.
    assert!(!codes("const c: i32 = 1;\nxs.forEach((v: i32): void => { c = v; });").is_empty());
    // Control: a `let`.
    accepted("let c: i32 = 1;\nxs.forEach((v: i32): void => { c = v; });\nprint(`${c}`);");
    // A `break` in a callback is rejected.
    assert!(!codes(
        "let n: i32 = 0;\nfor (const k of [1, 2]) {\nxs.forEach((v: i32): void => { n += v + k; break; });\n}"
    )
    .is_empty());
    // Control: the `break` is in the loop.
    accepted("let n: i32 = 0;\nfor (const k of [1, 2]) {\nxs.forEach((v: i32): void => { n += v + k; });\nbreak;\n}\nprint(`${n}`);");
    // A `return` of a value in a `void` callback is rejected.
    assert!(
        !codes("let n: i32 = 0;\nxs.forEach((v: i32): void => { n += v; return v; });").is_empty()
    );
    // Control: a `return` with no value.
    accepted("let n: i32 = 0;\nxs.forEach((v: i32): void => { n += v; return; });\nprint(`${n}`);");
}

// Rule 10: a `for…of` variable and a binding of a counted type are not
// captured by reference.
// Cost (debug): 18 checker calls; no native build.
#[test]
fn rule_10_bindings_that_are_not_captured_by_reference() {
    for store in ["k += x;", "k++;", "k = k + x;", "k = x;"] {
        let body = format!(
            "for (let k of [1, 2]) {{\nxs.forEach((x: i32): void => {{ {store} }});\nprint(`${{k}}`);\n}}"
        );
        let found = messages(&body);
        assert!(
            !found.is_empty()
                && found
                    .iter()
                    .all(|message| message.contains("the variable of a `for…of`")),
            "{body}: {found:?}"
        );
        rejected(&body, RuleCode::S009);
        // Control: a `let` declared before the loop.
        accepted(&format!(
            "let k: i32 = 0;\nfor (const j of [1, 2]) {{\nxs.forEach((x: i32): void => {{ {store} }});\nprint(`${{k + j}}`);\n}}"
        ));
    }
    // A read of a `for…of` variable that the function assigns.
    rejected(
        "let s: i32 = 0;\nfor (let k of [1, 2]) {\nk = k + 1;\nxs.forEach((x: i32): void => { s += k; });\n}",
        RuleCode::S009,
    );
    // Control: the `for…of` variable has no assignment, so it is captured
    // by value.
    accepted("let s: i32 = 0;\nfor (let k of [1, 2]) {\nxs.forEach((x: i32): void => { s += k; });\n}\nprint(`${s}`);");
    // The counter of a `for` is not a `for…of` variable.
    accepted("for (let i: i32 = 0; i < 3; i++) {\nxs.forEach((x: i32): void => { i += x; });\nprint(`${i}`);\n}");
    // Counted types: a handle, an array of handles, a generator.
    for (declaration, store, read) in [
        (
            "let h: Promise<i32> = job();",
            "h = job();",
            "print(`${await h}`);",
        ),
        (
            "let hs: Promise<i32>[] = [job()];",
            "hs = [job()];",
            "print(`${(await Promise.all(hs)).length}`);",
        ),
        (
            "let g: Generator<i32> = gen();",
            "g = gen();",
            "print(`${g.next().value}`);",
        ),
    ] {
        let body = format!("{declaration}\nxs.forEach((x: i32): void => {{ {store} }});\n{read}");
        let found = messages(&body);
        assert!(
            found.iter().any(|m| m.contains("counted type")),
            "{body}: {found:?}"
        );
        assert!(codes(&body).contains(&RuleCode::S009), "{body}");
        // Control: the callback reads a `const`, captured by value.
        let control = format!(
            "{}\nxs.forEach((x: i32): void => {{ print(`${{x}}`); }});\n{read}",
            declaration.replacen("let", "const", 1)
        );
        accepted(&control);
    }
}

/// The outcome of a row of rules 16 and 17.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// Accepted here and by `tsc`.
    Accepted,
    /// Rejected here, with the class of a form that `tsc` rejects at the
    /// use that `tsc` rejects. A read before that use that `tsc` accepts
    /// has the other class: in `r06-copy` the copy and the test of the copy
    /// (compiler.md §378 rule 2).
    TscRejectsClass,
    /// Rejected here, with the class of a form that `tsc` accepts.
    TscAcceptsClass,
}

/// The rows of rules 16 and 17, each measured with `tsc` 5.9.2: (name,
/// the function, the outcome here).
const NULL_FACT_ROWS: &[(&str, &str, Outcome)] = &[
    ("e01-for-of-search", "function f(xs: A[]): i32 { let best: A | null = null; for (const x of xs) { if (best === null || x.x > best.x) { best = x; } } if (best !== null) { return use(best); } return 0; }", Outcome::Accepted),
    ("e02-if-store", "function f(c: boolean): i32 { let a: A | null = null; if (c) { a = new A(); } if (a !== null) { return use(a); } return 0; }", Outcome::Accepted),
    ("e03-list-walk", "function f(head: A): i32 { let n: A | null = head; let t: i32 = 0; while (n !== null) { t += n.x; n = n.next; } return t; }", Outcome::Accepted),
    ("e04-try", "function f(): i32 { let a: A | null = null; try { a = mk(); } catch (e) { } if (a !== null) { return a.x; } return 0; }", Outcome::Accepted),
    ("e05-list-null-start", "function f(xs: A[]): i32 { let last: A | null = null; for (const x of xs) { x.next = last; last = x; } let t: i32 = 0; let n: A | null = last; while (n !== null) { t += n.x; n = n.next; } return t; }", Outcome::Accepted),
    ("r01-member", "function f(xs: i32[]): i32 { let a: A | null = null; xs.forEach((v: i32): void => { a = new A(); }); if (a !== null) { return a.x; } return 0; }", Outcome::TscRejectsClass),
    ("r02-method", "function f(xs: i32[]): i32 { let a: A | null = null; xs.forEach((v: i32): void => { a = new A(); }); if (a !== null) { return a.m(); } return 0; }", Outcome::TscRejectsClass),
    ("r03-call", "function f(xs: i32[]): i32 { let g: (() => i32) | null = null; xs.forEach((v: i32): void => { g = (): i32 => 5; }); if (g !== null) { return g(); } return 0; }", Outcome::TscRejectsClass),
    ("r04-for-of", "function f(xs: i32[]): i32 { let b: i32[] | null = null; xs.forEach((v: i32): void => { b = [v]; }); let t: i32 = 0; if (b !== null) { for (const q of b) { t += q; } } return t; }", Outcome::TscRejectsClass),
    ("r05-index-store", "function f(xs: i32[]): void { let b: i32[] | null = null; xs.forEach((v: i32): void => { b = [v]; }); if (b !== null) { b[0] = 3; } }", Outcome::TscRejectsClass),
    ("r06-copy", "function f(xs: i32[]): i32 { let a: A | null = null; xs.forEach((v: i32): void => { a = new A(); }); if (a !== null) { const b: A | null = a; if (b !== null) { return b.x; } } return 0; }", Outcome::TscRejectsClass),
    ("r07-return", "function f(xs: i32[]): A | null { let a: A | null = null; xs.forEach((v: i32): void => { a = new A(); }); if (a !== null) { return a; } return null; }", Outcome::Accepted),
    ("r08-argument", "function f(xs: i32[]): i32 { let a: A | null = null; xs.forEach((v: i32): void => { a = new A(); }); if (a !== null) { return use(a); } return 0; }", Outcome::Accepted),
    ("r09-index-read", "function f(xs: i32[]): i32 { let b: i32[] | null = null; xs.forEach((v: i32): void => { b = [v]; }); if (b !== null) { return b[0]; } return 0; }", Outcome::TscAcceptsClass),
    ("r10-spread", "function f(xs: i32[]): i32 { let b: i32[] | null = null; xs.forEach((v: i32): void => { b = [v]; }); if (b !== null) { const c: i32[] = [...b]; return c.length; } return 0; }", Outcome::TscAcceptsClass),
    ("r11-compare", "function f(xs: i32[], o: A): boolean { let a: A | null = null; xs.forEach((v: i32): void => { a = new A(); }); if (a !== null) { return a === o; } return false; }", Outcome::Accepted),
    ("r12-optional", "function f(xs: i32[]): i32 { let a: A | null = null; xs.forEach((v: i32): void => { a = new A(); }); return a?.x ?? 0; }", Outcome::TscRejectsClass),
    ("r13-field-write", "function f(xs: i32[]): void { let a: A | null = null; xs.forEach((v: i32): void => { a = new A(); }); if (a !== null) { a.x = 3; } }", Outcome::TscRejectsClass),
    ("r14-at-once", "function f(): i32 { let a: A | null = null; ((): void => { a = new A(); })(); if (a !== null) { return a.x; } return 0; }", Outcome::Accepted),
    ("r15-no-callback", "function f(): i32 { let a: A | null = null; if (a !== null) { return a.x; } return 0; }", Outcome::TscRejectsClass),
    ("r16-length", "function f(xs: i32[]): i32 { let s: string | null = null; xs.forEach((v: i32): void => { s = \"x\"; }); if (s !== null) { return s.length; } return 0; }", Outcome::TscRejectsClass),
    ("n04-if-one-path", "function f(c: boolean): i32 { let a: A | null = null; if (c) { a = new A(); } if (a !== null) { return a.x; } return 0; }", Outcome::Accepted),
    ("n05-loop-store", "function f(xs: i32[]): i32 { let a: A | null = null; for (const x of xs) { if (a !== null) { return a.x; } a = new A(); } return 0; }", Outcome::Accepted),
    ("n17-assign-then-member", "function f(xs: i32[]): i32 { let a: A | null = null; a = new A(); return a.x; }", Outcome::Accepted),
    ("n20-switch", "function f(xs: i32[], k: i32): i32 { let a: A | null = null; switch (k) { case 1: a = new A(); break; default: break; } if (a !== null) { return a.x; } return 0; }", Outcome::Accepted),
    ("n21-try", "function f(xs: i32[]): i32 { let a: A | null = null; try { a = new A(); } finally { } if (a !== null) { return a.x; } return 0; }", Outcome::Accepted),
    ("n12-null-as", "function f(xs: i32[]): i32 { let a = null as A | null; xs.forEach((v: i32): void => { a = new A(); }); if (a !== null) { return a.x; } return 0; }", Outcome::Accepted),
    ("n13-null-as-annotated", "function f(xs: i32[]): i32 { let a: A | null = null as A | null; xs.forEach((v: i32): void => { a = new A(); }); if (a !== null) { return a.x; } return 0; }", Outcome::Accepted),
    ("n14-assign-null-as", "function f(xs: i32[]): i32 { let a: A | null = new A(); a = null as A | null; xs.forEach((v: i32): void => { a = new A(); }); if (a !== null) { return a.x; } return 0; }", Outcome::Accepted),
    ("n22-while-cond", "function f(xs: i32[]): i32 { let a: A | null = null; let i: i32 = 0; while (i < 2) { i++; if (a !== null) { return a.x; } } return 0; }", Outcome::TscRejectsClass),
];

fn null_fact_diagnostics(function: &str) -> Vec<Diagnostic> {
    let source = format!(
        "class A {{ x: i32 = 1; m(): i32 {{ return 2; }} next: A | null = null; }}\nfunction use(a: A): i32 {{ return a.x; }}\nfunction mk(): A | null {{ return new A(); }}\n{function}\nexport function main(): void {{}}\n"
    );
    check_program(&[SourceFile::new("null_fact.ts", source.as_str())])
        .err()
        .unwrap_or_default()
}

// Rules 16 and 17: each row follows `tsc` 5.9.2. A rejected row has the
// rule 17 message, and the class of its site states the result of `tsc`;
// each accepted row is the control of the same shape.
// Cost (debug): 30 checker calls; no native build.
#[test]
fn rules_16_and_17_follow_tsc_for_each_null_fact_row() {
    for (name, function, outcome) in NULL_FACT_ROWS {
        let found = null_fact_diagnostics(function);
        match outcome {
            Outcome::Accepted => assert!(found.is_empty(), "{name}: {found:?}"),
            Outcome::TscRejectsClass | Outcome::TscAcceptsClass => {
                let accepts_class = Some(Divergence::NullFactRead);
                let class_holds = match outcome {
                    Outcome::TscRejectsClass => found.iter().any(|d| d.divergence.is_none()),
                    _ => !found.is_empty() && found.iter().all(|d| d.divergence == accepts_class),
                };
                assert!(
                    class_holds
                        && found.iter().all(|d| d.code == RuleCode::S011
                            && d.message.contains("TypeScript keeps the null fact")
                            && d.message.contains("null as T | null")
                            && (d.divergence.is_none() || d.divergence == accepts_class)),
                    "{name}: {found:?}"
                );
            }
        }
    }
}

// Rule 18: `null as T | null` for a type that is not a nullable reference
// is rejected; the control is the same form with a class.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_18_null_as_needs_a_nullable_reference_type() {
    let found =
        null_fact_diagnostics("function f(): i32 { const n = null as i32 | null; return 0; }");
    assert!(!found.is_empty(), "{found:?}");
    assert!(null_fact_diagnostics(
        "function f(): i32 { const n = null as A | null; return n === null ? 0 : 1; }"
    )
    .is_empty());
}

// Rule 10a: a compound assignment of a `for…of` variable has the site of a
// form that `tsc` rejects in each lambda position; a plain assignment is a
// mutable capture (control). No message names the callback form.
// Cost (debug): 4 checker calls; no native build.
#[test]
fn rule_10a_the_loop_variable_site_in_each_position() {
    for lambda in [
        "xs.forEach((x: i32): void => { STORE });",
        "const g = (x: i32): void => { STORE };\ng(1);",
    ] {
        for (store, tsc_rejects) in [("k += x;", true), ("k = x;", false)] {
            let body = format!(
                "for (let k of [1, 2]) {{\n{}\nprint(`${{k}}`);\n}}",
                lambda.replace("STORE", store)
            );
            let diagnostics = check(&program(&body)).expect_err("S009");
            assert!(
                diagnostics.iter().all(|d| d.code == RuleCode::S009
                    && d.message.contains("the variable of a `for…of`")
                    && !d.message.contains("forEach")
                    && (d.divergence.is_none() == tsc_rejects)),
                "{body}: {diagnostics:?}"
            );
        }
    }
}

// Rule 15: each of the three cases, with the class of the rejection table.
// Cost (debug): 6 checker calls; no native build.
#[test]
fn rule_15_the_class_of_each_diagnostic_follows_tsc() {
    // A read in the callback before the store in the function: `tsc`
    // accepts; the control (a read after the call) is TS2454.
    for (body, tsc_accepts) in [
        (
            "let x: i32;\nxs.forEach((v: i32): void => { print(`${x}`); });\nx = 1;",
            true,
        ),
        (
            "let x: i32;\nxs.forEach((v: i32): void => { x = v; });\nprint(`${x}`);",
            false,
        ),
        (
            "let x: i32;\n((): void => { x = 1; })();\nprint(`${x}`);",
            true,
        ),
        (
            "let x: i32;\n((): void => { print(`${x}`); })();\nx = 1;",
            false,
        ),
    ] {
        let diagnostics = check(&program(body)).expect_err("S100");
        assert_eq!(diagnostics.len(), 1, "{body}: {diagnostics:?}");
        assert_eq!(
            diagnostics[0].divergence,
            tsc_accepts.then_some(Divergence::LambdaDefiniteAssignment),
            "{body}"
        );
    }
    // A member read in the lambda: `tsc` keeps the fact of a lambda written
    // after the last assignment, and the lambda body keeps it too
    // (compiler.md §376 rule 9). The control assigns in the lambda: `tsc`
    // rejects it (TS18047).
    accepted("let a: A | null = mk();\na = mk();\nif (a !== null) {\nxs.forEach((v: i32): void => { print(`${a.x}`); });\n}");
    let body = "let a: A | null = new A();\nif (a !== null) {\nxs.forEach((v: i32): void => { print(`${a.x}`); a = mk(); });\n}";
    let diagnostics = check(&program(body)).expect_err("S011");
    assert_eq!(diagnostics.len(), 1, "{body}: {diagnostics:?}");
    assert_eq!(diagnostics[0].divergence, None, "{body}");
    // A capture that is S009 gives no second diagnostic for its store; the
    // initial handle that the program drops keeps its own S013.
    let body = "let last: Promise<i32> = job();\nxs.forEach((x: i32): void => { last = job(); });\nprint(`${await last}`);";
    let diagnostics = check(&program(body)).expect_err("S009");
    let store_line = diagnostics
        .iter()
        .find(|d| d.code == RuleCode::S009)
        .map(|d| d.pos.line)
        .expect("S009");
    assert!(
        !diagnostics
            .iter()
            .any(|d| d.code == RuleCode::S013 && d.pos.line == store_line),
        "{diagnostics:?}"
    );
}
