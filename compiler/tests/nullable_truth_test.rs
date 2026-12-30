//! §447: truth tests and written null tests share their verdict and write boundary.
//! The matrix reports its measured cost after the checks.
use std::time::Instant;
use subscript_compiler::{check_program, SourceFile};

fn accepts(source: String) -> bool {
    check_program(&[SourceFile::new("truth.ts", source)]).is_ok()
}

#[test]
fn truth_places_by_type_and_written_test() {
    let start = Instant::now();
    let declarations = "class A { x: i32 = 1; } class G<T> { x: T; constructor(x: T) { this.x = x; } } @ValueType class V { x: i32 = 1; }";
    for ty in [
        "A",
        "G<i32>",
        "V",
        "i32[]",
        "Map<string, A>",
        "Set<i32>",
        "() => i32",
        "Error",
        "string",
        "i32",
        "boolean",
    ] {
        for optional in [false, true] {
            if (ty == "boolean" || ty == "i32") && !optional || ty == "V" && optional {
                continue;
            }
            // Explicit nullable scalar types can fail before the condition check.
            let parameter = if optional {
                format!("a?: {ty}")
            } else {
                format!("a: ({ty}) | null")
            };
            let absence = if optional { "undefined" } else { "null" };
            let comparison = format!("(a !== {absence})");
            for body in [
                "if (TEST) {}",
                "while (TEST) { break; }",
                "do {} while (TEST);",
                "for (; TEST;) { break; }",
                "const b = TEST ? 1 : 0;",
                "const b = !TEST;",
                "const b = !!TEST;",
                "if (TEST && true) {}",
                "if (false || TEST) {}",
                "TEST && print(\"x\");",
                "TEST || print(\"x\");",
            ] {
                let source = |test: &str| {
                    format!(
                        "{declarations} function f({parameter}): void {{ {} }}",
                        body.replace("TEST", test)
                    )
                };
                let actual = accepts(source("a"));
                let expected =
                    !(["string", "i32", "boolean"].contains(&ty) || optional && ty == "V");
                assert_eq!(actual, expected, "{ty} {optional} {body}");
                if !actual {
                    let errors = check_program(&[SourceFile::new("truth.ts", source("a"))])
                        .expect_err("negative cell");
                    let code = if !optional && ["i32", "boolean"].contains(&ty) {
                        subscript_compiler::diag::RuleCode::S011
                    } else {
                        subscript_compiler::diag::RuleCode::S100
                    };
                    assert!(errors.iter().any(|e| e.code == code), "{ty}: {errors:?}");
                    let control = source("a")
                        .replace(&parameter, if optional { "a?: A" } else { "a: A | null" });
                    assert!(accepts(control), "positive control: {ty} {body}");
                }
                assert!(accepts(source(&comparison)), "written control: {ty} {body}");
            }
        }
    }
    eprintln!("nullable truth matrix: {:?}", start.elapsed());
}

#[test]
fn write_ends_the_fact_in_both_forms() {
    for test in ["h.a", "h.a !== null"] {
        let source = |write: &str| {
            format!("class A {{ x: i32 = 1; }} class H {{ a: A | null = null; }} function f(h: H): i32 {{ if ({test}) {{ {write} return h.a.x; }} return 0; }}")
        };
        assert!(accepts(source("")));
        assert!(!accepts(source("h.a = null;")));
    }
}

#[test]
fn rejected_scalar_tests_show_both_alternatives() {
    for (parameter, absence, value) in [
        ("s: string | null", "s !== null", "s !== \"\""),
        ("n?: i32", "n !== undefined", "n !== 0"),
    ] {
        let name = if parameter.starts_with('s') { "s" } else { "n" };
        let errors = check_program(&[SourceFile::new(
            "truth.ts",
            format!("function f({parameter}): void {{ if ({name}) {{}} }}"),
        )])
        .expect_err("scalar truth test");
        let example = errors
            .iter()
            .find_map(|error| error.example)
            .expect("two tests");
        assert!(example.subscript.contains(absence));
        assert!(example.subscript.contains(value));
    }
}

#[test]
fn nested_statement_left_operand_is_a_test() {
    assert!(accepts(
        "class A { x: i32 = 1; } function f(a: A | null): void { (a && a.x > 0) && print(\"x\"); }"
            .into()
    ));
}

#[test]
fn absence_and_positive_type_list_are_required() {
    for (declaration, parameter, control) in [
        ("class A { x: i32 = 1; }", "a: A", "a.x > 0"),
        ("type Tag = \"\" | \"yes\";", "a: Tag | null", "a !== null"),
        ("type Tag = \"\" | \"yes\";", "a?: Tag", "a !== undefined"),
    ] {
        let source = |test: &str| {
            format!("{declaration} function f({parameter}): void {{ if ({test}) {{}} }}")
        };
        let errors =
            check_program(&[SourceFile::new("truth.ts", source("a"))]).expect_err("truth test");
        assert!(errors
            .iter()
            .any(|e| e.code == subscript_compiler::diag::RuleCode::S100));
        assert!(accepts(source(control)), "{parameter}");
    }
}

#[test]
fn facts_preserve_truth_tests() {
    for body in [
        "if (!h.a) { h.a = new A(); } if (TEST) { return h.a.x; } return 0;",
        "if (!a) { return 0; } return TEST ? a.x : 2;",
        "const z: A | null = new A(); if (TEST) { return z.x; } return 0;",
        "if (a && TEST) { return a.x; } return 0;",
        "if (a) { if (TEST) { return a.x; } } return 0;",
    ] {
        let operand = if body.contains("h.a =") {
            "h.a"
        } else if body.contains("const z") {
            "z"
        } else {
            "a"
        };
        for test in [operand.to_string(), format!("{operand} !== null")] {
            let source = format!("class A {{ x: i32 = 1; }} class H {{ a: A | null = null; }} function f(a: A | null, h: H): i32 {{ {} }}", body.replace("TEST", &test));
            assert!(accepts(source), "{body}: {test}");
        }
    }
}

#[test]
fn generic_bodies_use_the_present_value() {
    for (declaration, call) in [
        ("function f<T>(a: T | null, b: T): T { return TEST ? a : b; }", "f<A>(new A(), new A());"),
        ("class G<T> { a: T | null = null; f(b: T): T { if (TEST) { return this.a; } return b; } }", "new G<A>().f(new A());"),
        ("class M { f<T>(a: T | null, b: T): T { if (TEST) { return a; } return b; } }", "new M().f<A>(new A(), new A());"),
        ("function f<T extends A>(a: T | null, b: T): T { if (TEST) { return a; } return b; }", "f<A>(new A(), new A());"),
        ("interface I { get(): i32; } function f<T extends I>(a: T | null, b: T): T { if (TEST) { return a; } return b; }", "f<A>(new A(), new A());"),
        ("function f<T>(xs: T[], b: T): T { const a = xs.pop(); if (TEST) { return a; } return b; }", "f<A>([new A()], new A());"),
        ("function f<T>(xs: T[], b: T): T { const a = xs.find((x: T): boolean => true); if (TEST) { return a; } return b; }", "f<A>([new A()], new A());"),
        ("function f<T>(m: Map<string, T>, b: T): T { const a = m.get(\"x\"); if (TEST) { return a; } return b; }", "f<A>(new Map<string, A>(), new A());"),
    ] {
        let operand = if declaration.starts_with("class G") { "this.a" } else { "a" };
        let absence = if declaration.contains("const a") { "undefined" } else { "null" };
        for test in [operand.to_string(), format!("{operand} !== {absence}")] {
            let source = format!("class A {} {{ x: i32 = 1; get(): i32 {{ return this.x; }} }} {} {call}", if declaration.starts_with("interface") { "implements I" } else { "" }, declaration.replace("TEST", &test));
            let result = check_program(&[SourceFile::new("truth.ts", source)]);
            assert!(result.is_ok(), "{declaration}: {test}: {:?}", result.err());
        }
        if !declaration.contains("extends") {
            let source = |test: &str| format!("class A {{ x: i32 = 1; }} {} {}", declaration.replace("TEST", test), call.replace("<A>", "<string>").replace("new A()", "\"x\"").replace("Map<string, A>", "Map<string, string>"));
            let errors = check_program(&[SourceFile::new("truth.ts", source(operand))]).expect_err("scalar truth test");
            assert!(errors.iter().any(|e| e.code == subscript_compiler::diag::RuleCode::S100), "{errors:?}");
            assert!(accepts(source(&format!("{operand} !== {absence}"))), "written scalar control: {declaration}");
        }
    }
}

#[test]
fn optional_diagnostics_name_only_the_test_operand() {
    for (body, alternative) in [("if (n > 0) {}", false), ("n && print(\"x\");", true)] {
        let errors = check_program(&[SourceFile::new(
            "truth.ts",
            format!("function f(n?: i32): void {{ {body} }}"),
        )])
        .expect_err("optional scalar");
        assert_eq!(
            errors
                .iter()
                .any(|e| e.example.is_some_and(|x| x.subscript.contains("n !== 0"))),
            alternative,
            "{errors:?}"
        );
    }
    for parameter in ["t: Tag | null", "t?: Tag"] {
        let errors = check_program(&[SourceFile::new(
            "truth.ts",
            format!("type Tag = \"\" | \"yes\"; function f({parameter}): void {{ if (t) {{}} }}"),
        )])
        .expect_err("alias test");
        let absence = if parameter.contains('?') {
            "undefined"
        } else {
            "null"
        };
        assert!(errors.iter().any(|e| e
            .example
            .is_some_and(|x| x.subscript.contains(&format!("t !== {absence}")))));
    }
}

#[test]
fn a_generic_definition_needs_no_instance() {
    for test in ["a", "a !== null"] {
        assert!(accepts(format!(
            "function f<T>(a: T | null, b: T): T {{ if ({test}) {{ return a; }} return b; }}"
        )));
    }
    for test in ["a", "a !== undefined"] {
        assert!(accepts(format!("function f<T>(xs: T[], b: T): T {{ const a = xs.pop(); if ({test}) {{ return a; }} return b; }}")));
    }
}

/// Pin diagnostics remain on descriptor reads, narrowed scalars, and value uses.
#[test]
fn pin_diagnostics_keep_their_places() {
    for (source, expected) in [
        ("@Descriptor class D { on?: boolean = true; } function vd(): void {} function f(d: D): void { d.on && vd(); }", "member `on` of `D`: tsc reads `boolean | undefined` here; read the member with `??` into a local; for a value member, store the local back; for a binding pattern, name the member in an expression"),
        ("@Descriptor class D { v?: i32 = 1; } function vd(): void {} function f(d: D): void { d.v || vd(); }", "logical operators require booleans, got `i32`"),
        ("function f(s: string | null): void { if (s === null) { return; } if (s) {} }", "condition must be boolean, got `string`"),
    ] {
        let errors = check_program(&[SourceFile::new("truth.ts", source)]).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].message, expected);
    }
    for (decl, parameter, name, ty) in [
        ("", "s: string | null", "s", "string | null"),
        ("", "s?: string", "s", "string | undefined"),
        (
            "type Tag = \"\" | \"yes\";",
            "s: Tag | null",
            "s",
            "Tag | null",
        ),
        (
            "type Tag = \"\" | \"yes\";",
            "s?: Tag",
            "s",
            "Tag | undefined",
        ),
        ("", "n?: i32", "n", "i32 | undefined"),
    ] {
        for tail in ["&& true", "|| 3"] {
            let errors = check_program(&[SourceFile::new(
                "truth.ts",
                format!("{decl} function f({parameter}): void {{ const q = {name} {tail}; }}"),
            )])
            .unwrap_err();
            assert!(errors.iter().any(|e| e.message == if name == "n" { "`n` is an optional parameter, so a read needs the presence fact; read it where `n !== undefined` holds".to_owned() } else { format!("logical operators require booleans, got `{ty}`") }), "{errors:?}");
            assert!(
                errors.iter().all(|e| e.example.is_none_or(|x| !x
                    .subscript
                    .contains("function f(s:")
                    && !x.subscript.contains("function f(t:")
                    && !x.subscript.contains("n !== undefined && n !== 0"))),
                "{errors:?}"
            );
        }
    }
}

#[test]
fn statement_scalar_tests_show_the_value_alternative() {
    for (parameter, name, value_test) in [
        ("n?: i32", "n", "n !== 0"),
        ("s?: string", "s", "s !== \"\""),
    ] {
        for operator in ["&&", "||"] {
            let errors = check_program(&[SourceFile::new(
                "truth.ts",
                format!("function f({parameter}): void {{ {name} {operator} print(\"x\"); }}"),
            )])
            .unwrap_err();
            assert!(
                errors
                    .iter()
                    .any(|e| e.example.is_some_and(|x| x.subscript.contains(value_test))),
                "{errors:?}"
            );
        }
    }
}
