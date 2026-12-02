//! A lambda that holds the address of a frame slot in its environment does
//! not leave the frame (`compiler.md` §374 rule 7), and a function value
//! with a stack environment does not go through that address (§374 rule
//! 14).
//!
//! Each check compares two facts from separate sources. The checker gives
//! the capture kind: a capture by reference lowers to a `Capture`
//! parameter of an address type. The lowering gives the environment kind:
//! an async lambda and a lambda with an `OwnedEnvironment` parameter can
//! run after the frame that makes them returns, and a sync lambda with
//! `Capture` parameters and no `OwnedEnvironment` parameter has its
//! environment in the frame that makes it.
use super::*;

/// The capture parameters of `function` that hold an address.
fn reference_parameters(function: &l::Function) -> HashSet<l::ValueId> {
    function
        .parameters
        .iter()
        .filter(|parameter| {
            parameter.kind == l::ParameterKind::Capture
                && function
                    .values
                    .get(parameter.value.0 as usize)
                    .is_some_and(|value| matches!(value.ty, l::ValueType::Address(_)))
        })
        .map(|parameter| parameter.value)
        .collect()
}

pub(super) fn verify(module: &l::Module, errors: &mut Vec<VerifyError>) {
    let stack_environment = |id: l::FunctionId| {
        module.functions.get(id.0 as usize).is_some_and(|function| {
            !function.is_async
                && function
                    .parameters
                    .iter()
                    .any(|parameter| parameter.kind == l::ParameterKind::Capture)
                && !function
                    .parameters
                    .iter()
                    .any(|parameter| parameter.kind == l::ParameterKind::OwnedEnvironment)
        })
    };
    for function in &module.functions {
        let addresses = reference_parameters(function);
        if addresses.is_empty() {
            continue;
        }
        // compiler.md §374 rule 14: the stored values of a store through a
        // capture by reference, and the values that reach them.
        let stored: Vec<l::ValueId> = function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .filter(|instruction| instruction.kind == l::InstructionKind::StoreAddress)
            .filter(|instruction| {
                matches!(instruction.operands.first(), Some(l::Operand::Value(address)) if addresses.contains(address))
            })
            .filter_map(|instruction| match instruction.operands.get(1) {
                Some(l::Operand::Value(value)) => Some(*value),
                _ => None,
            })
            .collect();
        let reaching = crate::lir_types::function_value_sources(function, stored);
        for block in &function.blocks {
            for instruction in &block.instructions {
                if let (l::InstructionKind::MakeClosure(lambda), Some(result)) =
                    (&instruction.kind, instruction.result)
                {
                    if stack_environment(*lambda) && reaching.contains(&result) {
                        errors.push(VerifyError {
                            message: format!(
                                "{}: function {} stores lambda {} with a stack environment through the address of another frame",
                                instruction.pos, function.id.0, lambda.0
                            ),
                        });
                    }
                }
            }
        }
    }
    for function in &module.functions {
        let by_reference = function.parameters.iter().any(|parameter| {
            parameter.kind == l::ParameterKind::Capture
                && function
                    .values
                    .get(parameter.value.0 as usize)
                    .is_some_and(|value| matches!(value.ty, l::ValueType::Address(_)))
        });
        if !by_reference {
            continue;
        }
        let leaves = function.is_async
            || function.is_generator
            || function
                .parameters
                .iter()
                .any(|parameter| parameter.kind == l::ParameterKind::OwnedEnvironment);
        if leaves {
            errors.push(VerifyError {
                message: format!(
                    "{}: lambda {} holds the address of a frame slot in an environment that can outlive the frame",
                    function.pos, function.id.0
                ),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use subscript_compiler::{check_program, lir as l, SourceFile};

    fn staying_module() -> l::Module {
        let module = check_program(&[SourceFile::new(
            "staying.ts",
            "export function main(): void { let acc: i32 = 0; [1, 2].forEach((x: i32): void => { acc += x; }); print(`${acc}`); }",
        )])
        .expect("the staying lambda checks");
        crate::lir::lower_module(&module).expect("the staying lambda lowers")
    }

    // compiler.md §385 rule 7. Cost: one check, one lowering, four verifier runs.
    #[test]
    fn receiver_addresses_cannot_leave_the_method() {
        let hir = check_program(&[SourceFile::new(
            "receiver.ts",
            "@ValueType class V { n:i32=0; f():void { [1].forEach((x:i32):void=>{this.n+=x;}); } }",
        )])
        .expect("receiver checks");
        let module = crate::lir::lower_module(&hir).expect("receiver lowers");
        crate::lir::verify_module(&module).expect("control");
        let maker = module
            .functions
            .iter()
            .find(|f| {
                f.parameters.iter().any(|p| {
                    p.kind == l::ParameterKind::Receiver
                        && matches!(f.values[p.value.0 as usize].ty, l::ValueType::Address(_))
                })
            })
            .expect("method receiver");
        let receiver = maker
            .parameters
            .iter()
            .find(|p| p.kind == l::ParameterKind::Receiver)
            .expect("receiver");
        assert!(matches!(
            maker.values[receiver.value.0 as usize].ty,
            l::ValueType::Address(_)
        ));
        assert!(maker
            .blocks
            .iter()
            .flat_map(|b| &b.instructions)
            .any(|i| matches!(i.kind, l::InstructionKind::MakeClosure(_))
                && i.operands.contains(&l::Operand::Value(receiver.value))));
        assert!(!maker
            .blocks
            .iter()
            .flat_map(|b| &b.instructions)
            .any(|i| matches!(i.kind, l::InstructionKind::AddressOfLocal(_))));
        for kind in 0..3 {
            let mut bad = module.clone();
            let lambda = bad
                .functions
                .iter_mut()
                .find(|f| {
                    f.parameters
                        .iter()
                        .any(|p| p.kind == l::ParameterKind::Capture && p.source_name == "this")
                })
                .expect("receiver capture");
            match kind {
                0 => lambda.is_async = true,
                1 => lambda.is_generator = true,
                _ => {
                    let mut owned = lambda.parameters[0].clone();
                    owned.kind = l::ParameterKind::OwnedEnvironment;
                    lambda.parameters.push(owned);
                }
            }
            let errors = crate::lir::verify_module(&bad).expect_err("address cannot leave");
            assert!(
                errors
                    .iter()
                    .any(|e| e.message.contains("holds the address")),
                "{errors:?}"
            );
        }
    }

    // Cost (debug): one checker call, one lowering, and two verifier runs.
    #[test]
    fn an_async_lambda_with_a_reference_capture_is_a_finding() {
        let mut module = staying_module();
        crate::lir::verify_module(&module).expect("control: the stack form verifies");
        let lambda = module
            .functions
            .iter_mut()
            .find(|function| {
                function.parameters.iter().any(|parameter| {
                    parameter.kind == l::ParameterKind::Capture
                        && matches!(
                            function.values[parameter.value.0 as usize].ty,
                            l::ValueType::Address(_)
                        )
                })
            })
            .expect("a lambda with a reference capture");
        // The violating form: the same lambda, marked async.
        lambda.is_async = true;
        let errors = crate::lir::verify_module(&module).expect_err("a finding");
        let text = errors
            .iter()
            .map(|error| error.message.clone())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("holds the address of a frame slot"), "{text}");
    }

    // Cost (debug): one checker call, one lowering, and two verifier runs.
    #[test]
    fn a_stack_environment_stored_through_a_reference_capture_is_a_finding() {
        let module = check_program(&[SourceFile::new(
            "stored.ts",
            "export function main(): void { let f: () => i32 = (): i32 => 0; [3, 5].forEach((x: i32): void => { const y: i32 = x * 100; f = (): i32 => y; }); print(`${f()}`); }",
        )])
        .expect("the stored lambda checks");
        let mut module = crate::lir::lower_module(&module).expect("the owned form lowers");
        crate::lir::verify_module(&module).expect("control: the owned environment verifies");
        // The violating form: the stored lambda states a stack environment.
        let stored = module
            .functions
            .iter_mut()
            .find(|function| {
                function
                    .parameters
                    .iter()
                    .any(|parameter| parameter.kind == l::ParameterKind::OwnedEnvironment)
            })
            .expect("the stored lambda owns its environment");
        for parameter in &mut stored.parameters {
            if parameter.kind == l::ParameterKind::OwnedEnvironment {
                parameter.kind = l::ParameterKind::Capture;
            }
        }
        let errors = crate::lir::verify_module(&module).expect_err("a finding");
        let text = errors
            .iter()
            .map(|error| error.message.clone())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            text.contains("with a stack environment through the address of another frame"),
            "{text}"
        );
    }
}
