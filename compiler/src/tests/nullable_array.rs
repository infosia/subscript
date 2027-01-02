//! A nullable array (`specs/blocks/compiler.md` §217).

use super::*;
use crate::divergence::Divergence;

fn main_with(prelude: &str) -> String {
    format!("{prelude}\nexport function main(): void {{}}\n")
}

fn mirror(declaration: &str) -> Result<hir::Module, Vec<Diagnostic>> {
    check_program(&[
        SourceFile::ambient("mirror.d.ts", format!("{declaration}\n")),
        SourceFile::entry("main.ts", "export function main(): void {}\n"),
    ])
}

#[test]
fn rule_1_accepts_an_array_of_each_element_that_holds_no_counted_value() {
    let source = main_with(
        "class P { x: i32 = 1; }\n\
         function a(x: i32[] | null): void {}\n\
         function b(x: P[] | null): void {}\n\
         function c(x: P[][] | null): void {}\n\
         function d(x: Map<string, Promise<void>>[] | null): void {}",
    );
    assert!(check_one(&source).is_ok());
}

#[test]
fn rule_1a_a_nullable_array_is_a_literal_context() {
    let source = "class C { x: i32 = 1; }\n\
                  @ValueType\nclass V { x: i32 = 1; }\n\
                  type L = \"a\" | \"b\";\n\
                  function takes(x: f64[] | null): void {}\n\
                  function gives(): f64[] | null { return [1, 2]; }\n\
                  export function main(): void {\n\
                  \x20 const base: f64[] = [1];\n\
                  \x20 const a: f64[] | null = [1, 2];\n\
                  \x20 const b: f64[] | null = [];\n\
                  \x20 const c: (C | null)[] | null = [new C(), null];\n\
                  \x20 const d: (i32[] | null)[] | null = [[1], null];\n\
                  \x20 const e: L[] | null = [\"a\", \"b\"];\n\
                  \x20 const f: f64[] | null = [...base, 1];\n\
                  \x20 const g: V[] | null = [new V()];\n\
                  \x20 const map = new Map<string, f64[] | null>();\n\
                  \x20 map.set(\"a\", [1, 2]);\n\
                  \x20 const rows: (f64[] | null)[] = [];\n\
                  \x20 rows.push([1, 2]);\n\
                  \x20 rows[0] = [3];\n\
                  \x20 takes([1]);\n\
                  \x20 takes([]);\n\
                  }\n";
    let module = check_one(source);
    assert!(module.is_ok(), "{:?}", module.err());
    // Control: the element type of the context still applies.
    let diagnostics =
        check_one(&main_with("const a: f64[] | null = [\"x\"];")).expect_err("a string element");
    assert_eq!(diagnostics[0].code, RuleCode::S100, "{diagnostics:?}");
}

#[test]
fn rule_2_rejects_a_counted_element_at_each_depth() {
    for form in [
        "Promise<void>[]",
        "Promise<i32>[]",
        "Promise<void>[][]",
        "FixedArray<Promise<void>, 2>[]",
        "Generator<i32>[]",
    ] {
        let source = main_with(&format!("function f(x: {form} | null): void {{}}"));
        let diagnostics = check_one(&source).expect_err(form);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(diagnostics[0].code, RuleCode::S011, "{form}");
        assert_eq!(
            diagnostics[0].message,
            format!(
                "unions are limited to `Ref | null`, the `V | null` of a value class `V`, and the `A | null` of a string-literal alias `A`; `{form} | null` is none of these"
            )
        );
        assert_eq!(
            diagnostics[0].divergence,
            Some(Divergence::NullableNonReference)
        );
    }
    // Controls: an uncounted element is accepted, and a class and a `Map` own
    // their values, so an array of either is not a counted owner.
    for form in ["P[]", "Map<string, Promise<i32>>[]", "J[]"] {
        let source = main_with(&format!(
            "class P {{ x: i32 = 1; }}\n\
             class J {{ p: Promise<i32>; constructor(p: Promise<i32>) {{ this.p = p; }} }}\n\
             function f(x: {form} | null): void {{}}"
        ));
        let result = check_one(&source);
        assert!(result.is_ok(), "{form}: {:?}", result.err());
    }
}

#[test]
fn rule_2a_map_get_on_a_counted_array_names_get_or() {
    let template = "function f(table: Map<string, VALUE>): void { EXPRESSION; }\n\
                    export function main(): void {}\n";
    let program = |value: &str, expression: &str| {
        template
            .replace("VALUE", value)
            .replace("EXPRESSION", expression)
    };
    let diagnostics =
        check_one(&program("Promise<i32>[]", "table.get(\"a\")")).expect_err("a counted value");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].code, RuleCode::S014);
    assert!(
        diagnostics[0].message.contains("use `getOr`"),
        "{diagnostics:?}"
    );
    assert_eq!(
        diagnostics[0].divergence,
        Some(Divergence::MapNonNullableGet)
    );
    // Controls: `getOr` on the same map, and `get` on an uncounted array.
    let fallback = "const empty: Promise<i32>[] = []; table.getOr(\"a\", empty)";
    let accepted = check_one(&program("Promise<i32>[]", fallback));
    assert!(accepted.is_ok(), "{:?}", accepted.err());
    let accepted = check_one(&program("i32[]", "table.get(\"a\")"));
    assert!(accepted.is_ok(), "{:?}", accepted.err());
}

#[test]
fn rule_2_reads_the_instance_of_a_type_parameter() {
    let template = "function f<T>(x: T[] | null): i32 { return x?.length ?? -1; }\n\
                    export function main(): void { print(`${f<ELEMENT>(null)}`); }\n";
    let diagnostics =
        check_one(&template.replace("ELEMENT", "Promise<void>")).expect_err("a counted instance");
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].code, RuleCode::S011);
    assert_eq!(
        diagnostics[0].message,
        "unions are limited to `Ref | null`, the `V | null` of a value class `V`, and the `A | null` of a string-literal alias `A`; `Promise<void>[] | null` is none of these"
    );
    // Control: an uncounted instance of the same template is accepted.
    assert!(check_one(&template.replace("ELEMENT", "i32")).is_ok());

    let boxed = "class Box<T> { v: T; constructor(v: T) { this.v = v; } }\n\
                 export function main(): void { const b = new Box<ELEMENT | null>(null); }\n";
    let diagnostics = check_one(&boxed.replace("ELEMENT", "Promise<void>[]"))
        .expect_err("a counted type argument");
    assert_eq!(diagnostics[0].code, RuleCode::S011);
    assert!(check_one(&boxed.replace("ELEMENT", "i32[]")).is_ok());
}

#[test]
fn rule_3_rejects_each_mirror_declaration() {
    let header = "// @subscript-c-header include=\"x.h\"\n";
    for (declaration, name, ty) in [
        (
            "declare function f(a: i32[] | null): void;",
            "f.a",
            "i32[] | null",
        ),
        ("declare function f(): i32[] | null;", "f", "i32[] | null"),
        (
            "declare class C { a: i32[] | null; constructor(a: i32[] | null); }",
            "C.a",
            "i32[] | null",
        ),
        (
            "declare class C { x: i32; constructor(a: i32[] | null); }",
            "C.constructor.a",
            "i32[] | null",
        ),
        (
            "declare class C { x: i32; constructor(x: i32); m(a: i32[] | null): void; }",
            "C.m.a",
            "i32[] | null",
        ),
        (
            "// @subscript-c-callback typedef=\"Cb\" aggregate=\"SubStringView\" data=\"data\" len=\"len\"\ntype Cb = (a: i32[] | null) => void;",
            "Cb",
            "(i32[] | null) => void",
        ),
        ("type A = i32[] | null;", "A", "i32[] | null"),
        (
            "declare function f(a: FixedArray<i32[] | null, 2>): void;",
            "f.a",
            "FixedArray<i32[] | null, 2>",
        ),
    ] {
        let diagnostics = mirror(&format!("{header}{declaration}")).expect_err(declaration);
        let expected = format!(
            "mirror `mirror.d.ts` declaration `{name}` has `{ty}`; the C ABI gives a nullable array or string no layout"
        );
        let found = diagnostics
            .iter()
            .find(|diagnostic| diagnostic.message == expected)
            .unwrap_or_else(|| panic!("{declaration}: {diagnostics:?}"));
        assert_eq!(found.code, RuleCode::S100, "{declaration}");
    }
    // Control: a nullable boundary pointer in the same position is accepted.
    assert!(mirror(&format!(
        "{header}declare class C {{ x: i32; constructor(x: i32); }}\n\
         declare function f(a: C | null): void;"
    ))
    .is_ok());
}

#[test]
fn rule_4_json_reads_the_array_element() {
    let stringify = "class D { a: ELEMENT[] | null = null; }\n\
                     export function main(): void { print(JSON.stringify(new D())); }\n";
    assert!(check_one(&stringify.replace("ELEMENT", "i32")).is_ok());
    let diagnostics = check_one(&stringify.replace("ELEMENT", "RegExp"))
        .expect_err("the element is outside the JSON types");
    assert_eq!(diagnostics[0].code, RuleCode::S014, "{diagnostics:?}");
}

#[test]
fn rule_4_a_worker_message_field_stays_rejected() {
    let diagnostics = check_one(
        "class M { a: i32[] | null = null; }\n\
         function echo(inbox: Inbox<M>, outbox: Outbox<M>): void {}\n\
         export function main(): void { const w: Worker<M, M> = Worker.spawn(echo); }\n",
    )
    .expect_err("a nullable array is not transferable");
    assert_eq!(
        diagnostics[0].message,
        "message class `M` is not transferable: innermost field `M.a` has non-transferable type `i32[] | null`"
    );
}

#[test]
fn rule_5_an_unnarrowed_read_stays_rejected() {
    let body = |statement: &str| {
        format!("function f(a: i32[] | null): void {{ {statement} }}\nexport function main(): void {{}}\n")
    };
    for statement in ["const n = a.length;", "const n = a[0];", "a.push(1);"] {
        let diagnostics = check_one(&body(statement)).expect_err(statement);
        assert_eq!(diagnostics[0].code, RuleCode::S011, "{statement}");
        assert_eq!(
            diagnostics[0].message,
            "`i32[] | null` may be null here; narrow with a null check first"
        );
    }
    let diagnostics = check_one(&body("for (const x of a) {}")).expect_err("for of");
    assert_eq!(diagnostics[0].code, RuleCode::S014);
    // Control: the same read after a null test is accepted.
    assert!(check_one(&body("if (a !== null) { const n = a.length; }")).is_ok());
}

#[test]
fn rule_5_optional_index_and_assertion_keep_the_class_text() {
    let body = |target: &str, read: &str| {
        format!(
            "class C {{ x: i32 = 1; }}\n\
             function f(a: {target} | null): void {{ const y = {read}; }}\n\
             export function main(): void {{}}\n"
        )
    };
    for target in ["i32[]", "C[]"] {
        let diagnostics = check_one(&body(target, "a?.[0] ?? a")).expect_err("optional index");
        assert_eq!(
            diagnostics[0].message,
            "an optional chain cannot use `?.[i]`; narrow the receiver and use `[i]`"
        );
    }
    for target in ["i32[]", "C"] {
        let diagnostics = check_one(&body(target, "a!")).expect_err("assertion");
        assert_eq!(diagnostics[0].code, RuleCode::S100, "{diagnostics:?}");
        assert_eq!(
            diagnostics[0].message,
            "the `!` assertion is not in the decided surface; narrow with a null check"
        );
    }
}

#[test]
fn rule_6_only_a_null_test_compares_a_nullable_array() {
    let body = |test: &str| {
        format!(
            "function f(a: i32[] | null, b: i32[] | null): boolean {{ return {test}; }}\n\
             export function main(): void {{}}\n"
        )
    };
    let diagnostics = check_one(&body("a === b")).expect_err("two arrays");
    assert_eq!(diagnostics[0].code, RuleCode::S100);
    assert!(check_one(&body("a === null")).is_ok());
}

#[test]
fn value_class_nullable_forms_and_retained_rejections() {
    let prefix = "@ValueType class V { x: i32 = 1; }\n";
    let control = format!("{prefix} function f(x: V | null): V | null {{ return x; }} export function main(): void {{}} ");
    assert!(check_one(&control).is_ok());
    for (body, control) in [
        (
            "@ValueType class W { x: V | null = null; }",
            "class W { x: V | null = null; }",
        ),
        (
            "function f(a: V | null, b: V | null): boolean { return a === b; }",
            "function f(a: V | null, b: V | null): boolean { return a === null; }",
        ),
        (
            "function f(a: V | null): string { return `${a}`; }",
            "function f(a: V | null): string { return `${a?.x ?? 0}`; }",
        ),
        (
            "export function f(a: V | null): void {}",
            "export function f(a: i32): void {}",
        ),
    ] {
        assert!(check_one(&format!(
            "{prefix}{control} export function main(): void {{}} "
        ))
        .is_ok());
        let diagnostics = check_one(&format!(
            "{prefix}{body} export function main(): void {{}} "
        ))
        .expect_err(body);
        assert_eq!(diagnostics[0].code, RuleCode::S100, "{diagnostics:?}");
        let text = if body.contains("class W") {
            "field"
        } else if body.contains("===") {
            "operator `===`"
        } else if body.contains("string") {
            "interpol"
        } else {
            "host"
        };
        assert!(diagnostics[0].message.contains(text), "{diagnostics:?}");
    }
    // §409 rule 1: the value-class form named by S011 checks.
    let error = check_one("function f(x: i32 | null): void {} export function main(): void {}")
        .unwrap_err();
    assert_eq!(error[0].code, RuleCode::S011);
    assert!(error
        .iter()
        .any(|d| d.message.contains("the `V | null` of a value class `V`")));
}

#[test]
fn nullable_value_searches_name_and_check_the_field_loop() {
    for method in ["includes", "indexOf", "lastIndexOf"] {
        let source = format!("@ValueType class V {{ x: i32 = 1; }} function f(xs: (V | null)[], v: V): void {{ xs.{method}(v); }} export function main(): void {{}}");
        let diagnostics = check_one(&source).expect_err(method);
        assert_eq!(diagnostics[0].code, RuleCode::S100);
        assert_eq!(diagnostics[0].message, format!("`{method}` on `V | null` elements compares box references, like `===` on two `V | null` operands; use a loop with a null test and a field comparison"));
        let boundary = source.replace("@ValueType class V { x: i32 = 1; }", "");
        let diagnostics_boundary = check_program(&[
            SourceFile::ambient("mirror.d.ts", "// @subscript-c-header include=\"x.h\"\ndeclare class V { x: i32; constructor(x: i32); }"),
            SourceFile::entry("main.ts", boundary),
        ]).expect_err("boundary value search");
        assert_eq!(diagnostics_boundary[0].code, diagnostics[0].code);
        assert_eq!(diagnostics_boundary[0].message, diagnostics[0].message);
        let example = diagnostics[0].example.expect("field loop example");
        assert!(check_one(&format!(
            "{} export function main(): void {{}}",
            example.subscript
        ))
        .is_ok());
        assert!(check_one(
            &source
                .replace("(V | null)[]", "i32[]")
                .replace("v: V", "v: i32")
        )
        .is_ok());
    }
}

#[test]
fn undefined_element_search_results_and_null_controls() {
    for method in ["get", "find", "findLast"] {
        for (ty, decl) in [
            ("A", "class A { n: i32 = 1; }"),
            ("string", ""),
            ("V", "@ValueType class V { n: i32 = 1; }"),
        ] {
            for absence in ["undefined", "null"] {
                let search = if method == "get" {
                    format!("function f(m: Map<string, {ty} | {absence}>): {ty} | {absence} {{ return m.get(\"a\"); }}")
                } else {
                    format!("function f(xs: ({ty} | {absence})[]): {ty} | {absence} {{ return xs.{method}((x) => true); }}")
                };
                let source = format!("{decl} {search} export function main(): void {{}}");
                let result = check_one(&source);
                if absence == "undefined" {
                    result.expect(&source);
                } else {
                    let diagnostics = result.expect_err(&source);
                    assert_eq!(diagnostics[0].code, RuleCode::S014);
                    assert!(diagnostics[0].message.contains(if method == "get" {
                        "or `Map<K, V | undefined>`"
                    } else {
                        "or `(T | undefined)[]`"
                    }));
                    let example = diagnostics[0]
                        .example
                        .copied()
                        .unwrap_or(Divergence::NullableElementSearch.entry());
                    check_one(&format!(
                        "{} export function main(): void {{}}",
                        example.subscript
                    ))
                    .expect("legal correction");
                }
            }
        }
    }
}

#[test]
fn generic_search_undefined_binding() {
    for search in [
        "return xs.find((x: T): boolean => true);",
        "return xs.findLast((x: T): boolean => true);",
        "const m = new Map<string, T>(); m.set(\"a\", xs[0]); return m.get(\"a\");",
    ] {
        for (ty, decl, value) in [
            ("A", "class A { n: i32 = 1; }", "new A()"),
            ("string", "", "\"word\""),
            ("V", "@ValueType class V { n: i32 = 1; }", "new V()"),
        ] {
            let source = format!("{decl} function first<T>(xs: T[]): T | undefined {{ {search} }} export function main(): void {{ const xs: ({ty} | undefined)[] = [{value}]; const a: {ty} | undefined = first(xs); print(`${{a === undefined}}`); }}");
            check_one(&source).expect("generic undefined binding");
            let errors = check_one(&source.replace(
                &format!("const a: {ty} | undefined"),
                &format!("const a: {ty}"),
            ))
            .expect_err("result retains absence");
            assert!(
                errors
                    .iter()
                    .any(|d| matches!(d.code, RuleCode::S005 | RuleCode::S100)),
                "{errors:?}"
            );
            let errors = check_one(&source.replace("| undefined)[]", "| null)[]"))
                .expect_err("null control");
            assert!(
                errors.iter().any(|d| d.code == RuleCode::S014),
                "{errors:?}"
            );
        }
    }
}

#[test]
fn alias_null_search_keeps_legal_correction() {
    for (call, replacement) in [
        ("m.get(\"x\")", "`has(key) and getOr`"),
        ("xs.find((x: S | null): boolean => true)", "`findIndex`"),
        (
            "xs.findLast((x: S | null): boolean => true)",
            "`findLastIndex`",
        ),
    ] {
        let source = format!("type S = \"a\" | \"b\"; export function main(): void {{ const m = new Map<string, S | null>(); const xs: (S | null)[] = [null]; {call}; }}");
        let errors = check_one(&source).expect_err("null search");
        assert!(errors[0].message.ends_with(&format!(
            "use {replacement} ({})",
            if call.starts_with("m.") { "Q24" } else { "Q22" }
        )));
        let example = errors[0].example.expect("example");
        assert!(!example.why.contains("Use the `undefined` spelling"));
        check_one(&format!(
            "{} export function main(): void {{}}",
            example.subscript
        ))
        .expect("legal correction");
    }
}
