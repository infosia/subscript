use super::*;
use std::collections::HashSet;

fn lower(source: &str) -> Vec<(String, String)> {
    let hir = subscript_compiler::check_program(&[subscript_compiler::SourceFile::entry(
        "main.ts", source,
    )])
    .expect("source checks");
    let lir = crate::lir::lower_module(&hir).expect("LIR");
    let isa = cranelift_native::builder()
        .expect("host ISA")
        .finish(crate::lower::dev_flags().expect("flags"))
        .expect("ISA flags");
    let mut module = cranelift_jit::JITModule::new(cranelift_jit::JITBuilder::with_isa(
        isa,
        cranelift_module::default_libcall_names(),
    ));
    let _ = take_defined_function_texts();
    crate::lower::lower_lir_module_with(&mut module, &lir, crate::lower::LowerOptions::default())
        .expect("CLIF");
    let texts = take_defined_function_texts();
    // SAFETY: no function address escapes this test.
    unsafe { module.free_memory() };
    texts
}

// compiler.md §414 rule 1: cost is one check and one module build; elapsed time is reported.
#[test]
fn classifier_comparisons_are_shared() {
    let started = std::time::Instant::now();
    let mut source = String::new();
    for k in 0..8 {
        source.push_str(&format!("function f{k}(a: i32[]): i32 {{ let s: i32 = {k}; a.forEach((v: i32): void => {{ s += v; }}); return s; }}\n"));
    }
    source.push_str("export function main(): void { const a: i32[] = [1];");
    for k in 0..8 {
        source.push_str(&format!("print(`${{f{k}(a)}}`);"));
    }
    source.push('}');
    let texts = lower(&source);
    // compiler.md §414 rule 3: this module has one classifier.
    assert_eq!(
        texts
            .iter()
            .filter(|(label, _)| label == "borrowed environment classifier")
            .count(),
        1
    );
    let count: usize = texts
        .iter()
        .map(|(_, text)| {
            let addresses: HashSet<_> = text
                .lines()
                .filter_map(|line| {
                    let (value, operation) = line.trim().split_once(" = ")?;
                    operation
                        .starts_with("func_addr")
                        .then(|| value.split_whitespace().last().expect("result value"))
                })
                .collect();
            text.lines()
                .filter(|line| {
                    let Some((_, operands)) = line.split_once("icmp eq ") else {
                        return false;
                    };
                    operands
                        .split(", ")
                        .any(|operand| addresses.contains(operand.trim()))
                })
                .count()
        })
        .sum();
    eprintln!("comparisons: {count}; cost: {:?}", started.elapsed());
    assert_eq!(count, 8);
}

// compiler.md §414 rule 3: cost is one check and one module build; elapsed time is reported.
#[test]
fn no_function_value_has_no_classifier() {
    let started = std::time::Instant::now();
    let texts = lower("export function main(): void { print('plain'); }");
    assert!(!texts
        .iter()
        .any(|(label, _)| label == "borrowed environment classifier"));
    eprintln!("cost: {:?}", started.elapsed());
}
