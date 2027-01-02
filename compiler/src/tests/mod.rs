use super::*;

fn check_one(src: &str) -> Result<hir::Module, Vec<Diagnostic>> {
    check_program(&[SourceFile::new("test.ts", src)])
}

mod alias_switch;
mod array_methods;
mod collections;
mod equality;
mod implements_clause;
mod inferred_never_copy;
mod interface_constraint;
mod json_sharing;
mod language;
mod local_functions;
mod local_lambda_self_call;
mod method_assignment;
mod never_truth;
mod nullable_array;
mod nullable_string;
mod poisoned_containers;
mod private_names;
mod promise_input;
mod promise_resolve;
mod removal;
mod type_alias;
mod undefined_storage;
mod worker_affinity;
mod worker_arrow;
mod worker_receive;

#[test]
fn check_options_reject_an_unknown_enabled_module() {
    let files = [SourceFile::entry(
        "main.ts",
        "export function main(): void {}",
    )];
    let mut options = CheckOptions::default();
    options.enabled_modules.push("node:fs".to_owned());
    let diagnostics = check_program_with(&files, &options).unwrap_err();
    assert_eq!(diagnostics.len(), 1);
    assert!(diagnostics[0]
        .message
        .contains("unknown standard module `node:fs`"));
    // Control: the one standard module name is accepted.
    options.enabled_modules = STANDARD_MODULES.iter().map(|m| (*m).to_owned()).collect();
    assert!(check_program_with(&files, &options).is_ok());
}

mod optional_chain_value;

mod flat_nullable;

mod undefined_nested;
