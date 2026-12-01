//! A lambda body keeps each fact of a binding that it captures by value: a
//! `const` local, or a parameter or a `let` that no assignment names
//! (compiler.md §372 rules 1–5).
//!
//! Cost (debug): 48 checker calls in the test process; no native build.

use subscript_compiler::{check_program, Diagnostic, RuleCode, SourceFile};

const PRELUDE: &str = "class A { x: i32 = 1; }\nclass B { a: A | null = null; }\nfunction mk(): A | null { return new A(); }\n";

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
            "function f({parameters}): i32 {{\n{declaration}if (a === null) {{ return 0; }}\nconst g = (): i32 => a.x;\nASSIGN\nreturn g();\n}}"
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

// Cost (debug): 12 checker calls; no native build.
#[test]
fn one_predicate_decides_the_capture_and_the_fact() {
    // (name of the form, the declaration, the assignment after the lambda)
    let forms = [
        ("unassigned parameter", "a: A | null", "", ""),
        ("assigned parameter", "a: A | null", "", "a = new A();"),
        ("unassigned let", "p: A | null", "let a = p;", ""),
        ("assigned let", "p: A | null", "let a = p;", "a = new A();"),
        (
            "let with no initializer",
            "p: A | null",
            "let a: A | null;\na = p;",
            "a = new A();",
        ),
        ("const", "p: A | null", "const a = p;", ""),
    ];
    let mut kept_forms = 0;
    for (form, parameters, declaration, assignment) in forms {
        // The capture alone: the lambda reads the binding with no fact.
        let capture = codes(&format!(
            "function f({parameters}): boolean {{\n{declaration}\nconst g = (): boolean => a !== null;\n{assignment}\nreturn g();\n}}"
        ));
        let capture_accepted = !capture.contains(&RuleCode::S009);
        // The fact alone: the lambda reads a field after a null test.
        let fact = codes(&format!(
            "function f({parameters}): i32 {{\n{declaration}\nif (a === null) {{ return 0; }}\nconst g = (): i32 => a.x;\n{assignment}\nreturn g();\n}}"
        ));
        let fact_kept = !fact.contains(&RuleCode::S011);
        assert_eq!(
            capture_accepted, fact_kept,
            "{form}: capture {capture:?}, fact {fact:?}"
        );
        assert_eq!(fact_kept, assignment.is_empty(), "{form}: {fact:?}");
        kept_forms += usize::from(fact_kept);
    }
    assert_eq!(kept_forms, 3);
}
