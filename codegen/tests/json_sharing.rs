use subscript_codegen::lir::{lower_module, verify_module};
use subscript_compiler::{check_program, SourceFile};

#[test]
fn json_loop_rollback_keeps_one_complete_set() {
    let source = r#"
class P { n: f64 = 0; }
function f(a: P | null, next: P | null): void {
    if (a !== null) {
        while (true) {
            const p = JSON.parse<P>("{}");
            JSON.stringify(p);
            a = next;
            if (a !== null) { print(`${a.n}`); }
            continue;
        }
    }
    const p = JSON.parse<P>("{}");
    JSON.stringify(p);
}
export function main(): void {}
"#;
    let module = check_program(&[SourceFile::new("main.ts", source)]).unwrap();
    for (direction, expected) in [("parse", 5), ("stringify", 3)] {
        assert_eq!(
            module
                .functions
                .iter()
                .filter(|f| f.name.starts_with(&format!("[[json.{direction}#")))
                .count(),
            expected
        );
    }
    verify_module(&lower_module(&module).unwrap()).unwrap();
}

#[test]
fn json_opaque_snapshot_helpers_verify() {
    let source = "class P { n: f64 = 0; } function f<T>(x: T): string { const p = JSON.parse<P>(\"{}\"); return JSON.stringify(p); } export function main(): void { print(f<i32>(1)); }";
    let module = check_program(&[SourceFile::new("main.ts", source)]).unwrap();
    for (direction, expected) in [("parse", 5), ("stringify", 3)] {
        assert_eq!(
            module
                .functions
                .iter()
                .filter(|f| f.name.starts_with(&format!("[[json.{direction}#")))
                .count(),
            expected
        );
    }
    verify_module(&lower_module(&module).unwrap()).unwrap();
}

#[test]
fn json_undefined_results_and_value_operands_run() {
    for (source, expected) in [
        (
            include_str!("../../corpus/accept/a566-json-parse-undefined-result.ts"),
            "7\n8\na\n",
        ),
        (
            include_str!("../../corpus/accept/a567-json-value-class-operands.ts"),
            "{\"x\":0}\n{\"x\":0}\n{\"x\":0}\n{\"x\":0}\n{\"x\":0}\n",
        ),
    ] {
        let hir = check_program(&[SourceFile::new("main.ts", source)]).unwrap();
        let lir = lower_module(&hir).unwrap();
        verify_module(&lir).unwrap();
        assert_eq!(
            subscript_codegen::interpreter::interpret(&lir).unwrap(),
            expected.as_bytes()
        );
    }
}

#[test]
fn json_optional_variants_preserve_output() {
    for (source, expected) in [
        ("class P { n: i32 = 1; }\nfunction load(s: string): P | undefined { return JSON.parse(s); }\nexport function main(): void { const p = load('{\"n\":7}'); if (p !== undefined) { print(`${p.n}`); } const q = load(\"null\"); if (q === undefined) { print(\"undefined\"); } }", "7\nundefined\n"),
        ("class P { n: i32 = 1; }\nfunction load<T>(s: string): T | undefined { return JSON.parse(s); } export function main(): void { const p = load<P>('{\"n\":7}'); if (p !== undefined) { print(`${p.n}`); } }", "7\n"),
        ("class P { n: i32 = 1; }\nfunction load(s: string): P | undefined { try { return JSON.parse(s); } catch(e) { return undefined; } } export function main(): void { const p = load('{\"n\":7}'); if (p !== undefined) { print(`${p.n}`); } }", "7\n"),
        ("class P { n: i32 = 1; }\nfunction show(p?: P): void { if(p !== undefined) { print(`${p.n}`); } } export function main(): void { show(JSON.parse('{\"n\":7}')); }", "7\n"),
        ("class P { n: i32 = 1; }\nfunction show(p?: P): void { p = JSON.parse('{\"n\":7}'); if(p !== undefined) { print(`${p.n}`); } } export function main(): void { show(); }", "7\n"),
    ] {
        let hir = check_program(&[SourceFile::new("main.ts", source)]).unwrap();
        let lir = lower_module(&hir).unwrap();
        verify_module(&lir).unwrap();
        assert_eq!(subscript_codegen::interpreter::interpret(&lir).unwrap(), expected.as_bytes());
    }
}

#[test]
fn json_value_operand_forms_preserve_output() {
    for source in [
        "@ValueType\nclass V { x: f32 = 0; s(): string { return JSON.stringify(this); } }\nexport function main(): void { const v = new V(); print(v.s()); }",
        "@ValueType\nclass V { x: f32 = 0; }\nexport function main(): void { const v: V | null = new V(); if(v !== null) { print(JSON.stringify(v)); } }",
        "@ValueType\nclass V { x: f32 = 0; get s(): string { return JSON.stringify(this); } }\nexport function main(): void { const v = new V(); print(v.s); }",
        "@ValueType\nclass V { x: f32 = 0; s(): string { const f = (): string => JSON.stringify(this); return f(); } }\nexport function main(): void { const v = new V(); print(v.s()); }",
        "@ValueType\nclass V { x: f32 = 0; constructor() { print(JSON.stringify(this)); } }\nexport function main(): void { const v = new V(); }",
    ] {
        let hir = check_program(&[SourceFile::new("main.ts", source)]).unwrap();
        let lir = lower_module(&hir).unwrap();
        verify_module(&lir).unwrap();
        assert_eq!(subscript_codegen::interpreter::interpret(&lir).unwrap(), b"{\"x\":0}\n");
    }
}

#[test]
fn unused_generic_json_body_runs_main() {
    let source = r###"class P { n: i32 = 1; }
function find(b: boolean): P | undefined { if (b) { return new P(); } return undefined; }
function g<T>(x: T): string { return JSON.stringify(find(true)); }
export function main(): void { print("ok"); }
"###;
    let hir = check_program(&[SourceFile::new("main.ts", source)]).unwrap();
    let lir = lower_module(&hir).unwrap();
    verify_module(&lir).unwrap();
    assert_eq!(
        subscript_codegen::interpreter::interpret(&lir).unwrap(),
        b"ok\n"
    );
}

#[test]
fn json_nullable_value_corpus_runs_in_interpreter() {
    for (source, expected) in [
        (
            include_str!("../../corpus/accept/a568-json-nullable-value-class-stringify.ts"),
            include_str!("../../corpus/accept/a568-json-nullable-value-class-stringify.expected"),
        ),
        (
            include_str!("../../corpus/accept/a569-json-nullable-value-class-parse.ts"),
            include_str!("../../corpus/accept/a569-json-nullable-value-class-parse.expected"),
        ),
    ] {
        let hir = check_program(&[SourceFile::new("main.ts", source)]).unwrap();
        let lir = lower_module(&hir).unwrap();
        verify_module(&lir).unwrap();
        assert_eq!(
            subscript_codegen::interpreter::interpret(&lir).unwrap(),
            expected.as_bytes()
        );
    }
}
