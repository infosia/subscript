//! compiler.md §415 rule 4: null optional handles survive collection.
//! Cost: two program builds, one dev JIT compile and one ship compile.
use subscript_codegen::{run_c_aot, run_jit};
use subscript_compiler::SourceFile;

#[test]
fn optional_handles_survive_collection() {
    let files = [SourceFile::new(
        "optional.ts",
        r#"
class Box { x: i32 = 7; }
function f(s?: string, a?: i32[], b?: Box, c?: () => i32): void {
    const allocated: i32[] = [1, 2];
    Context.collect();
    print(`${s ?? "none"} ${a !== undefined ? a.length : -1} ${b !== undefined ? b.x : -1} ${c !== undefined ? c() : -1} ${allocated.length}`);
}
export function main(): void {
    f();
    f("yes", [3], new Box(), (): i32 => 9);
}
"#,
    )];
    let expected = b"none -1 -1 -1 2\nyes 1 7 9 2\n";
    assert_eq!(run_jit(&files).expect("dev"), expected);
    assert_eq!(run_c_aot(&files).expect("ship"), expected);
}
