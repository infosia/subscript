//! Null value chains in three tiers (§431).
//! Cost: 3 tests, 9 checker/lowering/interpreter/JIT/C runs; measured 2.27 s in debug.
//! Each program checks one producer form; the corpus entry runs through its own harness.
//! An explicit `as null` is rejected; an alias assertion carries the alias type.
//! Parentheses have no HIR kind. Comma and block expressions are rejected.
//! Lambda bodies are return statements; a lambda itself has a function type.
//! `??` and `??=` produce nullable types, rather than `Type::Null`.
//! Null producers retain their effects through a sequence.
//! Awaited functions can return `null`; both await forms retain their ABI.
//! An optional null-only parameter store gives a `Seq` with the type `null`.
//! Unassigned and zero values cannot reach an alias place in checked source.
//! Yield expressions have the type `void`.
//! Other HIR kinds have numeric, boolean, reference, function, or void results.
use subscript_codegen::{interpreter::interpret, lir::lower_module, run_c_aot, run_jit};
use subscript_compiler::{check_program, SourceFile};

#[test]
fn null_value_kinds() {
    for value in ["n", "gn", "new H().n", "ns[0]", "getNull()", "f()"] {
        let source = format!(
            "type A = \"x\" | \"y\"; const gn: null = null; class H {{ n: null = null; }} function getNull(): null {{ print(\"effect\"); return null; }} function test(c: boolean): void {{ \
             let onlyNull: null = null; const n: null = null; const ns: null[] = [null]; const f = (): null => null; let p: A | null = c ? \"x\" : null; let q: A | null = {value}; \
             print(q === null ? \"N\" : q); }} export function main(): void {{ test(true); }}"
        );
        let files = [SourceFile::entry("null.ts", &source)];
        let module = check_program(&files).expect("checks");
        assert_eq!(
            interpret(&lower_module(&module).expect("lowers")).expect("interpreter"),
            if value == "getNull()" {
                &b"effect\nN\n"[..]
            } else {
                &b"N\n"[..]
            }
        );
        assert_eq!(
            run_jit(&files).expect("JIT"),
            if value == "getNull()" {
                &b"effect\nN\n"[..]
            } else {
                &b"N\n"[..]
            }
        );
        assert_eq!(
            run_c_aot(&files).expect("C"),
            if value == "getNull()" {
                &b"effect\nN\n"[..]
            } else {
                &b"N\n"[..]
            }
        );
    }
}

/// Checks both await kinds with a null-only result (§431 rule 1).
#[test]
fn awaited_null_values() {
    for expression in ["await n()", "await handle"] {
        let source = format!(
            "type A = \"x\" | \"y\"; async function n(): Promise<null> {{ print(\"effect\"); return null; }} \
             export async function main(): Promise<void> {{ \
             {} const q: A | null = {expression}; print(q === null ? \"N\" : q); }}",
            if expression == "await handle" {
                "const handle = n();"
            } else {
                ""
            }
        );
        let files = [SourceFile::entry("await.ts", &source)];
        let module = check_program(&files).expect("checks");
        assert_eq!(
            interpret(&lower_module(&module).expect("lowers")).expect("interpreter"),
            b"effect\nN\n"
        );
        assert_eq!(run_jit(&files).expect("JIT"), b"effect\nN\n");
        assert_eq!(run_c_aot(&files).expect("C"), b"effect\nN\n");
    }
}

/// An optional null-only parameter gives a value-carrying sequence (§431 rule 1).
#[test]
fn optional_null_sequence() {
    let source = "type A = \"x\" | \"y\"; function getNull(): null { print(\"effect\"); return null; } function read(v: null): void { print(v === null ? \"N\" : \"live\"); } function f(n?: null): void { const q: A | null = n = getNull(); read(n); print(q === null ? \"N\" : q); } export function main(): void { f(); }";
    let files = [SourceFile::entry("sequence.ts", source)];
    let module = check_program(&files).expect("checks");
    assert_eq!(
        interpret(&lower_module(&module).expect("lowers")).expect("interpreter"),
        b"effect\nN\nN\n"
    );
    assert_eq!(run_jit(&files).expect("JIT"), b"effect\nN\nN\n");
    assert_eq!(run_c_aot(&files).expect("C"), b"effect\nN\nN\n");
}
