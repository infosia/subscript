//! Test file cost (debug): 104 checker calls, measured 0.54 s; no native build.
//! A lambda captures a binding that has no write after it (compiler.md
//! §376 rules 1 to 14). Each case has a control of the same shape that
//! gives the other result. A test that pins "accepted" reads the checker
//! result only; the three tiers are not in this file.
//!
//! Cost (debug): 104 checker calls in the test process, measured 0.10 s; no
//! native build.

use subscript_compiler::{check_program, divergence::Divergence, Diagnostic, RuleCode, SourceFile};

const PRELUDE: &str = "class A { x: i32 = 1; }\n\
function mk(): A | null { return new A(); }\n\
function keep(fs: (() => i32)[], f: () => i32): i32 { fs.push(f); return fs.length; }\n\
function run(f: () => void): void { f(); }\n\
class Bag { forEach(f: (x: i32) => void): void { f(1); } }\n\
async function work(): Promise<i32> { return 7; }\n\
@ValueType class V { x: i32 = 0; bump(): void { this.x += 10; } set(v: i32): void { this.x = v; } }\n";

/// The text of a write before the lambda in one loop with it (rule 8).
const LOOP_TEXT: &str = "; the write and the lambda are in one loop;";

/// The text of a write in a function that can run later (rule 8).
const FUNCTION_TEXT: &str = " in a function that can run later;";

/// The text of a write before a lambda in a `case` test of one `switch`
/// with it (rule 8).
const CASE_TEST_TEXT: &str = "; the write and the lambda are in one `switch`, and the `case` test of the lambda can run before the write;";

/// The source with `functions` after the prelude.
fn source(functions: &str) -> String {
    format!("{PRELUDE}{functions}\n")
}

/// The source with `body` as the body of an async `main`.
fn program(body: &str) -> String {
    source(&format!(
        "export async function main(): Promise<void> {{\nconst xs: i32[] = [1, 2];\nconst fs: (() => i32)[] = [];\n{body}\n}}"
    ))
}

fn diagnostics(source: &str) -> Vec<Diagnostic> {
    check_program(&[SourceFile::new("capture.ts", source)])
        .err()
        .unwrap_or_default()
}

fn accepted(source: &str) {
    let found = diagnostics(source);
    assert!(found.is_empty(), "{source}: {found:?}");
}

/// Asserts that `source` has an S009 for `name` with the line of the
/// selected write, the first line that holds `write`, and the text of its
/// cause; returns its message.
fn s009(source: &str, name: &str, write: &str, cause: Option<&str>) -> String {
    let line = source
        .lines()
        .position(|text| text.contains(write))
        .map(|index| index + 1)
        .unwrap_or_else(|| panic!("{source}: no line holds `{write}`"));
    let found = diagnostics(source);
    let line_text = format!("`{name}`, which the function assigns at line {line}");
    let has_cause = |message: &str| match cause {
        Some(text) => message.contains(text),
        None => {
            !message.contains(LOOP_TEXT)
                && !message.contains(FUNCTION_TEXT)
                && !message.contains(CASE_TEST_TEXT)
        }
    };
    let matching: Vec<_> = found
        .iter()
        .filter(|d| {
            d.code == RuleCode::S009 && d.message.contains(&line_text) && has_cause(&d.message)
        })
        .collect();
    assert!(!matching.is_empty(), "{source}: {cause:?}: {found:?}");
    matching[0].message.clone()
}

/// True when the HIR of the accepted `source` captures `name` by
/// reference in each capture record.
fn captured_by_reference(source: &str, name: &str) -> bool {
    let module = check_program(&[SourceFile::new("capture.ts", source)])
        .unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
    let text = format!("{module:?}");
    let marker = format!("Capture {{ name: \"{name}\",");
    let flags: Vec<bool> = text
        .match_indices(&marker)
        .filter_map(|(start, _)| {
            let rest = &text[start..];
            let flag = rest.find("by_reference: ")?;
            Some(rest[flag + "by_reference: ".len()..].starts_with("true"))
        })
        .collect();
    assert!(!flags.is_empty(), "{source}: no capture of `{name}`");
    assert!(
        flags.iter().all(|flag| *flag == flags[0]),
        "{source}: {flags:?}"
    );
    flags[0]
}

/// Asserts that `source` has an S009 for the value type binding `name`
/// with the path store at the first line that holds `write`.
fn s009_path_store(source: &str, name: &str, write: &str) {
    let line = source
        .lines()
        .position(|text| text.contains(write))
        .map(|index| index + 1)
        .unwrap_or_else(|| panic!("{source}: no line holds `{write}`"));
    let found = diagnostics(source);
    let text = format!("`{name}`, a value type with a store to its storage at line {line}");
    assert!(
        found
            .iter()
            .any(|d| d.code == RuleCode::S009 && d.message.contains(&text)),
        "{source}: {found:?}"
    );
}

// Rule 2: the position of a write is the end of the expression that does
// the store. A lambda in the right side of an assignment, a compound
// assignment, a nested assignment, and a `??=`, in an argument of a
// method that stores through `this`, in the right side of a path store,
// and in the condition of a `for` that assigns the head binding is before
// the write (S009). Each control has the same lambda after the statement,
// or in the body of the `for`.
// Cost (debug): 16 checker calls; no native build.
#[test]
fn rule_2_the_write_is_at_the_end_of_the_store() {
    for (write, control) in [
        (
            "n = keep(fs, (): i32 => n);",
            "n = keep(fs, (): i32 => 0);\nfs.push((): i32 => n);",
        ),
        (
            "n += keep(fs, (): i32 => n);",
            "n += keep(fs, (): i32 => 0);\nfs.push((): i32 => n);",
        ),
        (
            "m = n = keep(fs, (): i32 => n);",
            "m = n = keep(fs, (): i32 => 0);\nfs.push((): i32 => n);",
        ),
        (
            "for (let n: i32 = 0; (n = n + keep(fs, (): i32 => n)) < 3; ) { }",
            "for (let n: i32 = 0; (n = n + keep(fs, (): i32 => 0)) < 3; ) { fs.push((): i32 => n); }",
        ),
    ] {
        let body = "let n: i32 = 0;\nlet m: i32 = 0;\nWRITE\nprint(`${fs[0]() + n + m}`);";
        s009(&program(&body.replace("WRITE", write)), "n", write, None);
        accepted(&program(&body.replace("WRITE", control)));
    }
    // A `??=` of a nullable binding.
    let nullable = "function keepA(gs: (() => A | null)[], g: () => A | null): A | null { gs.push(g); return new A(); }\n\
        export function main(): void {\nconst gs: (() => A | null)[] = [];\nlet a: A | null = null;\nWRITE\nprint(`${gs.length}`);\n}";
    s009(
        &source(&nullable.replace("WRITE", "a ??= keepA(gs, (): A | null => a);")),
        "a",
        "a ??= keepA",
        None,
    );
    accepted(&source(&nullable.replace(
        "WRITE",
        "a ??= keepA(gs, (): A | null => null);\ngs.push((): A | null => a);",
    )));
    // The subscription: the result of the call is stored after the call
    // reads its argument.
    let subscription =
        "class Sub { live: boolean = true; cancel(): void { this.live = false; } }\n\
        let handlers: Array<() => void> = [];\n\
        function subscribe(f: () => void): Sub { handlers.push(f); return new Sub(); }\n\
        export function main(): void {\nlet sub: Sub | null = null;\nWRITE\nhandlers[0]();\n}";
    s009(
        &source(&subscription.replace(
            "WRITE",
            "sub = subscribe((): void => { if (sub !== null) { sub.cancel(); } });",
        )),
        "sub",
        "sub = subscribe",
        None,
    );
    accepted(&source(&subscription.replace(
        "WRITE",
        "sub = subscribe((): void => { });\nhandlers.push((): void => { if (sub !== null) { sub.cancel(); } });",
    )));
    // A path store and a method that stores through `this`.
    for (write, control) in [
        (
            "u.x = keep(fs, (): i32 => u.x);",
            "u.x = keep(fs, (): i32 => 0);\nfs.push((): i32 => u.x);",
        ),
        (
            "u.set(keep(fs, (): i32 => u.x));",
            "u.set(keep(fs, (): i32 => 0));\nfs.push((): i32 => u.x);",
        ),
    ] {
        let body = "let u = new V();\nWRITE\nprint(`${fs[0]()}`);";
        s009_path_store(&program(&body.replace("WRITE", write)), "u", write);
        accepted(&program(&body.replace("WRITE", control)));
    }
}

// Rule 3: a binding of a `for` head is declared in that loop. A write in
// the body before the lambda cannot run after it; the control writes
// after the lambda.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_3_the_binding_of_a_for_head() {
    let body = "for (let i: i32 = 0; i < 3; i++) {\nBEFORE\nfs.push((): i32 => i);\nAFTER\n}\nprint(`${fs[0]()}`);";
    accepted(&program(
        &body.replace("BEFORE", "i += 1;").replace("AFTER", ""),
    ));
    s009(
        &program(&body.replace("BEFORE", "").replace("AFTER", "i += 1;")),
        "i",
        "i += 1;",
        None,
    );
}

// Rule 3: for a lambda in the head of a `for`, the `for` is a loop of
// each write of the head binding. The lambda in the update is before the
// write in the condition of the next turn; the control has the same
// lambda in the body.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_3_a_lambda_in_the_head_of_a_for() {
    let head =
        "for (let j: i32 = 0; (j = j + 10) < 30; keep(fs, (): i32 => j)) { }\nprint(`${fs[0]()}`);";
    s009(&program(head), "j", "(j = j + 10)", Some(LOOP_TEXT));
    accepted(&program(
        "for (let j: i32 = 0; (j = j + 10) < 30; ) { keep(fs, (): i32 => j); }\nprint(`${fs[0]()}`);",
    ));
}

// Rule 4: each condition alone. Each pair has one write that differs in
// one condition: the position, a loop, a function, and the call of a
// staying lambda.
// Cost (debug): 8 checker calls; no native build.
#[test]
fn rule_4_each_condition_alone() {
    // The position.
    accepted(&program(
        "let n: i32 = 0;\nn = 4;\nconst g = (): i32 => n;\nkeep(fs, g);\nprint(`${g()}`);",
    ));
    s009(
        &program(
            "let n: i32 = 0;\nconst g = (): i32 => n;\nkeep(fs, g);\nn = 4;\nprint(`${g()}`);",
        ),
        "n",
        "n = 4;",
        None,
    );
    // A loop: the write is in a loop before the lambda, and the control
    // has the lambda in the same loop.
    accepted(&program(
        "let n: i32 = 0;\nfor (const x of xs) { n += x; }\nfor (const x of xs) { fs.push((): i32 => n + x); }\nprint(`${fs[0]()}`);",
    ));
    s009(
        &program(
            "let n: i32 = 0;\nfor (const x of xs) { n += x; fs.push((): i32 => n); }\nprint(`${fs[0]()}`);",
        ),
        "n",
        "n += x; fs.push",
        Some(LOOP_TEXT),
    );
    // A function: a staying lambda before the lambda, and the control has
    // a `const` lambda.
    accepted(&program(
        "let n: i32 = 0;\nxs.forEach((x: i32): void => { n += x; });\nconst g = (): i32 => n;\nkeep(fs, g);\nprint(`${g()}`);",
    ));
    s009(
        &program(
            "let n: i32 = 0;\nconst add = (x: i32): void => { n += x; };\nadd(1);\nconst g = (): i32 => n;\nkeep(fs, g);\nprint(`${g()}`);",
        ),
        "n",
        "const add",
        Some(FUNCTION_TEXT),
    );
    // The call: a lambda called at once that assigns, and the control has
    // the lambda in the argument of that call (compiler.md §376 problem 3).
    accepted(&program(
        "let n: i32 = 0;\n((v: i32): void => { n = 5; })(0);\nkeep(fs, (): i32 => n);\nprint(`${fs[0]()}`);",
    ));
    s009(
        &program(
            "let n: i32 = 0;\n((v: i32): void => { n = 5; })(keep(fs, (): i32 => n));\nprint(`${fs[0]()}`);",
        ),
        "n",
        "keep(fs, (): i32 => n));",
        Some(FUNCTION_TEXT),
    );
}

// Rule 4: nested loops with the declaration at each level. Only a
// declaration in the inner loop body leaves the write out of a loop that
// holds the lambda.
// Cost (debug): 3 checker calls; no native build.
#[test]
fn rule_4_nested_loops_with_the_declaration_at_each_level() {
    let shape = "OUTER\nfor (const a of xs) {\nMIDDLE\nfor (const b of xs) {\nINNER\nn = a * 10 + b;\nkeep(fs, (): i32 => n);\n}\n}\nprint(`${fs[0]()}`);";
    let declaration = "let n: i32 = 0;";
    for (level, stable) in [("OUTER", false), ("MIDDLE", false), ("INNER", true)] {
        let body = ["OUTER", "MIDDLE", "INNER"]
            .iter()
            .fold(shape.to_owned(), |body, place| {
                body.replace(place, if *place == level { declaration } else { "" })
            });
        if stable {
            accepted(&program(&body));
        } else {
            s009(&program(&body), "n", "n = a * 10 + b;", Some(LOOP_TEXT));
        }
    }
}

// Rule 4: a loop condition that holds the lambda, with the write before
// it in the same loop. The control has the write before the loop.
// Cost (debug): 3 checker calls; no native build.
#[test]
fn rule_4_a_loop_condition_that_holds_the_lambda() {
    s009(
        &program("let n: i32 = 0;\ndo { n++; } while (keep(fs, (): i32 => n) < 3);\nprint(`${fs[0]()}`);"),
        "n",
        "do { n++; }",
        Some(LOOP_TEXT),
    );
    s009(
        &program("let n: i32 = 0;\nwhile (n++ < 2 && keep(fs, (): i32 => n) < 9) { }\nprint(`${fs[0]()}`);"),
        "n",
        "while (n++",
        Some(LOOP_TEXT),
    );
    accepted(&program(
        "let n: i32 = 0;\nn++;\nwhile (keep(fs, (): i32 => n) < 3) { }\nprint(`${fs[0]()}`);",
    ));
}

// Rule 4: a `case` test after a `default` runs before the body of the
// `default`. A write in the `default` body, with a fall-through, with a
// `break`, and in a staying callback, is before a lambda in a later `case`
// test (S009). The controls have the lambda after the `switch`, and the
// write before the `switch` with the lambda in a `case` test.
// Cost (debug): 8 checker calls; no native build.
#[test]
fn rule_4_a_lambda_in_a_case_test() {
    let shape = "let saved: () => i32 = (): i32 => -1;\n\
        function keepOne(g: () => i32): i32 { saved = g; return 1; }\n\
        export function main(): void {\nlet n: i32 = 0;\nconst k: i32 = 3;\nBEFORE\n\
        switch (k) {\ncase 1:\nbreak;\ndefault:\nWRITE\ncase TEST:\nbreak;\n}\nAFTER\nprint(`${saved()}`);\n}";
    let program = |before: &str, write: &str, test: &str, after: &str| {
        source(
            &shape
                .replace("BEFORE", before)
                .replace("WRITE", write)
                .replace("TEST", test)
                .replace("AFTER", after),
        )
    };
    for write in [
        "n = 6;",
        "n = 5;\nbreak;",
        "[1].forEach((x: i32): void => { n = 9; });\nbreak;",
    ] {
        let first = write.lines().next().unwrap_or(write);
        s009(
            &program("", write, "keepOne((): i32 => n)", ""),
            "n",
            first,
            Some(CASE_TEST_TEXT),
        );
        accepted(&program("", write, "2", "keepOne((): i32 => n);"));
    }
    accepted(&program("n = 6;", "break;", "keepOne((): i32 => n)", ""));
    accepted(&program("n = 6;", "", "keepOne((): i32 => n)", ""));
}

// Rule 4: a write in a default value. A default of the function that
// declares the binding runs before its body; a default of an inner lambda
// runs at each call of that lambda.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_4_a_write_in_a_default_value() {
    accepted(&source(
        "function f(n: i32, m: i32 = (n = 5)): () => i32 { return (): i32 => n + m; }\nexport function main(): void { print(`${f(1)()}`); }",
    ));
    let found = diagnostics(&source(
        "function f(n: i32): () => i32 { const h = (k: i32 = (n = 5)): i32 => k; const g = (): i32 => n; h(); return g; }\nexport function main(): void { print(`${f(1)()}`); }",
    ));
    assert!(
        found
            .iter()
            .any(|d| d.code == RuleCode::S009 && d.message.contains(FUNCTION_TEXT)),
        "{found:?}"
    );
}

// Rule 6: each lambda form captures a binding that is stable at its start
// by value. Each form has a write before the lambda (accepted) and after
// it (S009).
// Cost (debug): 12 checker calls; no native build.
#[test]
fn rule_6_each_lambda_form() {
    let forms = [
        // A `const` lambda.
        "const g = (): i32 => n;\nWRITE\nkeep(fs, g);\nprint(`${g()}`);",
        // An argument of a user function.
        "run((): void => { print(`${n}`); });\nWRITE",
        // An async arrow.
        "const g = async (): Promise<i32> => n;\nWRITE\nprint(`${await g()}`);",
        // A lambda in a lambda: the outer lambda sets the point.
        "const g = (): () => i32 => (): i32 => n;\nWRITE\nprint(`${g()()}`);",
        // A lambda in a staying lambda.
        "xs.forEach((x: i32): void => { fs.push((): i32 => n + x); });\nWRITE\nprint(`${fs[0]()}`);",
    ];
    for form in forms {
        let after = program(&format!(
            "let n: i32 = 0;\n{}",
            form.replace("WRITE", "n = 4;")
        ));
        s009(&after, "n", "n = 4;", None);
        accepted(&program(&format!(
            "let n: i32 = 0;\nn = 4;\n{}",
            form.replace("WRITE\n", "").replace("\nWRITE", "")
        )));
    }
    // A lambda that a function returns.
    accepted(&source(
        "function make(k: i32): () => i32 { if (k < 0) { k = 0; } return (): i32 => k; }\nexport function main(): void { print(`${make(-3)()}`); }",
    ));
    let returned = source(
        "function make(k: i32): () => i32 { const g = (): i32 => k; k = 0; return g; }\nexport function main(): void { print(`${make(-3)()}`); }",
    );
    let found = diagnostics(&returned);
    assert!(
        found.len() == 1 && found[0].code == RuleCode::S009,
        "{found:?}"
    );
}

// Rule 7: a staying lambda after the last write captures the binding by
// reference in the HIR, as before this section. The controls: the same
// lambda with no write captures by value, and a lambda that is not a
// staying lambda after the last write captures by value.
// Cost (debug): 3 checker calls; no native build.
#[test]
fn rule_7_a_staying_lambda_after_the_last_write_captures_by_reference() {
    let staying = "let n: i32 = 0;\nWRITE\nxs.forEach((x: i32): void => { print(`${n + x}`); });";
    assert!(captured_by_reference(
        &program(&staying.replace("WRITE", "n = 4;")),
        "n"
    ));
    assert!(!captured_by_reference(
        &program(&staying.replace("WRITE", "")),
        "n"
    ));
    assert!(!captured_by_reference(
        &program(
            "let n: i32 = 0;\nn = 4;\nconst g = (): i32 => n;\nkeep(fs, g);\nprint(`${g()}`);"
        ),
        "n"
    ));
}

// Rule 8: the three message forms. The message names the line of the
// first write that can run after the lambda: a write after it, a write
// before it in one loop with it, and a write before it in a function that
// can run later. The write before the lambda that cannot run after it is
// not named. `rule_4_a_lambda_in_a_case_test` has the text of a write
// before a lambda in a `case` test.
// Cost (debug): 3 checker calls; no native build.
#[test]
fn rule_8_the_three_message_forms() {
    let after = s009(
        &program(
            "let n: i32 = 0;\nn = 1;\nconst g = (): i32 => n;\nkeep(fs, g);\nn = 2;\nn = 3;\nprint(`${g()}`);",
        ),
        "n",
        "n = 2;",
        None,
    );
    assert!(
        after.contains("write the lambda directly as the callback of a built-in such as `forEach`")
            && after.contains("copy `n` into a `const`")
            && after.contains("keep the value in a class field"),
        "{after}"
    );
    let in_loop = s009(
        &program("let n: i32 = 0;\nn = 1;\nfor (const x of xs) {\nn = x;\nfs.push((): i32 => n);\n}\nprint(`${fs[0]()}`);"),
        "n",
        "n = x;",
        Some(LOOP_TEXT),
    );
    assert!(in_loop.contains("copy `n` into a `const`"), "{in_loop}");
    let later = s009(
        &program("let n: i32 = 0;\nn = 1;\nconst set = (): void => { n = 2; };\nconst g = (): i32 => n;\nkeep(fs, g);\nset();\nprint(`${g()}`);"),
        "n",
        "const set",
        Some(FUNCTION_TEXT),
    );
    assert!(later.contains("class field"), "{later}");
}

/// The narrowing programs of rule 9, each measured with `tsc` 5.9.2:
/// (name, the program, the `tsc` result, the codes here). The class
/// `A`, `mk`, and `V` are in the prelude.
const NARROWING_ROWS: &[(&str, &str, Option<&str>, &[RuleCode])] = &[
    ("n01-let-null-then-assign", "function f(c: boolean): i32 { let a: A | null = null; a = mk(); if (a === null) { return -1; } const g = (): i32 => a.x; return g(); }", None, &[]),
    ("n02-param-assign-in-test", "function f(a: A | null): i32 { if (a === null) { a = new A(); } const g = (): i32 => a.x; return g(); }", None, &[]),
    ("n03-assign-in-branch", "function f(d: boolean): i32 { let a: A | null = mk(); if (d) { a = mk(); } if (a !== null) { const g = (): i32 => a.x; return g(); } return -1; }", None, &[]),
    ("n04-while-exit", "function f(): i32 { let a: A | null = null as A | null; let k: i32 = 0; while (a === null) { k++; a = mk(); } const g = (): i32 => a.x + k; return g(); }", None, &[]),
    ("n05-loop-lambda-assigned-before", "function f(): i32 { let a: A | null = null; a = mk(); if (a === null) { return -1; } const fs: (() => i32)[] = []; for (const v of [1, 2]) { fs.push((): i32 => a.x + v); } return fs[0]() + fs[1](); }", None, &[]),
    ("n06-loop-assign-after", "function f(): i32 { let a: A | null = mk(); const fs: (() => i32)[] = []; for (const v of [1, 2]) { if (a !== null) { fs.push((): i32 => a.x + v); } a = mk(); } return fs.length; }", Some("TS18047"), &[RuleCode::S009, RuleCode::S011]),
    ("n07-for-head-narrowing", "function f(): i32 { const fs: (() => i32)[] = []; for (let a: A | null = mk(); a !== null; a = null) { fs.push((): i32 => a.x); } return fs[0](); }", None, &[]),
    ("n08-switch-narrowing", "function f(k: i32): i32 { let a: A | null = null; switch (k) { case 1: a = new A(); break; default: a = new A(); } const g = (): i32 => a.x; return g(); }", None, &[]),
    ("n09-staying-writes-then-narrow", "function f(xs: i32[]): i32 { let a: A | null = null as A | null; xs.forEach((v: i32): void => { a = new A(); }); if (a === null) { return -1; } const g = (): i32 => a.x; return g(); }", Some("TS18047"), &[RuleCode::S011]),
    ("n10-staying-after-narrow", "function f(): i32 { let a: A | null = null; a = mk(); if (a === null) { return -1; } let s: i32 = 0; [1, 2].forEach((v: i32): void => { s += a.x + v; }); return s; }", None, &[]),
    ("n11-async-arrow-narrow", "async function f(): Promise<i32> { let a: A | null = null; a = mk(); if (a === null) { return -1; } const g = async (): Promise<i32> => a.x; return await g(); }", None, &[]),
    ("n12-try-narrow", "function f(): i32 { let a: A | null = null; try { a = mk(); } catch (e) { a = new A(); } if (a === null) { return -1; } const g = (): i32 => a.x; return g(); }", None, &[]),
    ("n13-for-of-narrow", "function f(xs: (A | null)[]): i32 { let s: i32 = 0; for (let a of xs) { if (a === null) { a = new A(); } const g = (): i32 => a.x; s += g(); } return s; }", None, &[]),
    ("n14-nested-lambda-narrow", "function f(): i32 { let a: A | null = null; a = mk(); if (a === null) { return -1; } const g = (): i32 => { const h = (): i32 => a.x; return h(); }; return g(); }", None, &[]),
    ("n15-same-if-block", "function f(c: boolean): i32 { let a: A | null = null; if (c) { a = mk(); if (a !== null) { const g = (): i32 => a.x; return g(); } } return -1; }", Some("TS18047"), &[RuleCode::S011]),
    ("n16-same-try-block", "function f(): i32 { let a: A | null = null; try { a = mk(); if (a === null) { return -1; } const g = (): i32 => a.x; return g(); } catch (e) { return -2; } }", Some("TS18047"), &[RuleCode::S011]),
    ("n17-bare-block", "function f(): i32 { let a: A | null = null; { a = mk(); if (a === null) { return -1; } const g = (): i32 => a.x; return g(); } }", None, &[]),
    ("n18-same-switch-case", "function f(k: i32): i32 { let a: A | null = null; switch (k) { case 1: { a = mk(); if (a === null) { return -1; } const g = (): i32 => a.x; return g(); } default: return 0; } }", Some("TS18047"), &[RuleCode::S011]),
    ("n19-loop-body-decl-same-if", "function f(): i32 { let s: i32 = 0; for (const v of [1, 2]) { let a: A | null = null; if (v > 0) { a = mk(); if (a !== null) { const g = (): i32 => a.x; s += g(); } } } return s; }", Some("TS18047"), &[RuleCode::S011]),
    ("n20-iife-writes-then-narrow", "function f(): i32 { let a: A | null = null as A | null; ((): void => { a = mk(); })(); if (a === null) { return -1; } const g = (): i32 => a.x; return g(); }", Some("TS18047"), &[RuleCode::S011]),
    ("n21-param-if-then-staying", "function f(xs: i32[], pre: A | null): i32 { if (pre === null) { pre = new A(); } let s: i32 = 0; xs.forEach((v: i32): void => { s += pre.x + v; }); return s; }", None, &[]),
];

// Rule 9: each narrowing program against `tsc` 5.9.2. A program that `tsc`
// rejects is rejected here; the six rows with an S011 are stable at the
// lambda, and `tsc` does not keep the fact. The bare block keeps the fact
// (n17). No row is accepted here and rejected by `tsc`.
// Cost (debug): 21 checker calls; no native build.
#[test]
fn rule_9_each_narrowing_program_follows_tsc() {
    for (name, function, tsc, codes) in NARROWING_ROWS {
        let found = diagnostics(&source(&format!(
            "{function}\nexport function main(): void {{}}"
        )));
        let found_codes: Vec<RuleCode> = found.iter().map(|d| d.code).collect();
        assert_eq!(&found_codes, codes, "{name}: {found:?}");
        assert!(
            tsc.is_none() || !found.is_empty(),
            "{name}: accepted here, and `tsc` rejects it"
        );
        // A rejected row of a form that `tsc` rejects has the class of a
        // form that `tsc` rejects.
        if tsc.is_some() && codes == &[RuleCode::S011] {
            assert_eq!(found[0].divergence, None, "{name}");
        }
    }
    let rejected = NARROWING_ROWS
        .iter()
        .filter(|(_, _, tsc, codes)| tsc.is_some() && codes == &[RuleCode::S011])
        .count();
    assert_eq!(rejected, 6);
}

// Rule 11: a capture by value is a read at the lambda for the definite
// assignment flow. A write on one path gives the diagnostic of a read
// before an assignment, with the class of a form that `tsc` accepts; a
// write on each path is accepted; a write after the lambda is S009.
// Cost (debug): 3 checker calls; no native build.
#[test]
fn rule_11_a_capture_by_value_is_a_read_at_the_lambda() {
    let one_path = program(
        "let x: i32;\nif (xs.length > 1) { x = 1; }\nconst g = (): i32 => x;\nprint(`${g()}`);",
    );
    let found = diagnostics(&one_path);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0]
            .message
            .starts_with("local `x` is read before assignment"),
        "{found:?}"
    );
    assert_eq!(
        found[0].divergence,
        Some(Divergence::LambdaDefiniteAssignment)
    );
    let lambda_line = one_path
        .lines()
        .position(|line| line.starts_with("const g"))
        .map(|index| index as u32 + 1);
    assert_eq!(Some(found[0].pos.line), lambda_line);
    accepted(&program(
        "let x: i32;\nif (xs.length > 1) { x = 1; } else { x = 2; }\nconst g = (): i32 => x;\nprint(`${g()}`);",
    ));
    s009(
        &program("let x: i32;\nconst g = (): i32 => x;\nkeep(fs, g);\nx = 1;\nprint(`${g()}`);"),
        "x",
        "x = 1;",
        None,
    );
}

// Rule 12: the capture reads the parse record of a direct argument, and
// the check of the program establishes the staying lambda. An argument of
// a user method with the name `forEach` that assigns is not one, so the
// later capture is S009; the control is the built-in `forEach`. A lambda
// called at once is checked before its argument; the capture in the
// argument is S009 by the call span.
// Cost (debug): 3 checker calls; no native build.
#[test]
fn rule_12_the_staying_fact_does_not_depend_on_the_order_of_the_check() {
    let shape = "let acc: i32 = 0;\nRECEIVER.forEach((x: i32): void => { acc += x; });\nconst g = (): i32 => acc;\nprint(`${g()}`);";
    let user = program(&shape.replace("RECEIVER", "new Bag()"));
    let found = diagnostics(&user);
    assert!(
        found.iter().any(|d| d.code == RuleCode::S009
            && user
                .lines()
                .nth(d.pos.line as usize - 1)
                .is_some_and(|line| line.starts_with("const g"))
            && d.message.contains(FUNCTION_TEXT)),
        "{found:?}"
    );
    accepted(&program(&shape.replace("RECEIVER", "xs")));
    s009(
        &program(
            "let n: i32 = 0;\n((v: i32): void => { n = 5; })(keep(fs, (): i32 => n));\nprint(`${fs[0]()}`);",
        ),
        "n",
        "keep(fs, (): i32 => n));",
        Some(FUNCTION_TEXT),
    );
}

// Rule 13: a binding with a whole assignment and a path store has the
// sites of the two (compiler.md §376 problem 3). The path store after the
// lambda gives the message of rule 7 of §375; the control has no path
// store.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_13_a_whole_assignment_and_a_path_store() {
    let body = "let u = new V();\nu = new V();\nconst g = (): i32 => u.x;\nkeep(fs, g);\nSTORE\nprint(`${g()}`);";
    let stored = program(&body.replace("STORE", "u.x = 9;"));
    let store_line = stored
        .lines()
        .position(|line| line == "u.x = 9;")
        .map_or(0, |index| index + 1);
    let found = diagnostics(&stored);
    assert!(
        found.len() == 1
            && found[0].code == RuleCode::S009
            && found[0].message.contains(&format!(
                "a value type with a store to its storage at line {store_line}"
            ))
            && found[0].message.contains("the capture is a copy"),
        "{found:?}"
    );
    accepted(&program(&body.replace("STORE", "")));
}

// Rule 14: a counted binding keeps the rules of §175. A lambda that is not
// a staying lambda captures it by value after its last write; the control
// has the write after the lambda. A staying lambda keeps §374 rule 10.
// Cost (debug): 3 checker calls; no native build.
#[test]
fn rule_14_a_counted_binding() {
    accepted(&program(
        "let h: Promise<i32> = work();\nprint(`${await h}`);\nh = work();\nconst g = (): Promise<i32> => h;\nprint(`${await g()}`);",
    ));
    let after = diagnostics(&program(
        "let h: Promise<i32> = work();\nprint(`${await h}`);\nconst g = (): Promise<i32> => h;\nh = work();\nprint(`${await g()}`);\nprint(`${await h}`);",
    ));
    assert!(
        after
            .iter()
            .any(|d| d.code == RuleCode::S009 && d.message.contains("counted type")),
        "{after:?}"
    );
    let staying = diagnostics(&program(
        "let h: Promise<i32> = work();\nprint(`${await h}`);\nh = work();\nxs.forEach((x: i32): void => { const k = h; });\nprint(`${await h}`);",
    ));
    assert!(
        staying
            .iter()
            .any(|d| d.code == RuleCode::S009 && d.message.contains("counted type")),
        "{staying:?}"
    );
}

// compiler.md §387 rules 3 to 5: direct calls accept; a retained value is S009.
// Cost: ten checker calls; no native build.
#[test]
fn called_captures_have_retained_controls() {
    for body in [
        "let n:i32=0; const g=():i32=>n; n=4; USE print(`${g()}`);",
        "let n:i32=0; const set=():void=>{n=2;}; set(); const g=():i32=>n; USE print(`${g()}`);",
        "let n:i32=0; const set=():void=>{n=2;}; const g=():i32=>n; USE set(); print(`${g()}`);",
        "let u=new V(); u=new V(); const g=():i32=>u.x; u.x=9; USE print(`${g()}`);",
        "let n:i32=0; const g=():i32=>n; xs.forEach((x:i32):void=>{n=x;}); USE print(`${g()}`);",
    ] {
        accepted(&program(&body.replace("USE", "")));
        let found = diagnostics(&program(&body.replace("USE", "keep(fs, g);")));
        assert!(
            found.iter().any(|d| d.code == RuleCode::S009),
            "{body}: {found:?}"
        );
    }
}
