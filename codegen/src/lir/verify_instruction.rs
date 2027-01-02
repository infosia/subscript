//! Verification of instruction contracts and call signatures.

use super::verify::{finding, operand_type, value_type};
use super::*;

pub(super) fn verify_instruction_contract(
    module: &l::Module,
    (methods, fields, operations): (
        &super::allocation::MethodBodies,
        &FieldDefinitions,
        &array_ownership::RecordedOperations<'_>,
    ),
    function: &l::Function,
    block: &l::BasicBlock,
    instruction_index: usize,
    instruction: &l::Instruction,
    errors: &mut Vec<VerifyError>,
) {
    let context = format!("block {} instruction {instruction_index}", block.id.0);
    let is_value_class = |class: ClassId| {
        module
            .classes
            .get(class.0)
            .is_some_and(|definition| definition.is_value)
    };
    let operand_types = instruction
        .operands
        .iter()
        .filter_map(|operand| operand_type(function, operand))
        .collect::<Vec<_>>();
    let result_type = instruction
        .result
        .and_then(|result| value_type(function, result))
        .cloned();
    let bad = |message: &str, errors: &mut Vec<VerifyError>| {
        errors.push(finding(
            function,
            format!(
                "{context} {message}: kind={:?}, operands={:?}, result={:?}",
                instruction.kind, operand_types, result_type
            ),
        ));
    };
    // compiler.md §271 rule 7: a cursor has one owner, including saved copies.
    if matches!(
        instruction.kind,
        l::InstructionKind::AsyncHandleRetain | l::InstructionKind::AsyncHandleArrayRetain
    ) && operand_types.iter().any(|ty| {
        matches!(
            ty,
            l::ValueType::Iterator(l::IteratorType {
                kind: l::ForOfKind::MapKeys | l::ForOfKind::MapValues | l::ForOfKind::SetValues,
                ..
            })
        )
    }) {
        bad("Map/Set cursor cannot be retained", errors);
    }
    let requires_done_guard = match (&instruction.kind, operand_types.as_slice()) {
        (
            l::InstructionKind::LoadField(l::FieldRef::IterValue)
            | l::InstructionKind::AddressOfField(l::FieldRef::IterValue),
            [l::ValueType::Data(Type::IterResult(value))]
            | [l::ValueType::Address(l::AddressType {
                pointee: Type::IterResult(value),
                ..
            })],
        ) => {
            let classes = module
                .classes
                .iter()
                .map(|class| {
                    if !class.is_value {
                        subscript_compiler::types::HandleClass::Reference
                    } else if class.is_boundary {
                        subscript_compiler::types::HandleClass::BoundaryValue
                    } else {
                        subscript_compiler::types::HandleClass::Value
                    }
                })
                .collect::<Vec<_>>();
            !value.zero_is_value(
                &classes,
                &|id| module.classes[id.0].fields.iter().map(|field| &field.ty),
                &|id| module.string_aliases[id.0].wire_values.as_deref(),
            )
        }
        _ => false,
    };
    let done_guards = instruction
        .traps
        .iter()
        .filter(|trap| trap.kind == l::TrapKind::GeneratorDoneValue)
        .count();
    if done_guards != usize::from(requires_done_guard) {
        bad(
            "generator value guard disagrees with whether the zero is a value",
            errors,
        );
    }
    let nullable_conversion = super::verify_narrowing::is_conversion(&instruction.kind)
        && match (operand_types.as_slice(), result_type.as_ref()) {
            ([l::ValueType::Data(Type::Nullable(source, _))], Some(l::ValueType::Data(target))) => {
                source.as_ref() == target
            }
            (
                [l::ValueType::Data(Type::Nullable(source, _))],
                Some(l::ValueType::Address(address)),
            ) => {
                source.as_ref() == &address.pointee
                    && address.array_base.is_none()
                    && matches!(&address.pointee, Type::Class(id) if module.classes.get(id.0)
                .is_some_and(|class| class.is_value))
            }
            _ => false,
        };
    for trap in &instruction.traps {
        if trap.kind == l::TrapKind::SharedNullNarrowing
            && !(instruction.kind == l::InstructionKind::NarrowNonNull(l::NarrowOrigin::SharedRead)
                && nullable_conversion)
        {
            bad(
                "shared null narrowing requires NarrowNonNull(SharedRead)",
                errors,
            );
        }
        if let l::TrapKind::DevOnlyLifetime(index) | l::TrapKind::DevOnlyRelease(index) = trap.kind
        {
            if index >= instruction.operands.len() {
                bad("lifetime operand index is out of range", errors);
            }
        }
    }
    if let Some(result) = instruction.result {
        let expected_fresh = operations.produces_fresh_owner(&instruction.kind)
            && result_type.as_ref().is_some_and(is_async_owner_type);
        if function
            .values
            .get(result.0 as usize)
            .is_some_and(|value| value.fresh_owner != expected_fresh)
        {
            bad(
                "fresh-owner bit disagrees with the instruction kind",
                errors,
            );
        }
    }
    match &instruction.kind {
        l::InstructionKind::Throw => {
            let valid = matches!(
                operand_types.as_slice(),
                [
                    l::ValueType::Data(Type::Class(_)),
                    l::ValueType::Data(Type::Str),
                    l::ValueType::Data(Type::Str)
                ]
            ) && instruction.operands.len() == 3
                && instruction.result.is_none();
            if !valid {
                bad("throw signature is invalid", errors);
            }
        }
        l::InstructionKind::GeneratorFinalizer(_) => {
            if !function.is_generator || !operand_types.is_empty() || instruction.result.is_some() {
                bad("generator finalizer marker signature is invalid", errors);
            }
        }
        l::InstructionKind::GeneratorClose => {
            if !matches!(
                operand_types.as_slice(),
                [l::ValueType::Data(Type::Generator(_))]
            ) || instruction.result.is_some()
            {
                bad("generator close signature is invalid", errors);
            }
        }
        l::InstructionKind::GeneratorIsClosing => {
            if !function.is_generator
                || !operand_types.is_empty()
                || result_type != Some(l::ValueType::Data(Type::Bool))
            {
                bad("generator close flag signature is invalid", errors);
            }
        }
        l::InstructionKind::FinalizerEnter(completion) => match completion {
            None => bad("finalizer exit has no completion record", errors),
            Some(l::FinalizerCompletion::Throw) => {
                if !matches!(
                    operand_types.as_slice(),
                    [
                        l::ValueType::Data(Type::Class(_)),
                        l::ValueType::Data(Type::Str),
                        l::ValueType::Data(Type::U32)
                    ]
                ) {
                    bad("finalizer exception payload is invalid", errors);
                }
            }
            Some(l::FinalizerCompletion::Return) => {
                let expected = if function.is_generator || function.return_type == Type::Void {
                    Vec::new()
                } else {
                    vec![l::ValueType::Data(function.return_type.clone())]
                };
                if operand_types != expected {
                    bad("finalizer return payload is invalid", errors);
                }
            }
            Some(
                l::FinalizerCompletion::Break(target) | l::FinalizerCompletion::Continue(target),
            ) => {
                if function.blocks.get(target.0 as usize).is_none() || !operand_types.is_empty() {
                    bad("finalizer jump target is invalid", errors);
                }
            }
            Some(l::FinalizerCompletion::FallThrough) => {
                if !operand_types.is_empty() {
                    bad("finalizer fall-through payload is invalid", errors);
                }
            }
        },
        l::InstructionKind::ExceptionMessage | l::InstructionKind::ExceptionPosition => {
            let ty = if matches!(instruction.kind, l::InstructionKind::ExceptionMessage) {
                Type::Str
            } else {
                Type::U32
            };
            if !instruction.operands.is_empty() || result_type != Some(l::ValueType::Data(ty)) {
                bad("exception payload read signature is invalid", errors);
            }
        }
        l::InstructionKind::ExceptionRestore => {
            for operand in &instruction.operands {
                let saved = match operand {
                    l::Operand::Value(value) => function
                        .blocks
                        .iter()
                        .flat_map(|block| &block.instructions)
                        .find(|definition| definition.result == Some(*value))
                        .is_some_and(|definition| {
                            matches!(definition.kind, l::InstructionKind::LoadLocal(_))
                        }),
                    _ => false,
                };
                if !saved {
                    bad(
                        "finalizer exception restore does not read a frame-owned slot",
                        errors,
                    );
                }
            }
            if !matches!(
                operand_types.as_slice(),
                [
                    l::ValueType::Data(Type::Class(_)),
                    l::ValueType::Data(Type::Str),
                    l::ValueType::Data(Type::U32)
                ]
            ) || instruction.result.is_some()
            {
                bad("exception restore signature is invalid", errors);
            }
        }
        l::InstructionKind::ExceptionPark | l::InstructionKind::ExceptionResume => {
            if !instruction.operands.is_empty() || instruction.result.is_some() {
                bad("exception exit signature is invalid", errors);
            }
        }
        l::InstructionKind::AwaitRaise => {
            if !instruction.operands.is_empty() || instruction.result.is_some() {
                bad("await raise signature is invalid", errors);
            }
        }
        // compiler.md §342 rule 9: no operand, no result, no trap site.
        l::InstructionKind::CollectionPoll => {
            if !instruction.operands.is_empty()
                || instruction.result.is_some()
                || !instruction.traps.is_empty()
            {
                bad("collection poll signature is invalid", errors);
            }
        }
        l::InstructionKind::CatchEntry => {
            let valid = instruction.operands.is_empty()
                && matches!(
                    result_type.as_ref(),
                    None | Some(l::ValueType::Data(Type::Class(_)))
                );
            if !valid {
                bad("catch entry signature is invalid", errors);
            }
        }
        l::InstructionKind::Copy => {
            if operand_types.len() != 1 || result_type.as_ref() != operand_types.first() {
                bad("copy input/result types do not match", errors);
            }
        }
        l::InstructionKind::NarrowNonNull(_) => {
            if instruction.operands.len() != 1 || !nullable_conversion {
                bad(
                    "NarrowNonNull requires a nullable-to-value conversion",
                    errors,
                );
            }
        }
        l::InstructionKind::Coerce => {
            let data_coercion =
                matches!(
                    (operand_types.first(), result_type.as_ref()),
                    (Some(l::ValueType::Data(_)), Some(l::ValueType::Data(_)))
                ) && !boundary_box_coercion_signature(module, &operand_types, result_type.as_ref());
            if operand_types.len() != 1 || !data_coercion {
                bad("implicit coercion signature is invalid", errors);
            }
        }
        l::InstructionKind::StringOperand => {
            let source = matches!(
                operand_types.as_slice(),
                [l::ValueType::Data(Type::Nullable(inner, _))] if **inner == Type::Str
            );
            if !source || result_type != Some(l::ValueType::Data(Type::Str)) {
                bad("string operand signature is invalid", errors);
            }
        }
        l::InstructionKind::AliasString(alias) => {
            if operand_types != vec![l::ValueType::Data(Type::StringAlias(*alias))]
                || result_type != Some(l::ValueType::Data(Type::Str))
            {
                bad("alias string signature is invalid", errors);
            }
        }
        l::InstructionKind::StringLiteral(_) => {
            if !instruction.operands.is_empty()
                || result_type != Some(l::ValueType::Data(Type::Str))
            {
                bad("string literal signature is invalid", errors);
            }
        }
        l::InstructionKind::LoadLocal(local) => {
            let expected = function.locals.get(local.0 as usize).map(|local| &local.ty);
            if !instruction.operands.is_empty() || result_type.as_ref() != expected {
                bad("local load signature is invalid", errors);
            }
        }
        l::InstructionKind::StoreLocal(local) => {
            let expected = function.locals.get(local.0 as usize).map(|local| &local.ty);
            if operand_types.first() != expected
                || operand_types.len() != 1
                || instruction.result.is_some()
            {
                bad("local store signature is invalid", errors);
            }
        }
        l::InstructionKind::AddressOfLocal(local) => {
            let expected = function.locals.get(local.0 as usize).map(|local| &local.ty);
            let valid = match (expected, result_type.as_ref()) {
                (Some(l::ValueType::Data(stored)), Some(l::ValueType::Address(address))) => {
                    address.pointee == *stored
                }
                _ => false,
            };
            if !valid || !instruction.operands.is_empty() {
                bad("local address signature is invalid", errors);
            }
        }
        l::InstructionKind::LoadGlobal(global) => {
            let expected = module
                .globals
                .get(global.0 as usize)
                .map(|global| l::ValueType::Data(global.ty.clone()));
            if !instruction.operands.is_empty() || result_type != expected {
                bad("global load signature is invalid", errors);
            }
        }
        l::InstructionKind::StoreGlobal(global) => {
            let expected = module
                .globals
                .get(global.0 as usize)
                .map(|global| l::ValueType::Data(global.ty.clone()));
            if operand_types.len() != 1
                || operand_types.first() != expected.as_ref()
                || instruction.result.is_some()
            {
                bad("global store signature is invalid", errors);
            }
        }
        l::InstructionKind::AddressOfGlobal(global) => {
            let expected = module
                .globals
                .get(global.0 as usize)
                .map(|global| &global.ty);
            let valid = match (expected, result_type.as_ref()) {
                (Some(stored), Some(l::ValueType::Address(address))) => {
                    address.pointee == *stored && address.array_base.is_none()
                }
                _ => false,
            };
            if !valid || !instruction.operands.is_empty() {
                bad("global address signature is invalid", errors);
            }
        }
        l::InstructionKind::FunctionRef(target) => {
            if module.functions.get(target.0 as usize).is_none()
                || !instruction.operands.is_empty()
                || !matches!(result_type, Some(l::ValueType::Data(Type::Func(_))))
            {
                bad("function reference signature is invalid", errors);
            }
        }
        l::InstructionKind::Unary(op) => {
            if let ([input], Some(output)) = (operand_types.as_slice(), result_type.as_ref()) {
                let valid = match (op, input, output) {
                    (
                        l::UnaryOp::Not,
                        l::ValueType::Data(Type::Bool),
                        l::ValueType::Data(Type::Bool),
                    ) => true,
                    (l::UnaryOp::Neg, l::ValueType::Data(a), l::ValueType::Data(b)) => {
                        a == b && a.is_numeric()
                    }
                    (l::UnaryOp::BitNot, l::ValueType::Data(a), l::ValueType::Data(b)) => {
                        a == b && a.is_integer()
                    }
                    _ => false,
                };
                if !valid {
                    bad("unary operand/result types are invalid", errors);
                }
            } else {
                bad("unary signature is incomplete", errors);
            }
        }
        l::InstructionKind::Binary(op) => {
            let valid = match (operand_types.as_slice(), result_type.as_ref()) {
                (
                    [l::ValueType::Data(left), l::ValueType::Data(right)],
                    Some(l::ValueType::Data(result)),
                ) => match op {
                    l::BinaryOp::Add if *left == Type::Str => {
                        *right == Type::Str && *result == Type::Str
                    }
                    l::BinaryOp::Add
                    | l::BinaryOp::Sub
                    | l::BinaryOp::Mul
                    | l::BinaryOp::Div
                    | l::BinaryOp::Rem => left == right && left == result && left.is_numeric(),
                    // §218.1 rule 2: a nullable string reaches a comparison only
                    // as a null test. Any other pair would compare pointers.
                    l::BinaryOp::Eq | l::BinaryOp::Ne
                        if nullable_string_pointer_compare(left, right) =>
                    {
                        false
                    }
                    l::BinaryOp::Eq
                    | l::BinaryOp::Ne
                    | l::BinaryOp::Lt
                    | l::BinaryOp::Le
                    | l::BinaryOp::Gt
                    | l::BinaryOp::Ge => *result == Type::Bool,
                    l::BinaryOp::BitAnd
                    | l::BinaryOp::BitOr
                    | l::BinaryOp::BitXor
                    | l::BinaryOp::Shl
                    | l::BinaryOp::Shr
                    | l::BinaryOp::UShr => {
                        left.is_integer() && right.is_integer() && left == result
                    }
                },
                _ => false,
            };
            if !valid {
                bad("binary operand/result types are invalid", errors);
            }
        }
        l::InstructionKind::Cast => {
            if operand_types.len() != 1
                || !matches!(operand_types[0], l::ValueType::Data(_))
                || !matches!(result_type, Some(l::ValueType::Data(_)))
            {
                bad("cast signature is invalid", errors);
            }
            // §431 rule 4: an alias discriminant cannot become a null pointer.
            if matches!(
                operand_types.as_slice(),
                [l::ValueType::Data(Type::StringAlias(_))]
            ) && matches!(
                result_type,
                Some(l::ValueType::Data(
                    Type::Nullable(_, _)
                        | Type::Class(_)
                        | Type::Array(_)
                        | Type::Func(_)
                        | Type::Map(_, _)
                        | Type::Set(_)
                ))
            ) {
                bad("alias discriminant cast to a pointer", errors);
            }
        }
        l::InstructionKind::AllocateClass(class) => {
            let expected = module.classes.get(class.0).map(|definition| {
                if definition.is_value {
                    l::ValueType::Address(l::AddressType {
                        pointee: Type::Class(*class),
                        array_base: None,
                    })
                } else {
                    l::ValueType::Data(Type::Class(*class))
                }
            });
            if !instruction.operands.is_empty() || result_type != expected {
                bad("class allocation signature is invalid", errors);
            }
        }
        l::InstructionKind::BoxValue { payload }
        | l::InstructionKind::BoxEmbeddedHeader { payload } => {
            let valid =
                boundary_box_signature(module, *payload, &operand_types, result_type.as_ref());
            if !valid {
                bad("boundary value box signature is invalid", errors);
            }
        }
        l::InstructionKind::AddressOfValue => {
            let valid = match (operand_types.as_slice(), result_type.as_ref()) {
                ([l::ValueType::Data(value)], Some(l::ValueType::Address(address))) => {
                    address.pointee == *value && address.array_base.is_none()
                }
                _ => false,
            };
            if !valid {
                bad("temporary address signature is invalid", errors);
            }
        }
        l::InstructionKind::AddressOfField(field) => {
            let expected_field = lir_field_type(module, fields, *field, operand_types.first());
            let base_valid = operand_types
                .first()
                .is_some_and(|base| field_base_accepts(module, fields, *field, base));
            let result_valid = match (expected_field, result_type.as_ref()) {
                (Some(expected), Some(l::ValueType::Address(address))) => {
                    let expected_base = instruction
                        .operands
                        .first()
                        .zip(operand_types.first())
                        .and_then(|(operand, ty)| address_base(operand, ty, is_value_class));
                    address.pointee == expected && address.array_base == expected_base
                }
                _ => false,
            };
            if operand_types.len() != 1 || !base_valid || !result_valid {
                bad("field address signature is invalid", errors);
            }
        }
        l::InstructionKind::Call(target) => {
            if target.empty_removal == hir::EmptyRemoval::Absent
                && !matches!(
                    target.return_type,
                    Some(l::ValueType::Data(Type::Nullable(..)))
                )
            {
                bad("absent empty removal requires a nullable result", errors);
            }
            let removal = match &target.kind {
                l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayPop) => true,
                l::CallTargetKind::Intrinsic(intrinsic) => {
                    module.intrinsic_operations.iter().any(|op| {
                        op.family == l::IntrinsicFamily::Array
                            && op.family == intrinsic.family
                            && op.operation == intrinsic.operation
                            && op.semantic_name == "Shift"
                    })
                }
                _ => false,
            };
            if target.empty_removal == hir::EmptyRemoval::Absent && !removal {
                bad("absent empty removal requires ArrayPop or Shift", errors);
            }
            if removal
                && matches!(operand_types.first(), Some(l::ValueType::Data(Type::Array(element))) if !matches!(element.as_ref(), Type::Nullable(..)))
                && matches!(
                    target.return_type,
                    Some(l::ValueType::Data(Type::Nullable(..)))
                )
                && target.empty_removal != hir::EmptyRemoval::Absent
            {
                bad(
                    "nullable removal of a non-nullable element requires absent empty removal",
                    errors,
                );
            }
            let append =
                target.kind == l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend);
            if append {
                if operand_types.len() != 3
                    || operand_types.get(2) != Some(&l::ValueType::Data(Type::I32))
                    || !target.parameter_types.is_empty()
                    || target.return_type != Some(l::ValueType::Data(Type::I32))
                    || result_type != target.return_type
                {
                    bad("append signature is invalid", errors);
                }
            } else if is_operation_table_target(&target.kind) {
                if !target.parameter_types.is_empty() {
                    bad(
                        "intrinsic or built-in target restates table parameter types",
                        errors,
                    );
                }
                let matching = module.operation_signatures(&target.kind).find(|signature| {
                    call_parameters_match(&operand_types, &signature.parameter_types)
                        && target.return_type == signature.return_type
                });
                if matching.is_none() || result_type != target.return_type {
                    let name = operation_name(module, &target.kind);
                    let declared = module
                        .operation_signatures(&target.kind)
                        .map(|signature| {
                            format!(
                                "{:?} -> {:?}",
                                signature.parameter_types, signature.return_type
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(" or ");
                    errors.push(finding(
                        function,
                        format!(
                            "{context} call disagrees with the signature table: {name} declares {declared}, got {operand_types:?} -> {result_type:?}"
                        ),
                    ));
                }
            } else {
                if !(call_parameters_match(&operand_types, &target.parameter_types)
                    || callback_operands_match(module, &operand_types, &target.parameter_types))
                    || result_type != target.return_type
                {
                    bad("call signature disagrees with its target", errors);
                }
                if let Some((parameters, result)) =
                    declared_call_signature(module, methods, &target.kind, &operand_types)
                {
                    if !declared_parameters_match(
                        module,
                        &target.kind,
                        &target.parameter_types,
                        &parameters,
                    ) || target.return_type != result
                    {
                        bad(
                            "call signature disagrees with the target declaration",
                            errors,
                        );
                    }
                }
            }
            if target.kind == l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend) {
                let valid = match (operand_types.first(), operand_types.get(1)) {
                    (
                        Some(l::ValueType::Data(Type::Array(destination))),
                        Some(l::ValueType::Data(source)),
                    ) => {
                        super::spread_compat::accepts(source, destination, &is_value_class).is_ok()
                    }
                    _ => false,
                };
                if !valid {
                    bad("append element representations disagree (pointer-null source cannot enter a discriminant destination)", errors);
                }
            }
            let target_exists = match &target.kind {
                l::CallTargetKind::LambdaSelf(id) => {
                    (*id == function.id
                        || (function.lambda_group.is_some()
                            && declared_function(module, *id).is_some_and(|target| {
                                target.lambda_group == function.lambda_group
                            })))
                        && function.kind == l::FunctionKind::Lambda
                        && function
                            .parameters
                            .iter()
                            .filter(|parameter| parameter.kind != l::ParameterKind::Explicit)
                            .zip(&instruction.operands)
                            .all(|(parameter, operand)| {
                                matches!(operand, l::Operand::Value(value)
                                if *value == parameter.value || function.liveness.value_origins
                                    .get(value.0 as usize) == Some(&parameter.value))
                            })
                }
                l::CallTargetKind::Function(id) => declared_function(module, *id)
                    .is_some_and(|function| function.kind != l::FunctionKind::Lambda),
                l::CallTargetKind::ClosureDefault { helper, lambda } => {
                    declared_function(module, *helper).is_some()
                        && declared_function(module, *lambda)
                            .is_some_and(|function| function.kind == l::FunctionKind::Lambda)
                        && instruction.operands.first().is_some_and(|operand| {
                            static_closure_operand_matches(module, function, operand, *lambda)
                        })
                }
                l::CallTargetKind::StaticClosure(id) => {
                    declared_function(module, *id)
                        .is_some_and(|function| function.kind == l::FunctionKind::Lambda)
                        && instruction.operands.first().is_some_and(|operand| {
                            static_closure_operand_matches(module, function, operand, *id)
                        })
                }
                l::CallTargetKind::Method(id) => {
                    declared_method_function(module, methods, *id).is_some()
                }
                l::CallTargetKind::Foreign(id) => module
                    .foreign_functions
                    .get(id.0 as usize)
                    .is_some_and(|foreign| foreign.id == *id),
                l::CallTargetKind::Indirect => matches!(
                    target.parameter_types.first(),
                    Some(l::ValueType::Data(Type::Func(_)))
                ),
                l::CallTargetKind::Intrinsic(intrinsic) => {
                    (intrinsic.family == l::IntrinsicFamily::ContextBytes)
                        == intrinsic.type_argument.is_some()
                        && module.intrinsic_operations.iter().any(|operation| {
                            operation.family == intrinsic.family
                                && operation.operation == intrinsic.operation
                        })
                }
                l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend) => true,
                l::CallTargetKind::BuiltinMethod(_) => {
                    module.operation_signatures(&target.kind).next().is_some()
                }
            };
            if !target_exists {
                bad("call target identity/signature is invalid", errors);
            }
        }
        l::InstructionKind::TaskGroup(operation) => {
            use hir::TaskGroupOperation as G;
            let group = l::ValueType::Data(Type::TaskGroup);
            let handle = l::ValueType::Data(Type::async_handle(Type::Void));
            let valid = match operation {
                G::Create => operand_types.is_empty() && result_type == Some(group),
                G::Add => operand_types == [group, handle] && result_type.is_none(),
                G::Join => operand_types == [group] && result_type == Some(handle),
                G::Release => operand_types == [group] && result_type.is_none(),
                _ => false,
            };
            if !valid {
                bad("task group signature is invalid", errors);
            }
        }
        l::InstructionKind::AsyncAll => {
            let valid = match (operand_types.as_slice(), result_type.as_ref()) {
                (
                    [l::ValueType::Data(Type::Array(input))],
                    Some(l::ValueType::Data(Type::AsyncHandle(output))),
                ) => {
                    matches!((&**input, &**output), (Type::AsyncHandle(element), Type::Array(result)) if element == result && element.counted_type().is_none())
                }
                _ => false,
            };
            if !valid {
                bad("aggregate signature is invalid", errors);
            }
        }
        l::InstructionKind::AsyncRace => {
            // §350 rules 1 and 2: `Promise<T>[] -> Promise<T>`, and `T` is not counted.
            let valid = match (operand_types.as_slice(), result_type.as_ref()) {
                (
                    [l::ValueType::Data(Type::Array(input))],
                    Some(l::ValueType::Data(output @ Type::AsyncHandle(result))),
                ) => **input == *output && result.counted_type().is_none(),
                _ => false,
            };
            if !valid {
                bad("race signature is invalid", errors);
            }
        }
        l::InstructionKind::HostCompletion { .. } => {
            super::completion::verify_host_completion(module, function, instruction, errors);
        }
        l::InstructionKind::AsyncHandleCreate(target) => {
            let declared = match target.kind {
                l::CallTargetKind::Function(id) => declared_function(module, id),
                l::CallTargetKind::Method(id) => declared_method_function(module, methods, id),
                _ => None,
            };
            let valid_result = matches!(result_type.as_ref(), Some(l::ValueType::Data(Type::AsyncHandle(value)))
                if target.return_type.as_ref() == ((**value != Type::Void)
                    .then(|| l::ValueType::Data((**value).clone()))) .as_ref());
            if !call_parameters_match(&operand_types, &target.parameter_types)
                || !valid_result
                || declared.is_none_or(|function| !function.is_async)
            {
                bad("async handle creation signature is invalid", errors);
            }
        }
        l::InstructionKind::AsyncHandleRetain | l::InstructionKind::AsyncHandleRelease => {
            if operand_types.len() != 1
                || !matches!(
                    operand_types.first(),
                    Some(l::ValueType::Data(Type::AsyncHandle(_)))
                )
                || (instruction.result.is_some()
                    && (!matches!(
                        instruction.kind,
                        l::InstructionKind::AsyncHandleRetain
                            | l::InstructionKind::AsyncHandleArrayRetain
                    ) || result_type.as_ref() != operand_types.first()))
            {
                bad("async handle ownership instruction is invalid", errors);
            }
            if !release_checks_the_word(instruction) {
                bad("async handle release does not carry one Call trap", errors);
            }
        }
        l::InstructionKind::AsyncHandleArrayRetain
        | l::InstructionKind::AsyncHandleArrayRelease => {
            if operand_types.len() != 1
                || !operand_types.first().is_some_and(is_async_owner_type)
                || (instruction.result.is_some()
                    && (!matches!(
                        instruction.kind,
                        l::InstructionKind::AsyncHandleRetain
                            | l::InstructionKind::AsyncHandleArrayRetain
                    ) || result_type.as_ref() != operand_types.first()))
            {
                bad("async handle array release signature is invalid", errors);
            }
            if matches!(operand_types.first(), Some(l::ValueType::Iterator(_)))
                && instruction.count_action.as_ref()
                    != operand_types
                        .first()
                        .map(l::CountAction::for_value_type)
                        .as_ref()
            {
                bad("count action disagrees with the owner type", errors);
            }
            if !release_checks_the_word(instruction) {
                bad("async handle release does not carry one Call trap", errors);
            }
        }
        l::InstructionKind::LoadAddress => {
            let valid = match (operand_types.as_slice(), result_type.as_ref()) {
                ([l::ValueType::Address(address)], Some(l::ValueType::Data(result))) => {
                    address.pointee == *result
                }
                _ => false,
            };
            if !valid {
                bad("address load signature is invalid", errors);
            }
        }
        l::InstructionKind::StoreAddress => {
            let valid = match operand_types.as_slice() {
                [l::ValueType::Address(address), l::ValueType::Data(value)] => {
                    address.pointee == *value
                }
                _ => false,
            };
            if !valid || instruction.result.is_some() {
                bad("address store signature is invalid", errors);
            }
        }
        l::InstructionKind::AddressOfIndex { checked } => {
            let valid_index = matches!(
                operand_types.get(1),
                Some(l::ValueType::Data(Type::I32 | Type::U32))
            );
            let element = operand_types.first().and_then(index_element_type);
            let result_element = match result_type.as_ref() {
                Some(l::ValueType::Address(address)) => Some(&address.pointee),
                _ => None,
            };
            let expected_base = instruction
                .operands
                .first()
                .zip(operand_types.first())
                .and_then(|(operand, ty)| address_base(operand, ty, is_value_class));
            let result_base = match result_type.as_ref() {
                Some(l::ValueType::Address(address)) => address.array_base,
                _ => None,
            };
            let has_bounds_trap = instruction
                .traps
                .iter()
                .any(|trap| matches!(trap.kind, l::TrapKind::IndexRead | l::TrapKind::IndexWrite));
            if operand_types.len() != 2
                || !valid_index
                || element != result_element
                || expected_base != result_base
            {
                bad("index address signature is invalid", errors);
            }
            if *checked != has_bounds_trap {
                bad("index address check disagrees with its bounds trap", errors);
            }
        }
        l::InstructionKind::LoadField(field) => {
            let expected_field = lir_field_type(module, fields, *field, operand_types.first());
            let base_valid = operand_types
                .first()
                .is_some_and(|base| field_base_accepts(module, fields, *field, base));
            if operand_types.len() != 1
                || !base_valid
                || result_type != expected_field.map(l::ValueType::Data)
            {
                bad("field load signature is invalid", errors);
            }
        }
        l::InstructionKind::Length => {
            let valid_subject = matches!(
                operand_types.first(),
                Some(l::ValueType::Data(
                    Type::Str | Type::Array(_) | Type::FixedArray(..)
                ))
            );
            if operand_types.len() != 1
                || !valid_subject
                || !matches!(result_type, Some(l::ValueType::Data(Type::I32)))
            {
                bad("length signature is invalid", errors);
            }
        }
        l::InstructionKind::ArrayLiteral => {
            let valid = match result_type.as_ref() {
                Some(l::ValueType::Data(Type::Array(element))) => operand_types
                    .iter()
                    .all(|ty| ty == &l::ValueType::Data((**element).clone())),
                Some(l::ValueType::Data(Type::FixedArray(element, count))) => {
                    operand_types.len() == *count as usize
                        && operand_types
                            .iter()
                            .all(|ty| ty == &l::ValueType::Data((**element).clone()))
                }
                _ => false,
            };
            if !valid {
                bad("array literal signature is invalid", errors);
            }
        }
        l::InstructionKind::ArrayWithCapacity => {
            let valid = matches!(
                (operand_types.as_slice(), result_type.as_ref()),
                (
                    [l::ValueType::Data(Type::I32)],
                    Some(l::ValueType::Data(Type::Array(_)))
                )
            ) && instruction.traps.len() == 1
                && instruction.traps[0].kind == l::TrapKind::Call;
            if !valid {
                bad("capacity array signature/traps are invalid", errors);
            }
        }
        l::InstructionKind::ArraySpreadLiteral(spreads) => {
            let valid = match result_type.as_ref() {
                Some(l::ValueType::Data(Type::Array(element))) => {
                    spreads.len() == operand_types.len()
                        && spreads.iter().zip(&operand_types).all(
                            |(spread, operand)| match spread {
                                None => operand == &l::ValueType::Data((**element).clone()),
                                Some(kind) => matches!(operand, l::ValueType::Data(source)
                                    if super::spread_compat::kind_matches(*kind, source)
                                        && super::spread_compat::accepts(source, element, &is_value_class).is_ok()),
                            },
                        )
                }
                _ => false,
            };
            if !valid {
                bad(
                    "spread-array literal signature is invalid: element representations differ",
                    errors,
                );
            }
        }
        l::InstructionKind::MapFromSource => {
            if !matches!(
                result_type.as_ref(),
                Some(l::ValueType::Data(Type::Map(_, _)))
            ) || operand_types.as_slice() != result_type.as_slice()
            {
                bad("Map source-construction signature is invalid", errors);
            }
        }
        l::InstructionKind::SetFromSource(spread) => {
            let valid = match (result_type.as_ref(), operand_types.as_slice()) {
                (Some(l::ValueType::Data(Type::Set(key))), [l::ValueType::Data(source)]) => {
                    match (spread, source) {
                        (l::SpreadKind::Array, Type::Array(element))
                        | (l::SpreadKind::FixedArray, Type::FixedArray(element, _))
                        | (l::SpreadKind::SetValues, Type::Set(element)) => element == key,
                        (l::SpreadKind::StringCodePoints, Type::Str) => **key == Type::Str,
                        _ => false,
                    }
                }
                _ => false,
            };
            if !valid {
                bad("Set source-construction signature is invalid", errors);
            }
        }
        l::InstructionKind::Template(parts) => {
            let valid_indices = parts.iter().all(|part| match part {
                l::TemplatePart::Text(_) => true,
                l::TemplatePart::Operand { index, format } => operand_types
                    .get(*index as usize)
                    .and_then(|ty| match ty {
                        l::ValueType::Data(ty) => Some(ty),
                        _ => None,
                    })
                    .is_some_and(|ty| format.accepts(ty)),
            });
            if !valid_indices || result_type != Some(l::ValueType::Data(Type::Str)) {
                bad("template signature is invalid", errors);
            }
        }
        l::InstructionKind::MakeClosure(target) => {
            let capture_count = module.functions.get(target.0 as usize).map(|target| {
                target
                    .parameters
                    .iter()
                    .take_while(|parameter| {
                        matches!(
                            parameter.kind,
                            l::ParameterKind::Capture | l::ParameterKind::OwnedEnvironment
                        )
                    })
                    .count()
            });
            let captures_match = module
                .functions
                .get(target.0 as usize)
                .is_some_and(|target| {
                    crate::lir_types::capture_parameters(target)
                        .zip(&operand_types)
                        .all(|(parameter, actual)| {
                            target
                                .values
                                .get(parameter.value.0 as usize)
                                .is_some_and(|value| &value.ty == actual)
                        })
                });
            if capture_count != Some(operand_types.len())
                || !captures_match
                || !matches!(result_type, Some(l::ValueType::Data(Type::Func(_))))
            {
                bad("closure signature is invalid", errors);
            }
        }
        l::InstructionKind::IteratorCreate { kind, bound } => {
            let valid = matches!(
                result_type.as_ref(),
                Some(l::ValueType::Iterator(iterator)) if iterator.kind == *kind
            );
            let subject_valid = !matches!(operand_types.first(), Some(l::ValueType::Address(_)));
            if operand_types.len() != 1 || !valid || !subject_valid {
                bad("iterator creation signature is invalid", errors);
            }
            if *bound == l::IteratorBoundKind::Fixed
                && !matches!(
                    kind,
                    l::ForOfKind::ArrayValues
                        | l::ForOfKind::ArrayValuesReverse
                        | l::ForOfKind::ArrayKeysReverse
                )
            {
                bad(
                    "fixed iterator bound requires a dynamic-array value cursor",
                    errors,
                );
            }
        }
        l::InstructionKind::IteratorHasNext => {
            if !valid_iterator_state(&operand_types)
                || result_type != Some(l::ValueType::Data(Type::Bool))
            {
                bad("iterator condition signature is invalid", errors);
            }
        }
        l::InstructionKind::IteratorValue => {
            let valid = match (operand_types.as_slice(), result_type.as_ref()) {
                (
                    [l::ValueType::Iterator(iterator), l::ValueType::Data(Type::I32), l::ValueType::Data(Type::I32)],
                    Some(l::ValueType::Data(result)),
                ) => iterator.element == *result,
                _ => false,
            };
            if !valid {
                bad("iterator value signature is invalid", errors);
            }
        }
        l::InstructionKind::IteratorBound => {
            if !matches!(operand_types.as_slice(), [l::ValueType::Iterator(_)])
                || result_type != Some(l::ValueType::Data(Type::I32))
            {
                bad("iterator bound signature is invalid", errors);
            }
        }
        l::InstructionKind::IteratorAdvance => {
            let valid = match (operand_types.as_slice(), result_type.as_ref()) {
                (
                    [l::ValueType::Iterator(input), l::ValueType::Data(Type::I32), l::ValueType::Data(Type::I32)],
                    Some(l::ValueType::Iterator(output)),
                ) => input == output,
                _ => false,
            };
            if !valid {
                bad("iterator advance signature is invalid", errors);
            }
        }
        l::InstructionKind::Zero => {
            if !instruction.operands.is_empty()
                || !matches!(result_type, Some(l::ValueType::Data(_)))
            {
                bad("typed zero signature is invalid", errors);
            }
        }
    }
}

/// Whether a release of async handles carries its one `Call` trap
/// (`compiler.md` §116.1 rule 4). A retain passes.
fn release_checks_the_word(instruction: &l::Instruction) -> bool {
    let releases = matches!(
        instruction.kind,
        l::InstructionKind::AsyncHandleRelease | l::InstructionKind::AsyncHandleArrayRelease
    );
    !releases
        || instruction
            .traps
            .iter()
            .filter(|trap| !matches!(trap.kind, l::TrapKind::DevOnlyLifetime(_)))
            .map(|trap| &trap.kind)
            .eq([&l::TrapKind::Call])
}

fn lir_field_type(
    module: &l::Module,
    fields: &FieldDefinitions,
    field: l::FieldRef,
    base: Option<&l::ValueType>,
) -> Option<Type> {
    match field {
        l::FieldRef::Class(id) => fields
            .positions
            .get(&id)
            .map(|&(class, field)| module.classes[class].fields[field].ty.clone()),
        l::FieldRef::IterDone => Some(Type::Bool),
        l::FieldRef::IterValue => match base {
            Some(l::ValueType::Data(Type::IterResult(value))) => Some((**value).clone()),
            Some(l::ValueType::Address(l::AddressType {
                pointee: Type::IterResult(value),
                ..
            })) => Some((**value).clone()),
            _ => None,
        },
    }
}

fn boundary_box_signature(
    module: &l::Module,
    payload: ClassId,
    operands: &[l::ValueType],
    result: Option<&l::ValueType>,
) -> bool {
    let (
        [l::ValueType::Data(Type::Class(source))],
        Some(l::ValueType::Data(Type::Nullable(target, _))),
    ) = (operands, result)
    else {
        return false;
    };
    let Type::Class(target) = target.as_ref() else {
        return false;
    };
    if *source != payload {
        return false;
    }
    let Some(source_class) = module.classes.get(source.0) else {
        return false;
    };
    if !source_class.is_value {
        return false;
    }
    if source == target {
        return true;
    }
    source_class.is_boundary
        && source_class.fields.first().is_some_and(|field| {
            field.ty == Type::Class(*target)
                && module
                    .classes
                    .get(target.0)
                    .is_some_and(|class| class.is_embedded_header)
        })
}

fn boundary_box_coercion_signature(
    module: &l::Module,
    operands: &[l::ValueType],
    result: Option<&l::ValueType>,
) -> bool {
    let [l::ValueType::Data(Type::Class(payload))] = operands else {
        return false;
    };
    boundary_box_signature(module, *payload, operands, result)
}

fn field_base_accepts(
    module: &l::Module,
    fields: &FieldDefinitions,
    field: l::FieldRef,
    base: &l::ValueType,
) -> bool {
    match field {
        l::FieldRef::Class(id) => {
            let owner = fields
                .positions
                .get(&id)
                .map(|&(class, _)| &module.classes[class]);
            owner.is_some_and(|class| match base {
                l::ValueType::Data(Type::Class(id)) => *id == class.id,
                l::ValueType::Data(Type::Nullable(inner, _)) => {
                    matches!(inner.as_ref(), Type::Class(id)
                        if *id == class.id && class.is_value && class.is_boundary)
                }
                l::ValueType::Address(address) => address.pointee == Type::Class(class.id),
                _ => false,
            })
        }
        l::FieldRef::IterDone | l::FieldRef::IterValue => matches!(
            base,
            l::ValueType::Data(Type::IterResult(_))
                | l::ValueType::Address(l::AddressType {
                    pointee: Type::IterResult(_),
                    ..
                })
        ),
    }
}

fn index_element_type(ty: &l::ValueType) -> Option<&Type> {
    match ty {
        l::ValueType::Data(Type::Array(element) | Type::FixedArray(element, _)) => Some(element),
        l::ValueType::Address(l::AddressType {
            pointee: Type::FixedArray(element, _),
            ..
        }) => Some(element),
        _ => None,
    }
}

fn valid_iterator_state(types: &[l::ValueType]) -> bool {
    matches!(
        types,
        [
            l::ValueType::Iterator(_),
            l::ValueType::Data(Type::I32),
            l::ValueType::Data(Type::I32)
        ]
    )
}

pub(super) fn declared_function(module: &l::Module, id: l::FunctionId) -> Option<&l::Function> {
    module
        .functions
        .get(id.0 as usize)
        .filter(|function| function.id == id)
}

pub(super) fn declared_method_function<'m>(
    module: &'m l::Module,
    methods: &super::allocation::MethodBodies,
    id: l::MethodId,
) -> Option<&'m l::Function> {
    let function = methods.get(id)?;
    declared_function(module, function)
}

fn function_signature(function: &l::Function) -> (Vec<l::ValueType>, Option<l::ValueType>) {
    (
        function
            .parameters
            .iter()
            .filter_map(|parameter| value_type(function, parameter.value).cloned())
            .collect(),
        (function.return_type != Type::Void)
            .then(|| l::ValueType::Data(function.return_type.clone())),
    )
}

pub(super) fn call_type_matches(actual: &l::ValueType, declared: &l::ValueType) -> bool {
    match (actual, declared) {
        (l::ValueType::Address(actual), l::ValueType::Address(declared)) => {
            actual.pointee == declared.pointee
        }
        _ => actual == declared,
    }
}

fn call_parameters_match(actual: &[l::ValueType], declared: &[l::ValueType]) -> bool {
    actual.len() == declared.len()
        && actual
            .iter()
            .zip(declared)
            .all(|(actual, declared)| call_type_matches(actual, declared))
}

/// Whether each operand type is its parameter type, or a handle type whose
/// parameter type is its `| null` form: the two have one representation, so
/// a static callback passes the operand with no coercion (compiler.md §235
/// rule 5c).
fn callback_operands_match(
    module: &l::Module,
    actual: &[l::ValueType],
    declared: &[l::ValueType],
) -> bool {
    let is_value = |class: ClassId| {
        module
            .classes
            .get(class.0)
            .is_some_and(|class| class.is_value)
    };
    actual.len() == declared.len()
        && actual.iter().zip(declared).all(|(actual, declared)| {
            call_type_matches(actual, declared)
                || matches!((actual, declared), (l::ValueType::Data(actual), l::ValueType::Data(declared))
                    if handle_null_widening(actual, declared, is_value))
        })
}

/// Whether `declared` is `actual | null` and `actual` is a handle type: a
/// reference class, `string`, an array, `Map`, `Set`, or a function type.
pub(super) fn handle_null_widening(
    actual: &Type,
    declared: &Type,
    is_value: impl Fn(ClassId) -> bool,
) -> bool {
    let Type::Nullable(inner, subscript_compiler::Absence::Null) = declared else {
        return false;
    };
    **inner == *actual
        && match actual {
            Type::Str | Type::Array(_) | Type::Map(..) | Type::Set(_) | Type::Func(_) => true,
            Type::Class(class) => !is_value(*class),
            _ => false,
        }
}

pub(super) fn declared_parameters_match(
    module: &l::Module,
    kind: &l::CallTargetKind,
    actual: &[l::ValueType],
    declared: &[l::ValueType],
) -> bool {
    actual.len() == declared.len()
        && actual.iter().zip(declared).all(|(actual, declared)| {
            call_type_matches(actual, declared)
                || matches!(kind, l::CallTargetKind::Foreign(_))
                    && foreign_boundary_pointer_type_matches(module, actual, declared)
        })
}

fn static_closure_operand_matches(
    module: &l::Module,
    function: &l::Function,
    operand: &l::Operand,
    target: l::FunctionId,
) -> bool {
    fn field_address<'a>(
        function: &'a l::Function,
        operand: &l::Operand,
    ) -> Option<(l::FieldId, &'a l::Operand)> {
        let l::Operand::Value(value) = operand else {
            return None;
        };
        let value = function.liveness.value_origins.get(value.0 as usize)?;
        function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .find_map(|instruction| match instruction.kind {
                l::InstructionKind::AddressOfField(l::FieldRef::Class(field))
                    if instruction.result == Some(*value) =>
                {
                    Some((field, instruction.operands.first()?))
                }
                _ => None,
            })
    }

    fn collect(
        module: &l::Module,
        function: &l::Function,
        operand: &l::Operand,
        target: l::FunctionId,
        visiting: &mut BTreeSet<(l::FunctionId, l::ValueId)>,
        saw_closure: &mut bool,
    ) -> bool {
        let l::Operand::Value(value) = operand else {
            return false;
        };
        let value = function
            .liveness
            .value_origins
            .get(value.0 as usize)
            .unwrap_or(value);
        let key = (function.id, *value);
        if !visiting.insert(key) {
            return true;
        }
        if let Some(instruction) = function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .find(|instruction| instruction.result == Some(*value))
        {
            let valid = match &instruction.kind {
                l::InstructionKind::MakeClosure(function) => {
                    *saw_closure = true;
                    *function == target
                }
                l::InstructionKind::Copy => instruction.operands.first().is_some_and(|operand| {
                    collect(module, function, operand, target, visiting, saw_closure)
                }),
                // §274, §291: an owned environment stores a captured closure in a field.
                // Its default helper must receive the closure established by every store.
                l::InstructionKind::LoadAddress => instruction
                    .operands
                    .first()
                    .and_then(|address| field_address(function, address))
                    .is_some_and(|(field, object)| {
                        let owned = function.parameters.iter().any(|parameter| {
                            parameter.kind == l::ParameterKind::OwnedEnvironment
                                && matches!(object, l::Operand::Value(value)
                                    if function.liveness.value_origins.get(value.0 as usize)
                                        == Some(&parameter.value))
                        });
                        if !owned {
                            return false;
                        }
                        let mut found = false;
                        let mut valid = true;
                        for caller in &module.functions {
                            for store in caller.blocks.iter().flat_map(|b| &b.instructions) {
                                if store.kind == l::InstructionKind::StoreAddress
                                    && store.operands.first().is_some_and(|address| {
                                        field_address(caller, address)
                                            .is_some_and(|(stored, _)| stored == field)
                                    })
                                {
                                    found = true;
                                    valid &= store.operands.get(1).is_some_and(|operand| {
                                        collect(
                                            module,
                                            caller,
                                            operand,
                                            target,
                                            visiting,
                                            saw_closure,
                                        )
                                    });
                                }
                            }
                        }
                        found && valid
                    }),
                _ => false,
            };
            visiting.remove(&key);
            return valid;
        }
        if let Some(index) = function
            .parameters
            .iter()
            .filter(|p| {
                matches!(
                    p.kind,
                    l::ParameterKind::Capture | l::ParameterKind::OwnedEnvironment
                )
            })
            .position(|p| p.value == *value)
        {
            let mut found = false;
            let mut valid = true;
            for caller in &module.functions {
                for instruction in caller.blocks.iter().flat_map(|b| &b.instructions) {
                    if instruction.kind
                        == l::InstructionKind::MakeClosure(
                            function.default_owner.unwrap_or(function.id),
                        )
                    {
                        found = true;
                        valid &= instruction.operands.get(index).is_some_and(|operand| {
                            collect(module, caller, operand, target, visiting, saw_closure)
                        });
                    }
                }
            }
            visiting.remove(&key);
            return found && valid;
        }
        let Some((destination, index)) = function.blocks.iter().find_map(|block| {
            block
                .parameters
                .iter()
                .position(|parameter| parameter == value)
                .map(|index| (block.id, index))
        }) else {
            visiting.remove(&key);
            return false;
        };
        let mut found = false;
        let mut valid = true;
        let mut inspect = |edge: &l::BlockTarget| {
            if edge.block != destination {
                return;
            }
            found = true;
            valid &= edge.arguments.get(index).is_some_and(|operand| {
                collect(module, function, operand, target, visiting, saw_closure)
            });
        };
        for block in &function.blocks {
            if matches!(block.terminator, l::Terminator::Suspend { .. }) {
                continue;
            }
            for edge in block.terminator.targets() {
                inspect(&edge);
            }
        }
        visiting.remove(&key);
        found && valid
    }

    let mut saw_closure = false;
    let valid = collect(
        module,
        function,
        operand,
        target,
        &mut BTreeSet::new(),
        &mut saw_closure,
    );
    valid && saw_closure
}

fn foreign_boundary_pointer_type_matches(
    module: &l::Module,
    actual: &l::ValueType,
    declared: &l::ValueType,
) -> bool {
    let (l::ValueType::Address(address), l::ValueType::Data(declared)) = (actual, declared) else {
        return false;
    };
    value_box_class(module, declared).is_some_and(|class| {
        module
            .classes
            .get(class.0)
            .is_some_and(|definition| definition.is_boundary)
            && address.pointee == Type::Class(class)
    })
}

fn is_operation_table_target(kind: &l::CallTargetKind) -> bool {
    matches!(
        kind,
        l::CallTargetKind::Intrinsic(_) | l::CallTargetKind::BuiltinMethod(_)
    )
}

fn operation_name(module: &l::Module, kind: &l::CallTargetKind) -> String {
    match kind {
        l::CallTargetKind::Intrinsic(intrinsic) => {
            let name = module
                .intrinsic_operations
                .iter()
                .find(|operation| {
                    operation.family == intrinsic.family
                        && operation.operation == intrinsic.operation
                })
                .map_or("<unknown>", |operation| operation.semantic_name.as_str());
            format!("{:?}.{name}", intrinsic.family)
        }
        l::CallTargetKind::BuiltinMethod(method) => format!("BuiltinMethod.{method:?}"),
        l::CallTargetKind::LambdaSelf(_)
        | l::CallTargetKind::Function(_)
        | l::CallTargetKind::StaticClosure(_)
        | l::CallTargetKind::ClosureDefault { .. }
        | l::CallTargetKind::Method(_)
        | l::CallTargetKind::Foreign(_)
        | l::CallTargetKind::Indirect => "<declared call>".to_string(),
    }
}

pub(super) fn declared_call_signature(
    module: &l::Module,
    methods: &super::allocation::MethodBodies,
    kind: &l::CallTargetKind,
    operand_types: &[l::ValueType],
) -> Option<(Vec<l::ValueType>, Option<l::ValueType>)> {
    match kind {
        l::CallTargetKind::Function(id) => declared_function(module, *id).map(function_signature),
        l::CallTargetKind::LambdaSelf(id) => declared_function(module, *id).map(|function| {
            let (parameters, result) = function_signature(function);
            (
                parameters,
                if function.is_async {
                    Some(l::ValueType::Data(Type::async_handle(
                        function.return_type.clone(),
                    )))
                } else {
                    result
                },
            )
        }),
        l::CallTargetKind::StaticClosure(id)
        | l::CallTargetKind::ClosureDefault { helper: id, .. } => {
            let function = declared_function(module, *id)?;
            let callable = operand_types.first()?.clone();
            if !matches!(callable, l::ValueType::Data(Type::Func(_))) {
                return None;
            }
            let mut parameters = vec![callable];
            parameters.extend(
                function
                    .parameters
                    .iter()
                    .filter(|parameter| parameter.kind == l::ParameterKind::Explicit)
                    .filter_map(|parameter| value_type(function, parameter.value).cloned()),
            );
            Some((
                parameters,
                (function.return_type != Type::Void)
                    .then(|| l::ValueType::Data(function.return_type.clone())),
            ))
        }
        l::CallTargetKind::Method(id) => {
            declared_method_function(module, methods, *id).map(function_signature)
        }
        l::CallTargetKind::Foreign(id) => module
            .foreign_functions
            .get(id.0 as usize)
            .filter(|function| function.id == *id)
            .map(|function| {
                (
                    function
                        .parameters
                        .iter()
                        .map(|parameter| crate::lir_types::foreign_parameter_type(&parameter.ty))
                        .collect(),
                    (function.return_type != Type::Void)
                        .then(|| l::ValueType::Data(function.return_type.clone())),
                )
            }),
        l::CallTargetKind::Indirect => {
            let callee = operand_types.first()?.clone();
            let l::ValueType::Data(Type::Func(signature)) = &callee else {
                return None;
            };
            let signature = signature.clone();
            let mut parameters = vec![callee];
            parameters.extend(signature.params.iter().cloned().map(l::ValueType::Data));
            Some((
                parameters,
                (signature.ret != Type::Void).then(|| l::ValueType::Data(signature.ret.clone())),
            ))
        }
        l::CallTargetKind::Intrinsic(_) | l::CallTargetKind::BuiltinMethod(_) => module
            .operation_signatures(kind)
            .find(|signature| call_parameters_match(operand_types, &signature.parameter_types))
            .map(|signature| {
                (
                    signature.parameter_types.clone(),
                    signature.return_type.clone(),
                )
            }),
    }
}

/// True for an equality that compares a nullable string by pointer.
fn nullable_string_pointer_compare(left: &Type, right: &Type) -> bool {
    let nullable_string =
        |ty: &Type| matches!(ty, Type::Nullable(inner, _) if **inner == Type::Str);
    (nullable_string(left) && *right != Type::Null)
        || (nullable_string(right) && *left != Type::Null)
}
