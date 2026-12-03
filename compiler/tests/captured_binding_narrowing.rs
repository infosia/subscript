//! Test file cost (debug): 75 checker calls, measured 0.51 s; no native build.
//! A lambda body keeps each fact of a binding that it captures by value: a
//! `const` local, or a parameter or a `let` that no assignment names
//! (compiler.md §372 rules 1–5), or a binding that is stable at the lambda
//! where `tsc` keeps the fact (compiler.md §376 rules 9 and 10).
//!
//! Cost (debug): 75 checker calls in the test process; no native build.

use subscript_compiler::{check_program, Diagnostic, RuleCode, SourceFile};

const PRELUDE: &str = "class A { x: i32 = 1; }\nclass B { a: A | null = null; }\nfunction mk(): A | null { return new A(); }\nfunction keep<T>(g:()=>T):()=>T { return g; }\n";

fn check(source: &str) -> Result<(), Vec<Diagnostic>> {
    check_program(&[SourceFile::new("narrowing.ts", source)]).map(|_| ())
}

fn program(body: &str) -> String {
    format!("{PRELUDE}{body}\nexport function main(): void {{}}\n")
}

fn accepted(body: &str) {
    let source = program(body);
    check(&source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
}

fn codes(body: &str) -> Vec<RuleCode> {
    let source = program(body);
    match check(&source) {
        Ok(()) => Vec::new(),
        Err(diagnostics) => diagnostics.iter().map(|d| d.code).collect(),
    }
}

/// Each lambda form of rule 3: the result statement that reads `a.x` in
/// the lambda, and the function header that the form needs.
const LAMBDA_FORMS: [(&str, &str, &str); 3] = [
    ("function", "i32", "const g = (): i32 => a.x;\nreturn g();"),
    (
        "function",
        "i32",
        "const g = (): i32 => {\nconst h = (): i32 => a.x;\nreturn h();\n};\nreturn g();",
    ),
    (
        "async function",
        "Promise<i32>",
        "const g = async (): Promise<i32> => a.x;\nreturn await g();",
    ),
];

// Cost (debug): 30 checker calls; no native build.
#[test]
fn a_parameter_and_a_let_keep_each_fact_in_each_lambda_form() {
    for (keyword, result, read) in LAMBDA_FORMS {
        // (parameters, declaration, the body with the fact)
        let cases = [
            // A parameter, a test in an `if`.
            (
                "a: A | null",
                "",
                format!("if (a !== null) {{\n{read}\n}}\nreturn 0;"),
            ),
            // A parameter, an early return.
            (
                "a: A | null",
                "",
                format!("if (a === null) {{ return 0; }}\n{read}"),
            ),
            // A `let`, a test in an `if`.
            (
                "p: A | null",
                "let a = p;\n",
                format!("if (a !== null) {{\n{read}\n}}\nreturn 0;"),
            ),
            // A `let`, an early return.
            (
                "p: A | null",
                "let a = p;\n",
                format!("if (a === null) {{ return 0; }}\n{read}"),
            ),
            // A `let`, a declaration with a non-null value.
            ("", "let a: A | null = new A();\n", read.to_owned()),
        ];
        for (parameters, declaration, with_fact) in cases {
            accepted(&format!(
                "{keyword} f({parameters}): {result} {{\n{declaration}{with_fact}\n}}"
            ));
            // The control: the same lambda with no test and no non-null value.
            let declaration = declaration.replace("new A()", "mk()");
            let control =
                format!("{keyword} f({parameters}): {result} {{\n{declaration}{read}\n}}");
            assert_eq!(codes(&control), vec![RuleCode::S011], "{control}");
        }
    }
}

// Cost (debug): 4 checker calls; no native build.
#[test]
fn a_binding_with_an_assignment_after_the_lambda_is_s009() {
    for (parameters, declaration) in [("a: A | null", ""), ("p: A | null", "let a = p;\n")] {
        let body = format!(
            "function f({parameters}): i32 {{\n{declaration}if (a === null) {{ return 0; }}\nconst g = (): i32 => a.x;\nkeep(g);\nASSIGN\nreturn g();\n}}"
        );
        let found = codes(&body.replace("ASSIGN", "a = new A();"));
        assert!(found.contains(&RuleCode::S009), "{body}: {found:?}");
        // The control: the same function with no assignment.
        accepted(&body.replace("ASSIGN", ""));
    }
}

// Cost (debug): 2 checker calls; no native build.
#[test]
fn a_fact_of_a_field_path_of_a_captured_parameter_is_not_kept() {
    let inside = "function f(b: B): i32 {\nif (b.a === null) { return 0; }\nconst g = (): i32 => b.a.x;\nreturn g();\n}";
    assert_eq!(codes(inside), vec![RuleCode::S011], "{inside}");
    // The control: the same read outside the lambda keeps the fact.
    accepted(
        "function f(b: B): i32 {\nif (b.a === null) { return 0; }\nconst g = (): i32 => 0;\nreturn b.a.x + g();\n}",
    );
}

// compiler.md §376 rule 10: two predicates. The capture check reads that
// the binding is stable at the lambda; the lambda entry reads that the
// lambda keeps the fact, and a kept fact implies a stable binding. A write
// before the lambda in a staying lambda leaves the binding stable, and
// `tsc` does not keep the fact (TS18047).
// Cost (debug): 27 checker calls; no native build.
#[test]
fn a_kept_fact_implies_a_stable_binding() {
    // (name of the form, the parameters, the declaration and the writes
    // before the lambda, the write after the lambda, the binding is
    // stable, the lambda keeps the fact)
    let forms = [
        ("unassigned parameter", "a: A | null", "", "", true, true),
        (
            "parameter assigned after",
            "a: A | null",
            "",
            "a = new A();",
            false,
            false,
        ),
        (
            "parameter assigned before",
            "a: A | null",
            "a = mk();",
            "",
            true,
            true,
        ),
        (
            "unassigned let",
            "p: A | null",
            "let a = p;",
            "",
            true,
            true,
        ),
        (
            "let assigned after",
            "p: A | null",
            "let a = p;",
            "a = new A();",
            false,
            false,
        ),
        (
            "let with no initializer",
            "p: A | null",
            "let a: A | null;\na = p;",
            "a = new A();",
            false,
            false,
        ),
        (
            "let assigned before in a loop",
            "p: A | null",
            "let a = p;\nfor (const v of [1]) { a = mk(); }",
            "",
            true,
            true,
        ),
        (
            "let assigned before in a staying lambda",
            "p: A | null",
            "let a = p;\n[1].forEach((v: i32): void => { a = mk(); });",
            "",
            true,
            false,
        ),
        ("const", "p: A | null", "const a = p;", "", true, true),
    ];
    for (form, parameters, declaration, assignment, stable, kept) in forms {
        // The capture alone: the lambda reads the binding with no fact.
        let called = format!("function f({parameters}): boolean {{\n{declaration}\nconst g = (): boolean => a !== null;\n{assignment}\nreturn g();\n}}");
        accepted(&called);
        let capture = codes(&format!(
            "function f({parameters}): boolean {{\n{declaration}\nconst g = (): boolean => a !== null;\nkeep(g);\n{assignment}\nreturn g();\n}}"
        ));
        let capture_accepted = !capture.contains(&RuleCode::S009);
        // The fact alone: the lambda reads a field after a null test.
        let fact = codes(&format!(
            "function f({parameters}): i32 {{\n{declaration}\nif (a === null) {{ return 0; }}\nconst g = (): i32 => a.x;\n{assignment}\nreturn g();\n}}"
        ));
        let fact_kept = !fact.contains(&RuleCode::S011);
        assert!(
            !fact_kept || capture_accepted,
            "{form}: capture {capture:?}, fact {fact:?}"
        );
        assert_eq!(capture_accepted, stable, "{form}: {capture:?}");
        assert_eq!(fact_kept, kept, "{form}: {fact:?}");
    }
}

/// Reads the capture record of `name` in the HIR of `source`: true when
/// the lambda captures the binding by reference.
fn captured_by_reference(source: &str, name: &str) -> bool {
    let module = check_program(&[SourceFile::new("narrowing.ts", source)])
        .unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
    let text = format!("{module:?}");
    let start = text
        .find(&format!("Capture {{ name: \"{name}\","))
        .unwrap_or_else(|| panic!("{source}: no capture of `{name}`"));
    let rest = &text[start..];
    let flag = rest.find("by_reference: ").expect("the capture flag");
    rest[flag + "by_reference: ".len()..].starts_with("true")
}

// compiler.md §375 rule 9: the one predicate decides the capture of a value
// type binding too. A `const` lambda is accepted exactly when a staying
// lambda captures the binding by value, and the capture is by reference
// exactly when the binding has a path store.
// Cost (debug): 8 checker calls; no native build.
#[test]
fn one_predicate_decides_the_capture_of_a_value_type_binding() {
    // (name of the form, the declaration, the path store after the lambda)
    let forms = [
        (
            "value class with no path store",
            "const w = new V();",
            "",
            "w.x",
        ),
        (
            "value class with a path store",
            "const w = new V();",
            "w.x = 5;",
            "w.x",
        ),
        (
            "FixedArray with no path store",
            "let w: FixedArray<i32, 2> = [0, 0];",
            "",
            "w[0]",
        ),
        (
            "FixedArray with a path store",
            "let w: FixedArray<i32, 2> = [0, 0];",
            "w[0] = 5;",
            "w[0]",
        ),
    ];
    for (form, declaration, store, read) in forms {
        let prelude = "@ValueType class V { x: i32 = 0; }\n";
        accepted(&format!("{prelude}function f(): i32 {{\n{declaration}\nconst g = (): i32 => {read};\n{store}\nreturn g();\n}}"));
        let capture = codes(&format!(
            "{prelude}function f(): i32 {{\n{declaration}\nconst g = (): i32 => {read};\nkeep(g);\n{store}\nreturn g();\n}}"
        ));
        let capture_accepted = !capture.contains(&RuleCode::S009);
        let by_reference = captured_by_reference(
            &program(&format!(
                "{prelude}function f(): i32 {{\n{declaration}\nlet t: i32 = 0;\n[1].forEach((x: i32): void => {{ t += {read}; }});\n{store}\nreturn t;\n}}"
            )),
            "w",
        );
        assert_eq!(capture_accepted, !by_reference, "{form}: {capture:?}");
        assert_eq!(by_reference, !store.is_empty(), "{form}");
    }
}
