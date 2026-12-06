//! Type representation checks (compiler.md §407 rule 10).

use super::*;

fn holds_nullable_alias(ty: &Type) -> bool {
    matches!(ty, Type::Nullable(inner, _) if matches!(inner.as_ref(), Type::StringAlias(_)))
        || matches!(ty, Type::ConstrainedInstance(instance) if instance.constraint.as_ref().is_some_and(holds_nullable_alias))
        || ty.contained_types().into_iter().any(holds_nullable_alias)
}

fn check(ty: &Type, errors: &mut Vec<VerifyError>) {
    if holds_nullable_alias(ty) {
        errors.push(VerifyError {
            message: "LIR holds Nullable of a string-literal alias (compiler.md §407 rule 10)"
                .into(),
        });
    }
}

fn value(ty: &l::ValueType, errors: &mut Vec<VerifyError>) {
    check(
        match ty {
            l::ValueType::Data(ty) => ty,
            l::ValueType::Address(address) => &address.pointee,
            l::ValueType::Iterator(iterator) => &iterator.element,
        },
        errors,
    );
}

fn operand(operand: &l::Operand, errors: &mut Vec<VerifyError>) {
    if let l::Operand::Constant(constant) = operand {
        check(&constant.ty, errors);
        if constant.kind == l::ConstantKind::Null && matches!(constant.ty, Type::StringAlias(_)) {
            errors.push(VerifyError {
                message:
                    "LIR holds a null constant of a string-literal alias (compiler.md §407 rule 10)"
                        .into(),
            });
        }
    }
}

/// A conversion of a null to an alias: the type and the copy of each
/// store, argument, edge, and result are equal, so a conversion is the one
/// instruction that can carry a null into an alias value (§407 rule 10).
fn null_conversion(
    function: &l::Function,
    instruction: &l::Instruction,
    errors: &mut Vec<VerifyError>,
) {
    if !matches!(
        instruction.kind,
        l::InstructionKind::Cast | l::InstructionKind::Coerce
    ) {
        return;
    }
    let to_alias = instruction
        .result
        .and_then(|result| verify::value_type(function, result))
        .is_some_and(|ty| matches!(ty, l::ValueType::Data(Type::StringAlias(_))));
    let from_null = instruction.operands.iter().any(|operand| {
        matches!(
            verify::operand_type(function, operand),
            Some(l::ValueType::Data(Type::Null))
        ) || matches!(operand, l::Operand::Constant(constant) if constant.kind == l::ConstantKind::Null)
    });
    if to_alias && from_null {
        errors.push(VerifyError {
            message: format!(
                "{}: LIR converts a null to a string-literal alias (compiler.md §407 rule 10)",
                function.source_name
            ),
        });
    }
}

fn intrinsic(intrinsic: &l::Intrinsic, errors: &mut Vec<VerifyError>) {
    if let Some(ty) = &intrinsic.type_argument {
        check(ty, errors);
    }
}

fn call(target: &l::CallTarget, errors: &mut Vec<VerifyError>) {
    for ty in target.parameter_types.iter().chain(&target.return_type) {
        value(ty, errors);
    }
    if let l::CallTargetKind::Intrinsic(target) = &target.kind {
        intrinsic(target, errors);
    }
}

pub(super) fn verify(module: &l::Module, errors: &mut Vec<VerifyError>) {
    for entry in &module.host_entries {
        for parameter in &entry.signature.parameters {
            check(parameter, errors);
        }
    }
    for class in &module.classes {
        for field in &class.fields {
            check(&field.ty, errors);
        }
        if let Some(signature) = &class.index_signature {
            check(&signature.index_type, errors);
            check(&signature.element_type, errors);
        }
    }
    for global in &module.globals {
        check(&global.ty, errors);
    }
    for foreign in &module.foreign_functions {
        for parameter in &foreign.parameters {
            check(&parameter.ty, errors);
        }
        check(&foreign.return_type, errors);
        if let Some((_, ty)) = &foreign.completion_result {
            check(ty, errors);
        }
    }
    for operation in &module.intrinsic_operations {
        for signature in &operation.signatures {
            for ty in signature
                .parameter_types
                .iter()
                .chain(&signature.return_type)
            {
                value(ty, errors);
            }
            if let l::CallSignatureTarget::Intrinsic(target) = &signature.target {
                intrinsic(target, errors);
            }
        }
    }
    for function in &module.functions {
        check(&function.return_type, errors);
        for ty in function
            .locals
            .iter()
            .map(|local| &local.ty)
            .chain(function.values.iter().map(|entry| &entry.ty))
        {
            value(ty, errors);
        }
        for block in &function.blocks {
            for instruction in &block.instructions {
                null_conversion(function, instruction, errors);
                for input in &instruction.operands {
                    operand(input, errors);
                }
                if let l::InstructionKind::Call(target)
                | l::InstructionKind::AsyncHandleCreate(target) = &instruction.kind
                {
                    call(target, errors);
                }
            }
            for target in block.terminator.targets() {
                for argument in &target.arguments {
                    operand(argument, errors);
                }
            }
            match &block.terminator {
                l::Terminator::ConditionalBranch { condition, .. } => operand(condition, errors),
                l::Terminator::Switch { value, arms, .. } => {
                    operand(value, errors);
                    for arm in arms {
                        check(&arm.value.ty, errors);
                    }
                }
                l::Terminator::Return {
                    value: Some(result),
                    ..
                } => operand(result, errors),
                l::Terminator::Suspend {
                    kind: l::SuspendKind::AsyncCall { target, .. },
                    ..
                } => call(target, errors),
                _ => {}
            }
        }
    }
}
