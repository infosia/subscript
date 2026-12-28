//! Nullable switch selection (§428).
use subscript_codegen::{
    interpreter::interpret,
    lir::{lower_module, verify_module},
    run_c_aot, run_jit,
};
use subscript_compiler::{check_program, SourceFile};

#[test]
fn nullable_switch_corpus_in_three_tiers() {
    for (source, expected) in [
        (
            include_str!("../../corpus/accept/a570-switch-nullable-alias.ts"),
            include_bytes!("../../corpus/accept/a570-switch-nullable-alias.expected").as_slice(),
        ),
        (
            include_str!("../../corpus/accept/a571-switch-nullable-string.ts"),
            include_bytes!("../../corpus/accept/a571-switch-nullable-string.expected").as_slice(),
        ),
    ] {
        let files = [SourceFile::entry("switch.ts", source)];
        let module = check_program(&files).expect("checks");
        let lowered = lower_module(&module).expect("lowers");
        verify_module(&lowered).expect("verifies");
        let mut invalid = lowered.clone();
        let local_count = invalid.functions[0].locals.len();
        let function_pos = invalid.functions[0].pos.clone();
        invalid.functions[0]
            .locals
            .push(subscript_compiler::lir::Local {
                id: subscript_compiler::lir::LocalId(local_count as u32),
                source_name: "invalid".into(),
                ty: subscript_compiler::lir::ValueType::Data(subscript_compiler::Type::nullable(
                    subscript_compiler::Type::StringAlias(subscript_compiler::StringAliasId(0)),
                )),
                mutable: true,
                storage: subscript_compiler::lir::LocalStorageClass::Activation,
                pos: function_pos,
            });
        assert!(verify_module(&invalid).is_err());
        assert_eq!(interpret(&lowered).expect("interpreter"), expected);
        assert_eq!(run_jit(&files).expect("JIT"), expected);
        assert_eq!(run_c_aot(&files).expect("C"), expected);
    }
}
