//! No function returns a lambda whose environment is in its own frame
//! (`compiler.md` §274 rule 1, §371 rule 5a).
//!
//! The check compares two facts from separate sources. The checker gives
//! the environment kind of a lambda: a synchronous lambda with `Capture`
//! parameters has a stack environment in the frame that makes it. The LIR
//! flow gives the values that reach a `Return` of a function. A
//! `MakeClosure` of a stack-environment lambda whose result reaches a return
//! of the function that makes it is a finding: the environment does not
//! outlive the return.
use super::*;

pub(super) fn verify(module: &l::Module, errors: &mut Vec<VerifyError>) {
    let stack_environment = |id: l::FunctionId| {
        module.functions.get(id.0 as usize).is_some_and(|function| {
            !function.is_async
                && function
                    .parameters
                    .iter()
                    .any(|parameter| parameter.kind == l::ParameterKind::Capture)
        })
    };
    for function in &module.functions {
        if function.is_async || function.is_generator {
            continue;
        }
        let returned = crate::lir_types::returned_function_values(function);
        if returned.is_empty() {
            continue;
        }
        for block in &function.blocks {
            for instruction in &block.instructions {
                if let (l::InstructionKind::MakeClosure(lambda), Some(result)) =
                    (&instruction.kind, instruction.result)
                {
                    if stack_environment(*lambda) && returned.contains(&result) {
                        errors.push(VerifyError {
                            message: format!(
                                "{}: function {} returns lambda {} whose stack environment is in its own frame",
                                instruction.pos, function.id.0, lambda.0
                            ),
                        });
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use subscript_compiler::{check_program, hir, SourceFile};

    fn default_lambda(owned: bool) -> hir::Module {
        let mut module = check_program(&[SourceFile::new(
            "default.ts",
            "function plain(k: i32, f: () => i32 = (): i32 => k + 100): i32 { return f(); }\nexport function main(): void { print(`${plain(7)}`); }",
        )])
        .expect("the default lambda checks");
        let plain = module
            .functions
            .iter_mut()
            .find(|function| function.name == "plain")
            .expect("plain");
        let default = plain.params[1].default.as_mut().expect("default");
        let hir::ExprKind::Lambda {
            owns_environment, ..
        } = &mut default.kind
        else {
            panic!("a lambda default");
        };
        assert!(*owns_environment, "§371 rule 5a owns the environment");
        *owns_environment = owned;
        module
    }

    // Cost (debug): one checker call and two lowerings.
    #[test]
    fn a_returned_lambda_with_a_stack_environment_is_a_finding() {
        crate::lir::lower_module(&default_lambda(true)).expect("the owned form lowers");
        // The checker input describes a stack environment; the lowering and
        // the LIR record are not changed.
        let errors = crate::lir::lower_module(&default_lambda(false))
            .expect_err("a stack environment that the default returns is a finding");
        let text = errors.to_string();
        assert!(
            text.contains("whose stack environment is in its own frame"),
            "{text}"
        );
    }
}
