use super::check_one;

// §455.2: small checker programs; expected cost below 0.5 s, no execution or I/O.
#[test]
fn undefined_storage_positions_and_controls() {
    let rows = [
        ("class H { f: A | undefined; }", true),
        ("class H { static f: A | undefined = undefined; }", true),
        ("class H { constructor(public f: A | undefined) {} }", true),
        ("function g(a: A | undefined): void {}", true),
        ("let g: A | undefined = undefined;", true),
        ("class H { f = gu(); }", true),
        ("let g = gu();", true),
        (
            "class H { f: A | undefined; g(a: A | undefined): A | undefined { return a; } }",
            true,
        ),
        (
            "class H { f: A | undefined; } function g(): void { const h = new H(); h.f = null; }",
            false,
        ),
        (
            "function g(a: A | undefined): void {} function h(): void { g(); }",
            false,
        ),
        (
            "function g(a: A | undefined): void {} function h(): void { const f = g; }",
            true,
        ),
        ("class H { f?: A; }", false),
        (
            "class H { get f(): A | undefined { return undefined; } }",
            true,
        ),
        ("const f = (a: A | undefined): void => {};", true),
        ("class H { static f: A | undefined; }", false),
        ("type F = (a: A | undefined) => void;", true),
        ("function g(a: A | undefined = undefined): void {}", false),
        ("class H { set f(a: A | undefined) {} }", false),
    ];
    for (body, accepted) in rows {
        let source = format!("class A {{ x: i32 = 1; }} function gu(): A | undefined {{ return undefined; }} {body} export function main(): void {{}} ");
        if accepted {
            assert!(check_one(&source).is_ok(), "{body}");
        } else {
            let code = if body.contains("h.f = null")
                || body.contains("g();")
                || body.contains("static f:")
                || body.contains("set f(")
            {
                "S100"
            } else {
                "S012"
            };
            let errors = check_one(&source).expect_err("rejecting position");
            assert!(
                errors.iter().any(|error| error.code.as_str() == code),
                "{body}: {errors:?}"
            );
            let control = body
                .replace("h.f = null", "h.f = new A()")
                .replace("g();", "g(undefined);")
                .replace("const f = g;", "g(undefined);")
                .replace("f?: A", "f: A | undefined")
                .replace("get f(): A | undefined", "get f(): A | null")
                .replace("return undefined;", "return null;")
                .replace("(a: A | undefined): void =>", "(a: A | null): void =>")
                .replace(
                    "static f: A | undefined;",
                    "static f: A | undefined = undefined;",
                )
                .replace("type F = (a: A | undefined)", "type F = (a: A | null)")
                .replace("a: A | undefined = undefined", "a: A | null = null")
                .replace(
                    "set f(a: A | undefined)",
                    "get f(): A | null { return null; } set f(a: A | null)",
                );
            let control =
                format!("class A {{ x: i32 = 1; }} {control} export function main(): void {{}}");
            assert!(
                check_one(&control).is_ok(),
                "{control}: {:?}",
                check_one(&control)
            );
        }
        if accepted {
            // §455.1 rule 4: only an uninitialized instance field changes verdict.
            let null_accepted = !body.contains("f: A | undefined;");
            assert_eq!(
                check_one(&source.replace("undefined", "null")).is_ok(),
                null_accepted,
                "null control: {body}"
            );
        }
    }
    let errors = check_one(
        "class A { x: i32 = 1; } class H { f: A | null; } export function main(): void {}",
    )
    .expect_err("null field needs an initializer");
    assert!(errors.iter().any(|error| error.code.as_str() == "S100"));
    assert!(check_one(
        "class A { x: i32 = 1; } class H { f: A | null = null; } export function main(): void {}"
    )
    .is_ok());
}

// §455.1 rule 7: each JSON failure must be one diagnostic; below 0.5 s.
#[test]
fn undefined_storage_json_and_null_controls() {
    for action in [
        "JSON.stringify(new H())",
        "JSON.parse<H>(\"{}\")",
        "JSON.stringify([new H()])",
        "JSON.stringify(new W())",
        "JSON.parse<W>(\"{}\")",
    ] {
        let source = format!("class A {{ x: i32 = 1; }} class H {{ f: A | undefined = undefined; }} class W {{ h: H = new H(); }} export function main(): void {{ {action}; }}");
        let diagnostics = check_one(&source).unwrap_err();
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        if action.contains("parse") {
            assert_eq!(diagnostics[0].code.as_str(), "S012");
            assert!(diagnostics[0].message.contains("null` of the text"));
        } else {
            assert_eq!(diagnostics[0].code.as_str(), "S014");
            assert!(diagnostics[0].message.contains("f: A | null = null"));
        }
        assert!(check_one(&source.replace("undefined", "null")).is_ok());
    }
}

// §455.2: exported storage is legal in a library; entry exports keep §30.
// Four checker calls; expected cost below 0.5 s.
#[test]
fn undefined_exported_storage_has_null_control_verdicts() {
    use crate::{check_program, SourceFile};
    for spelling in ["null", "undefined"] {
        let lib =
            format!("export class A {{ x: i32 = 7; }} export let g: A | {spelling} = new A();");
        assert!(check_program(&[
            SourceFile::new("lib.ts", &lib),
            SourceFile::entry("main.ts", "import { g } from './lib'; export function main(): void { print(`${g?.x ?? 0}`); }"),
        ]).is_ok());
        assert!(check_program(&[SourceFile::entry("main.ts", &lib)]).is_err());
    }
}

// §455.1 rules 1, 5a and 10: annotation identity across call contexts.
// Bounded in-memory checker matrix; expected cost below two seconds.
#[test]
fn undefined_annotation_identity_across_inferred_calls() {
    let rows = [
        ("function f<T>(a: T | undefined): T { return must(a); }", "f(gu())", "f<A>(gu())"),
        ("class H { f<T>(a: T | undefined): T { return must(a); } }", "new H().f(gu())", "new H().f<A>(gu())"),
        ("class H { static f<T>(a: T | undefined): T { return must(a); } }", "H.f(gu())", "H.f<A>(gu())"),
        ("class H<T> { a: T; constructor(a: T | undefined) { this.a = must(a); } }", "new H(gu()).a", "new H<A>(gu()).a"),
        ("class H<T> { constructor(public a: T | undefined) {} }", "must(new H(gu()).a)", "must(new H<A>(gu()).a)"),
        ("interface I { f(a: A | undefined): A; } function invoke<U extends I>(v: U, a: A | undefined): A { return v.f(a); } class H implements I { f(a: A | undefined): A { return must(a); } }", "invoke(new H(), gu())", "invoke<H>(new H(), gu())"),
        ("class H<T> { a: T | undefined; constructor(a: T) { this.a = a; } }", "must(new H(new A()).a)", "must(new H<A>(new A()).a)"),
        ("async function f<T>(a: T | undefined): Promise<T> { return must(a); }", "await f(gu())", "await f<A>(gu())"),
    ];
    for (declaration, inferred, explicit) in rows {
        for expression in [inferred, explicit] {
            for context in [
                format!("const t = {expression};"),
                format!("const t: A = {expression};"),
                format!("take({expression});"),
                format!("const t: A = true ? {expression} : new A();"),
                format!("print(`${{({expression}).x}}`);"),
                format!("async function result(): Promise<A> {{ return {expression}; }}"),
            ] {
                let source = format!("class A {{ x: i32 = 1; }} function gu(): A | undefined {{ return new A(); }} function must<T>(a: T | undefined): T {{ if (a === undefined) {{ throw new Error(\"none\"); }} return a; }} function take(a: A): void {{}} {declaration} {{ let local: A | undefined = new A(); if (local) {{ print(`${{local.x}}`); }} }} export async function main(): Promise<void> {{ {context} }}");
                assert!(
                    check_one(&source).is_ok(),
                    "{declaration}: {context}: {:?}",
                    check_one(&source)
                );
            }
        }
    }
}

// §455.1 rule 5a: no candidate from the token; six in-memory checks, <0.5 s.
#[test]
fn undefined_inferred_token_and_controls() {
    let prefix = "class A { x: i32 = 1; } class Nd<T> { constructor(public v: T, public next: Nd<T> | undefined) {} } function pick<T>(a: T | undefined, b: T): T { return b; }";
    for body in [
        "const n = new Nd(\"a\", undefined);",
        "const a = pick(undefined, new A());",
    ] {
        let source = format!("{prefix} export function main(): void {{ {body} }}");
        assert!(check_one(&source).is_ok(), "{:?}", check_one(&source));
        assert!(check_one(&source.replace("undefined", "null")).is_ok());
    }
    for body in ["function f<T>(a: T | undefined): void {} export function main(): void { f(undefined); }", "function f<T>(a: T, b: T): void {} export function main(): void { f(undefined, new A()); }"] {
        let errors = check_one(&format!("class A {{ x: i32 = 1; }} {body}")).expect_err("inference control");
        assert!(errors.iter().any(|error| matches!(error.code.as_str(), "S012" | "S100")), "{errors:?}");
    }
}

// §455.1 rule 6: direct calls and function values accepted; invalid uses S100; <0.5 s.
#[test]
fn undefined_method_and_generic_function_values() {
    for (declaration, read, call) in [
        (
            "class H { m(a: A | undefined): void {} }",
            "new H().m",
            "new H().m(undefined)",
        ),
        (
            "class H { static m(a: A | undefined): void {} }",
            "H.m",
            "H.m(undefined)",
        ),
        (
            "function f<T>(a: T | undefined): void {}",
            "f",
            "f<A>(undefined)",
        ),
    ] {
        let source = |body: &str| {
            format!("class A {{ x: i32 = 1; }} {declaration} export function main(): void {{ {body}; }}")
        };
        let result = check_one(&source(&format!("const value = {read}")));
        if read == "H.m" {
            assert!(result.is_ok(), "{result:?}");
        } else {
            assert!(result
                .unwrap_err()
                .iter()
                .any(|e| e.code.as_str() == "S100"));
        }
        assert!(check_one(&source(call)).is_ok());
    }
}

// §455.1 rule 9: corrective spelling and host parameter identity; <0.5 s.
#[test]
fn undefined_storage_diagnostic_corrections() {
    let prefix = "class A {x:i32=1;} ";
    let errors = check_one(&format!(
        "{prefix} function q(a?: A | undefined): void {{}} export function main():void{{}}"
    ))
    .expect_err("optional union");
    assert!(
        errors.iter().any(|error| error.code.as_str() == "S012"
            && error.message.contains("optional parameter `a`")),
        "{errors:?}"
    );
    assert!(errors
        .iter()
        .all(|error| !error.message.contains("null` absence")));
    assert!(check_one(&format!(
        "{prefix} function q(a?: A): void {{}} export function main():void{{}}"
    ))
    .is_ok());
    let errors = check_one(&format!("{prefix} export function tick(a: A | undefined): void {{}} export function main():void{{}}" )).expect_err("host entry");
    assert!(
        errors
            .iter()
            .any(|error| error.code.as_str() == "S012" && error.message.contains("parameter `a`")),
        "{errors:?}"
    );
}

// §455.1 rules 2 and 8: scalar causes and mirror controls; bounded checks <0.5 s.
#[test]
fn undefined_scalar_and_mirror_positions() {
    for body in [
        "let g: i32 | undefined = undefined;",
        "{ let g: i32 | undefined = undefined; }",
        "if (true) { let g: boolean | undefined = undefined; }",
    ] {
        let errors = check_one(&format!("{body} export function main(): void {{}}"))
            .expect_err("scalar annotation");
        assert_eq!(errors[0].code.as_str(), "S011", "{errors:?}");
    }
    for spelling in ["undefined", "null"] {
        for member in [
            format!("f: A | {spelling};"),
            format!("constructor(f: A | {spelling});"),
        ] {
            let declaration =
                format!("declare class A {{ x: i32; }} declare class H {{ {member} }}");
            let result = crate::check_program(&[
                crate::SourceFile::ambient("mirror.d.ts", declaration),
                crate::SourceFile::entry("main.ts", "export function main(): void {}"),
            ]);
            if spelling == "undefined" {
                let errors = result.expect_err("mirror annotation");
                assert!(
                    errors.iter().any(|e| e.code.as_str() == "S012"),
                    "{errors:?}"
                );
            } else {
                assert!(result.is_ok(), "{result:?}");
            }
        }
    }
}

// §458.1: imported annotations retain their identity; four checks <0.5 s.
#[test]
fn undefined_annotation_identity_in_second_module() {
    for call in ["f(gu())", "f<A>(gu())"] {
        for context in [
            format!("const a = {call};"),
            format!("const a: A = {call};"),
        ] {
            let lib = "export class A { x: i32 = 1; } export function gu(): A | undefined { return new A(); } export function f<T>(a: T | undefined): T { if (a === undefined) { throw new Error(\"none\"); } return a; }";
            let main = format!(
                "import {{ A, f, gu }} from './lib'; export function main(): void {{ {context} }}"
            );
            let result = crate::check_program(&[
                crate::SourceFile::new("lib.ts", lib),
                crate::SourceFile::entry("main.ts", &main),
            ]);
            assert!(result.is_ok(), "{main}: {result:?}");
        }
    }
}

// §455.1 rule 9: optional diagnostics preserve all union members; six checks <0.5 s.
#[test]
fn undefined_optional_diagnostic_controls() {
    for (parameter, code) in [
        ("b?: T | undefined", "S012"),
        ("b?: A | null | undefined", "S011"),
        ("b?: (A | undefined)", "S012"),
    ] {
        let errors = check_one(&format!("class A {{ x: i32 = 1; }} function f<T>({parameter}): void {{}} export function main(): void {{}}")).expect_err("optional annotation");
        assert_eq!(errors[0].code.as_str(), code, "{errors:?}");
        assert!(!errors[0].message.contains("write `b?:"), "{errors:?}");
        if code == "S012" {
            assert!(
                errors[0].message.contains("optional parameter `b`"),
                "{errors:?}"
            );
        }
    }
    assert!(check_one(
        "class A { x: i32 = 1; } function f(b?: A): void {} export function main(): void {}"
    )
    .is_ok());
    assert!(check_one("class A { x: i32 = 1; } function f(b: A | null = null): void {} export function main(): void {}").is_ok());
    let errors = check_one("function f<T>(b?: T): void {} export function main(): void {}")
        .expect_err("optional type parameter");
    assert_eq!(errors[0].code.as_str(), "S012");
}
