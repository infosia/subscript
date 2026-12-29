//! Checks default helper counts for compiler.md §440 rule 5.
//! Cost: 0.04 s in debug, excluding the build; one check and one LIR lowering.
use subscript_codegen::lir::lower_module;
use subscript_compiler::{check_program, SourceFile};

#[test]
fn a_default_chain_has_one_function_per_owner_parameter() {
    let mut source = String::from("const f0 = (a: i32 = 1): i32 => a;\n");
    for index in 1..22 {
        source.push_str(&format!(
            "const f{index} = (a: i32 = f{}()): i32 => a;\n",
            index - 1
        ));
    }
    source.push_str("export function main(): void { print(`${f21()}`); }");
    let hir = check_program(&[SourceFile::new("chain.ts", source)]).expect("checks");
    let owners = hir.lambda_owners().expect("unique owners");
    let defaults: usize = owners
        .values()
        .map(|owner| {
            let subscript_compiler::hir::ExprKind::Lambda { params, .. } = &owner.kind else {
                unreachable!()
            };
            params
                .iter()
                .filter(|param| param.default.is_some())
                .count()
        })
        .sum();
    assert_eq!(defaults, 22);
    let lir = lower_module(&hir).expect("lowers");
    assert_eq!(
        lir.functions
            .iter()
            .filter(|function| function.is_default)
            .count(),
        defaults
    );
}

// Cost: one checker call and one LIR lowering; no native build.
#[test]
fn callers_share_each_owner_parameter_default() {
    let source = include_str!("../../corpus/accept/a617-nested-module-lambda-default.ts");
    let hir = check_program(&[SourceFile::new("a617.ts", source)]).expect("checks");
    let lir = lower_module(&hir).expect("lowers");
    let mut expected = std::collections::BTreeMap::new();
    for owner in hir.lambda_owners().expect("unique owners").values() {
        let subscript_compiler::hir::ExprKind::Lambda { params, .. } = &owner.kind else {
            unreachable!()
        };
        for param in params {
            let Some(default) = &param.default else {
                continue;
            };
            let pos = &default.pos;
            let name = format!("<default {}:{}:{}>", pos.file, pos.line, pos.col);
            *expected.entry(name).or_insert(0) += 1;
        }
    }
    let mut counts = std::collections::BTreeMap::new();
    for function in &lir.functions {
        if function.is_default {
            *counts.entry(function.source_name.clone()).or_insert(0) += 1;
        }
    }
    assert_eq!(counts, expected);
}
