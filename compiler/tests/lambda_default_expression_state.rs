//! compiler.md §446: defaults have an independent expression state.
//! Cost: nine checker calls; no native builds.
use subscript_compiler::{check_program, SourceFile};

#[test]
fn json_default_has_its_own_boundary() {
    for reader in ["", "const A = (): string => JSON.stringify(M(1));"] {
        let source = format!("class Nd {{ v: i32 = 3; }} export function main(): void {{ const n = new Nd(); {reader} const M = (x: i32, o = n as object): i32 => x; }}");
        let errors = check_program(&[SourceFile::entry("default.ts", source)]).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code.as_str(), "S011");
        assert!(errors[0].message.contains("boundary-only"));
    }
    let source = "class Nd { v: i32 = 3; } export function main(): void { const n = new Nd(); print(JSON.stringify((n as object) as Nd)); }";
    assert!(check_program(&[SourceFile::entry("control.ts", source)]).is_ok());
}

#[test]
fn array_default_holds_its_handles() {
    for reader in [
        "",
        "const A = async (): Promise<i32[]> => [await M(1), await M(2)];",
    ] {
        let source = format!("async function go(n: i32): Promise<i32> {{ return n; }} export async function main(): Promise<void> {{ {reader} const M = async (x: i32, d = [go(1), go(2)]): Promise<i32> => d.length + x; }}");
        let result = check_program(&[SourceFile::entry("default.ts", source)]);
        assert!(result.is_ok(), "{result:?}");
    }
    let source = "async function go(n: i32): Promise<i32> { return n; } export async function main(): Promise<void> { const xs = [[go(1), go(2)]]; }";
    let errors = check_program(&[SourceFile::entry("control.ts", source)]).unwrap_err();
    assert!(
        errors.iter().any(|d| d.code.as_str() == "S013"),
        "{errors:?}"
    );
}

#[test]
fn for_of_default_has_its_own_boundary() {
    for reader in ["", "const A = (): void => { for (const q of [M(1)]) {} };"] {
        let source = format!("class Nd {{ v: i32 = 3; }} export function main(): void {{ const n = new Nd(); {reader} const M = (x: i32, o = n as object): i32 => x; }}");
        let errors = check_program(&[SourceFile::entry("default.ts", source)]).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code.as_str(), "S011");
    }
    let source = "class Nd { v: i32 = 3; } export function main(): void { const n = new Nd(); for (const q of [n as object]) {} }";
    assert!(check_program(&[SourceFile::entry("control.ts", source)]).is_ok());
}
