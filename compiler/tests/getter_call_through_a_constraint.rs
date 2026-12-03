//! Checker-only tests for compiler.md §396 rules 1 to 3.
//! Cost: 14 small checker calls, measured 0.01 s in debug; no native build.
//! The corpus checks runtime order.
use subscript_compiler::{check_program, SourceFile};

/// compiler.md §396 rules 1 to 3. Measured tsc 5.9.2: form accepts; control accepts.
#[test]
fn call_and_read() {
    let source = r#"interface I { get g(): (n: i32) => i32; }
class K implements I { get g(): (n: i32) => i32 { return (n: i32): i32 => n + 1; } }
function q<T extends I>(t: T): i32 { return t.g(4); }
export function main(): void { q(new K()); }
"#;
    let control = r#"interface I { get g(): (n: i32) => i32; }
class K implements I { get g(): (n: i32) => i32 { return (n: i32): i32 => n + 1; } }
function q<T extends I>(t: T): i32 { const f = t.g; return f(4); }
export function main(): void { q(new K()); }
"#;
    assert!(check_program(&[SourceFile::new("test.ts", source)]).is_ok());
    assert!(check_program(&[SourceFile::new("control.ts", control)]).is_ok());
}

/// compiler.md §396 rules 1 to 3. Measured tsc 5.9.2: form TS2345; control accepts.
#[test]
fn argument_type() {
    let source = r#"interface I { get g(): (n: i32) => i32; }
class K implements I { get g(): (n: i32) => i32 { return (n: i32): i32 => n + 1; } }
function q<T extends I>(t: T): i32 { return t.g(true); }
export function main(): void { q(new K()); }
"#;
    let control = r#"interface I { get g(): (n: i32) => i32; }
class K implements I { get g(): (n: i32) => i32 { return (n: i32): i32 => n + 1; } }
function q<T extends I>(t: T): i32 { return t.g(4); }
export function main(): void { q(new K()); }
"#;
    assert!(check_program(&[SourceFile::new("test.ts", source)]).is_err());
    assert!(check_program(&[SourceFile::new("control.ts", control)]).is_ok());
}

/// compiler.md §396 rules 1 to 3. Measured tsc 5.9.2: form TS2554; control accepts.
#[test]
fn argument_count() {
    let source = r#"interface I { get g(): (n: i32) => i32; }
class K implements I { get g(): (n: i32) => i32 { return (n: i32): i32 => n + 1; } }
function q<T extends I>(t: T): i32 { return t.g(); }
export function main(): void { q(new K()); }
"#;
    let control = r#"interface I { get g(): (n: i32) => i32; }
class K implements I { get g(): (n: i32) => i32 { return (n: i32): i32 => n + 1; } }
function q<T extends I>(t: T): i32 { return t.g(4); }
export function main(): void { q(new K()); }
"#;
    assert!(check_program(&[SourceFile::new("test.ts", source)]).is_err());
    assert!(check_program(&[SourceFile::new("control.ts", control)]).is_ok());
}

/// compiler.md §396 rules 1 to 3. Measured tsc 5.9.2: form TS2322; control accepts.
#[test]
fn result_type() {
    let source = r#"interface I { get g(): (n: i32) => i32; }
class K implements I { get g(): (n: i32) => i32 { return (n: i32): i32 => n + 1; } }
function q<T extends I>(t: T): string { return t.g(4); }
export function main(): void { q(new K()); }
"#;
    let control = r#"interface I { get g(): (n: i32) => i32; }
class K implements I { get g(): (n: i32) => i32 { return (n: i32): i32 => n + 1; } }
function q<T extends I>(t: T): i32 { return t.g(4); }
export function main(): void { q(new K()); }
"#;
    assert!(check_program(&[SourceFile::new("test.ts", source)]).is_err());
    assert!(check_program(&[SourceFile::new("control.ts", control)]).is_ok());
}

/// compiler.md §396 rules 1 to 3. Measured tsc 5.9.2: form TS6234; control accepts.
#[test]
fn nonfunction() {
    let source = r#"interface I { get g(): i32; }
class K implements I { get g(): i32 { return 1; } }
function q<T extends I>(t: T): i32 { return t.g(); }
export function main(): void { q(new K()); }
"#;
    let control = r#"interface I { get g(): (n: i32) => i32; }
class K implements I { get g(): (n: i32) => i32 { return (n: i32): i32 => n + 1; } }
function q<T extends I>(t: T): i32 { return t.g(4); }
export function main(): void { q(new K()); }
"#;
    assert!(check_program(&[SourceFile::new("test.ts", source)]).is_err());
    assert!(check_program(&[SourceFile::new("control.ts", control)]).is_ok());
}

/// compiler.md §396 rules 1 to 3. Measured tsc 5.9.2: form accepts; control accepts.
#[test]
fn async_value() {
    let source = r#"interface I { get g(): (n: i32) => Promise<i32>; }
class K implements I { get g(): (n: i32) => Promise<i32> { return async (n: i32): Promise<i32> => n + 1; } }
async function q<T extends I>(t: T): Promise<i32> { return await t.g(4); }
export async function main(): Promise<void> { print(`${await q(new K())}`); }
"#;
    let control = r#"interface I { get g(): (n: i32) => i32; }
class K implements I { get g(): (n: i32) => i32 { return (n: i32): i32 => n + 1; } }
function q<T extends I>(t: T): i32 { return t.g(4); }
export function main(): void { q(new K()); }
"#;
    assert!(check_program(&[SourceFile::new("test.ts", source)]).is_ok());
    assert!(check_program(&[SourceFile::new("control.ts", control)]).is_ok());
}

/// compiler.md §396 rules 1 to 3. Measured tsc 5.9.2: form accepts; control accepts.
#[test]
fn method_control() {
    let source = r#"interface I { g(n: i32): i32; }
class K implements I { g(n: i32): i32 { return n + 1; } }
function q<T extends I>(t: T): i32 { return t.g(4); }
export function main(): void { q(new K()); }
"#;
    let control = r#"interface I { get g(): (n: i32) => i32; }
class K implements I { get g(): (n: i32) => i32 { return (n: i32): i32 => n + 1; } }
function q<T extends I>(t: T): i32 { return t.g(4); }
export function main(): void { q(new K()); }
"#;
    assert!(check_program(&[SourceFile::new("test.ts", source)]).is_ok());
    assert!(check_program(&[SourceFile::new("control.ts", control)]).is_ok());
}
