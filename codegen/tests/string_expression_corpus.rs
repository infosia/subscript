//! The interpreter stops at the second part of a string expression.
use subscript_compiler::{check_program, SourceFile};

/// Cost: one interpreter run; no native compilation.
#[test]
fn s421_second_part_traps() {
    let files = [SourceFile::new(
        "parts.ts",
        include_str!("../../corpus/trap/t124-string-expression-second-part.ts"),
    )];
    let hir = check_program(&files).unwrap();
    let lir = subscript_codegen::lir::lower_module(&hir).unwrap();
    let error = subscript_codegen::interpreter::interpret(&lir).unwrap_err();
    assert_eq!(error.output(), b"first\n");
    let subscript_codegen::interpreter::InterpretError::Execution { source, .. } = error else {
        panic!("expected output before trap");
    };
    let subscript_codegen::interpreter::InterpretError::Trap { pos, .. } = *source else {
        panic!("expected index trap");
    };
    assert_eq!((pos.line, pos.col), (11, 29));
}
