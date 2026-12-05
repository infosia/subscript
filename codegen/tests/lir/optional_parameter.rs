//! compiler.md §406 rule 6 and §406.3 item 4: a program with a default and
//! no optional parameter has no presence parameter in its LIR.
//! Cost: two checker runs and two lowerings of a two-function program; no
//! engine, no C compiler, and no subprocess. Measured: 0.03 s (debug).

use super::*;

/// Lowers a program whose function `plain` declares `parameter` second.
fn lowered(parameter: &str) -> Module {
    let source = format!(
        "function plain(a: i32, {parameter}): u64 {{ return 2; }}\n\
         export function main(): void {{ print(`${{plain(1)}} ${{plain(1, 3)}}`); }}\n"
    );
    let hir = check_program(&[SourceFile::entry("main.ts", source)])
        .unwrap_or_else(|diagnostics| panic!("{parameter}: checker rejected: {diagnostics:?}"));
    lower_module(&hir).unwrap_or_else(|error| panic!("{parameter}: lower failed: {error}"))
}

/// The parameter count of `plain` and the LIR text of the module.
fn shape(module: &Module) -> (usize, String) {
    let plain = module
        .functions
        .iter()
        .find(|function| function.source_name == "plain")
        .expect("function plain");
    (plain.parameters.len(), print_module(module))
}

#[test]
fn a_default_without_an_optional_parameter_has_no_presence_parameter() {
    let (count, text) = shape(&lowered("b: u64 = 2"));
    assert_eq!(count, 2, "{text}");
    assert!(!text.contains("[[present#"), "{text}");
    // Control: the same program with `b?: u64` has the presence parameter.
    let (count, text) = shape(&lowered("b?: u64"));
    assert_eq!(count, 3, "{text}");
    assert!(text.contains("[[present#b]]"), "{text}");
}
