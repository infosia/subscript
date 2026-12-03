//! compiler.md §397 rules 1 to 3. Each shape has a control.
//! Cost: 18 checker calls; no native build. tsc results measured with 5.9.2.
use subscript_compiler::{check_program, SourceFile};
#[test]
fn normal_exits_and_controls() {
    {
        // statement; tsc: TS2339
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): A | null => (h.a = null))(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert_null_exit(source, "statement");
    }
    {
        // statement-control; tsc: accepts
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): A | null => (h.a = null as A | null))(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert!(
            check_program(&[SourceFile::new("case.ts", source)]).is_ok(),
            "statement-control"
        );
    }
    {
        // initializer; tsc: TS2339
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { const r = ((): A | null => (h.a = null))(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert_null_exit(source, "initializer");
    }
    {
        // initializer-control; tsc: accepts
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { const r = ((): A | null => (h.a = null as A | null))(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert!(
            check_program(&[SourceFile::new("case.ts", source)]).is_ok(),
            "initializer-control"
        );
    }
    {
        // operand; tsc: TS2339
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): boolean => (h.a = null) === null)(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert_null_exit(source, "operand");
    }
    {
        // operand-control; tsc: accepts
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): boolean => (h.a = null as A | null) === null)(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert!(
            check_program(&[SourceFile::new("case.ts", source)]).is_ok(),
            "operand-control"
        );
    }
    {
        // finally; tsc: TS2339
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): i32 => { try { return 1; } finally { h.a = null; } })(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert_null_exit(source, "finally");
    }
    {
        // finally-control; tsc: accepts
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): i32 => { try { return 1; } finally { h.a = null as A | null; } })(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert!(
            check_program(&[SourceFile::new("case.ts", source)]).is_ok(),
            "finally-control"
        );
    }
    {
        // two-finalizers; tsc: TS2339
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): i32 => { try { try { return 1; } finally { h.a = new A(); } } finally { h.a = null; } })(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert_null_exit(source, "two-finalizers");
    }
    {
        // two-finalizers-control; tsc: accepts
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): i32 => { try { try { return 1; } finally { h.a = new A(); } } finally { h.a = null as A | null; } })(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert!(
            check_program(&[SourceFile::new("case.ts", source)]).is_ok(),
            "two-finalizers-control"
        );
    }
    {
        // finalizer-return; tsc: TS2339
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): i32 => { try { return 1; } finally { h.a = null; return 2; } })(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert_null_exit(source, "finalizer-return");
    }
    {
        // finalizer-return-control; tsc: accepts
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): i32 => { try { return 1; } finally { h.a = null as A | null; return 2; } })(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert!(
            check_program(&[SourceFile::new("case.ts", source)]).is_ok(),
            "finalizer-return-control"
        );
    }
    {
        // parameter; tsc: accepts
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((h: H): A | null => (h.a = null))(h); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert!(
            check_program(&[SourceFile::new("case.ts", source)]).is_ok(),
            "parameter"
        );
    }
    {
        // parameter-control; tsc: TS2339
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): A | null => (h.a = null))(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert_null_exit(source, "parameter-control");
    }
    {
        // shadow; tsc: accepts
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): void => { const h: H = new H(); h.a = null; })(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert!(
            check_program(&[SourceFile::new("case.ts", source)]).is_ok(),
            "shadow"
        );
    }
    {
        // shadow-control; tsc: TS2339
        let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): void => { h.a = null; })(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
        assert_null_exit(source, "shadow-control");
    }
}

fn assert_null_exit(source: &str, label: &str) {
    let diagnostics = check_program(&[SourceFile::new("case.ts", source)])
        .err()
        .unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == subscript_compiler::RuleCode::S011 && d.pos.line == 2),
        "{label}: {diagnostics:?}"
    );
}

#[test]
fn void_expression_exit_and_control() {
    // compiler.md §397 rule 1: the void expression gives its normal exit.
    // tsc: TS2339 for the store; accepts the control.
    let source = r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 { ((): void => ((): void => { h.a = null; })())(); return h.a !== null ? h.a.x : 0; }
export function main(): void { print(`${f(new H())}`); }
"#;
    assert_null_exit(source, "void-expression");
    let control = source.replace("h.a = null;", "h.a = null as A | null;");
    assert!(check_program(&[SourceFile::new("case.ts", control)]).is_ok());
}
