//! Optional absence in each execution tier (§429).
//! Cost (debug): 4.71 seconds for 18 programs in three tiers.
//! Each type needs a separate program to check its own parameter representation.
use subscript_codegen::{interpreter::interpret, lir::lower_module, run_c_aot, run_jit};
use subscript_compiler::{check_program, SourceFile};

fn three(source: &str, expected: &[u8]) {
    let files = [SourceFile::entry("optional.ts", source)];
    let module = check_program(&files).expect("checks");
    assert_eq!(
        interpret(&lower_module(&module).expect("lowers")).expect("interpreter"),
        expected
    );
    assert_eq!(run_jit(&files).expect("JIT"), expected);
    assert_eq!(run_c_aot(&files).expect("C"), expected);
}

#[test]
fn optional_types_in_three_tiers() {
    let prelude = "type A = \"x\" | \"y\"; enum E { X, Y } class C { x: i32 = 1; } @ValueType class V { x: i32 = 1; }";
    for (ty, value) in [
        ("i8", "1"),
        ("u8", "1"),
        ("i16", "1"),
        ("u16", "1"),
        ("i32", "1"),
        ("u32", "1"),
        ("i64", "1"),
        ("u64", "1"),
        ("f32", "1.0"),
        ("f64", "1.0"),
        ("boolean", "true"),
        ("E", "E.Y"),
        ("A", "\"y\""),
        ("V", "new V()"),
        ("string", "\"yes\""),
        ("C", "new C()"),
        ("i32[]", "[1]"),
        ("() => i32", "(): i32 => 1"),
    ] {
        let source = format!("{prelude} function f(a?: {ty}): string {{ return a === undefined ? \"U\" : \"P\"; }} export function main(): void {{ print(f()); print(f({value})); }}");
        three(&source, b"U\nP\n");
    }
}
