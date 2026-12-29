//! The LIR verifier: counted stores, structure, types, and constants.

use super::verify_dominance::{terminator_values, verify_address_invalidation, verify_dominance};
use super::verify_instruction::verify_instruction_contract;
use super::verify_raise::verify_raise_edges;
use super::verify_terminator::verify_terminator_types;
use super::*;

pub(super) fn verify_function(
    module: &l::Module,
    methods: &super::allocation::MethodBodies,
    fields: &FieldDefinitions,
    operations: &array_ownership::RecordedOperations<'_>,
    function: &l::Function,
    errors: &mut Vec<VerifyError>,
) {
    // compiler.md §440 rule 6: capture parameters require an owner environment.
    if function.is_default
        && function.default_owner.is_none()
        && function.parameters.iter().any(|p| {
            matches!(
                p.kind,
                l::ParameterKind::Capture | l::ParameterKind::OwnedEnvironment
            )
        })
    {
        errors.push(finding(
            function,
            "default function reads a capture without an owner",
        ));
    }
    // compiler.md §440 rule 6: compare the helper captures with its owner.
    if function.is_default {
        if let Some(owner_id) = function.default_owner {
            let owner = module
                .functions
                .get(owner_id.0 as usize)
                .filter(|owner| owner.id == owner_id);
            let captures = |value: &l::Function| {
                value
                    .parameters
                    .iter()
                    .filter(|parameter| {
                        matches!(
                            parameter.kind,
                            l::ParameterKind::Capture | l::ParameterKind::OwnedEnvironment
                        )
                    })
                    .map(|parameter| {
                        (
                            parameter.kind,
                            parameter.source_name.clone(),
                            value
                                .values
                                .get(parameter.value.0 as usize)
                                .map(|value| value.ty.clone()),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            if owner.is_none_or(|owner| captures(function) != captures(owner)) {
                errors.push(finding(
                    function,
                    "default function capture parameters differ from its owner",
                ));
            }
        }
    }
    verify_structure_and_types(module, methods, fields, operations, function, errors);
    verify_counted_stores(module, function, errors);
    super::verify_counted_operations::verify(module, function, errors);
    super::verify_generator_counts::verify(module, function, errors);
    super::verify_fresh_counts::verify(module, function, errors);
    super::generator_close::verify(function, errors);
    verify_raise_edges(module, methods, function, errors);
    verify_dominance(function, errors);
    super::verify_narrowing::verify_narrowing(function, errors);
    verify_address_invalidation(function, errors);
    verify_string_operands(function, errors);
    verify_suspended_storage_owners(function, errors);
}

/// A suspended derived address carries its owners (compiler.md §323 rules 1 and 3).
fn verify_suspended_storage_owners(function: &l::Function, errors: &mut Vec<VerifyError>) {
    let dependencies = crate::root_storage::value_dependencies(function);
    let origin = |value: l::ValueId| {
        function
            .liveness
            .value_origins
            .get(value.0 as usize)
            .copied()
            .unwrap_or(value)
    };
    for block in &function.blocks {
        let l::Terminator::Suspend { arguments, .. } = &block.terminator else {
            continue;
        };
        let carried = arguments
            .iter()
            .filter_map(|argument| match argument {
                l::Operand::Value(value) => Some(origin(*value)),
                l::Operand::Constant(_) => None,
            })
            .collect::<BTreeSet<_>>();
        for argument in arguments {
            let l::Operand::Value(value) = argument else {
                continue;
            };
            if !function
                .values
                .get(value.0 as usize)
                .is_some_and(|value| matches!(value.ty, l::ValueType::Address(_)))
            {
                continue;
            }
            for owner in &dependencies[value.0 as usize] {
                if !carried.contains(&origin(*owner)) {
                    errors.push(finding(function, format!("suspend in block {} carries derived address {} without storage owner {}", block.id.0, value.0, owner.0)));
                }
            }
        }
    }
}

/// §218.1 rule 2: a string operand can be null, so its only reader is the
/// string compare, which accepts null.
fn verify_string_operands(function: &l::Function, errors: &mut Vec<VerifyError>) {
    let mut comparisons = vec![0usize; function.values.len()];
    let instructions = || {
        function
            .blocks
            .iter()
            .flat_map(|block| block.instructions.iter())
    };
    for reader in instructions().filter(|reader| {
        matches!(
            reader.kind,
            l::InstructionKind::Binary(l::BinaryOp::Eq | l::BinaryOp::Ne)
        )
    }) {
        for operand in &reader.operands {
            if let l::Operand::Value(value) = operand {
                comparisons[value.0 as usize] += 1;
            }
        }
    }
    let use_counts = value_use_counts(function);
    for instruction in instructions() {
        if instruction.kind != l::InstructionKind::StringOperand {
            continue;
        }
        let Some(result) = instruction.result else {
            continue;
        };
        let index = result.0 as usize;
        if use_counts.get(index) != comparisons.get(index) {
            errors.push(finding(
                function,
                "a string operand has a reader other than a string compare",
            ));
        }
    }
}

fn verify_counted_stores(
    module: &l::Module,
    function: &l::Function,
    errors: &mut Vec<VerifyError>,
) {
    let use_counts = value_use_counts(function);
    let fresh = function
        .values
        .iter()
        .map(|value| value.fresh_owner)
        .collect::<Vec<_>>();

    for block in &function.blocks {
        let mut retains = HashMap::<l::ValueId, usize>::new();
        for (instruction_index, instruction) in block.instructions.iter().enumerate() {
            if instruction.result.is_none()
                && matches!(
                    instruction.kind,
                    l::InstructionKind::AsyncHandleRetain
                        | l::InstructionKind::AsyncHandleArrayRetain
                )
            {
                if let Some(l::Operand::Value(value)) = instruction.operands.first() {
                    *retains.entry(*value).or_default() += 1;
                }
            }
            for (operand_index, operand) in
                counted_instruction_stores(module, function, instruction)
            {
                verify_counted_store_operand(
                    function,
                    block.id,
                    &format!("instruction {instruction_index}"),
                    operand_index,
                    operand,
                    &use_counts,
                    &fresh,
                    &mut retains,
                    errors,
                );
            }
        }
        for (operand_index, operand) in counted_terminator_stores(function, &block.terminator) {
            verify_counted_store_operand(
                function,
                block.id,
                "terminator",
                operand_index,
                &operand,
                &use_counts,
                &fresh,
                &mut retains,
                errors,
            );
        }
    }
}

// Keeping the complete store-site context explicit makes every verifier
// diagnostic identify the exact counted operand that violated the invariant.
#[allow(clippy::too_many_arguments)]
fn verify_counted_store_operand(
    function: &l::Function,
    block: l::BlockId,
    site: &str,
    operand_index: usize,
    operand: &l::Operand,
    use_counts: &[usize],
    fresh: &[bool],
    retains: &mut HashMap<l::ValueId, usize>,
    errors: &mut Vec<VerifyError>,
) {
    let l::Operand::Value(value) = operand else {
        errors.push(finding(
            function,
            format!(
                "block {} {site} stores counted operand {operand_index} ({operand:?}) without an owner",
                block.0
            ),
        ));
        return;
    };
    let single_use_fresh = fresh.get(value.0 as usize).copied().unwrap_or(false)
        && use_counts.get(value.0 as usize).copied() == Some(1);
    if single_use_fresh {
        return;
    }
    if let Some(available) = retains.get_mut(value) {
        if *available != 0 {
            *available -= 1;
            return;
        }
    }
    errors.push(finding(
        function,
        format!(
            "block {} {site} stores counted operand {operand_index} (value {}) without a fresh single-use owner or a preceding retain",
            block.0, value.0
        ),
    ));
}

pub(super) fn counted_instruction_stores<'i>(
    module: &l::Module,
    function: &l::Function,
    instruction: &'i l::Instruction,
) -> Vec<(usize, &'i l::Operand)> {
    let start = match &instruction.kind {
        l::InstructionKind::StoreLocal(_) | l::InstructionKind::StoreGlobal(_) => Some(0),
        l::InstructionKind::StoreAddress
        | l::InstructionKind::TaskGroup(hir::TaskGroupOperation::Add) => Some(1),
        l::InstructionKind::ArrayLiteral | l::InstructionKind::ArraySpreadLiteral(_) => Some(0),
        l::InstructionKind::Call(target)
            if target.kind == l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend) =>
        {
            if matches!(
                instruction
                    .operands
                    .get(1)
                    .and_then(|operand| operand_type(function, operand)),
                Some(l::ValueType::Data(Type::FixedArray(..)))
            ) {
                Some(1)
            } else {
                None
            }
        }
        l::InstructionKind::Call(target) => {
            if let Some(name) =
                array_ownership::array_operation_name(&module.intrinsic_operations, &target.kind)
            {
                if name == "Unshift" {
                    Some(1)
                } else {
                    None
                }
            } else if let Some(name) =
                array_ownership::map_operation_name(&module.intrinsic_operations, &target.kind)
            {
                if name == "Set" {
                    Some(2)
                } else {
                    None
                }
            } else {
                counted_operand_start(function, &target.kind)
            }
        }
        l::InstructionKind::AsyncHandleCreate(target) => match target.kind {
            l::CallTargetKind::Function(_) => Some(0),
            l::CallTargetKind::Method(_) => Some(1),
            _ => None,
        },
        _ => None,
    };
    start
        .into_iter()
        .flat_map(|start| instruction.operands.iter().enumerate().skip(start))
        .filter(|(index, operand)| {
            if matches!(&instruction.kind, l::InstructionKind::ArraySpreadLiteral(spreads)
                if spreads.get(*index) == Some(&Some(l::SpreadKind::Array)))
            {
                return false;
            }
            operand_type(function, operand)
                .as_ref()
                .is_some_and(is_async_owner_type)
        })
        .collect()
}

pub(super) fn counted_terminator_stores(
    function: &l::Function,
    terminator: &l::Terminator,
) -> Vec<(usize, l::Operand)> {
    match terminator {
        l::Terminator::Return { value, .. } => value
            .iter()
            .filter(|operand| {
                operand_type(function, operand).is_some_and(|ty| is_async_owner_type(&ty))
            })
            .cloned()
            .map(|operand| (0, operand))
            .collect(),
        l::Terminator::Suspend {
            kind: l::SuspendKind::Yield(Some(value)),
            ..
        } if value_type(function, *value).is_some_and(is_async_owner_type) => {
            vec![(0, l::Operand::Value(*value))]
        }
        l::Terminator::Suspend {
            kind: l::SuspendKind::AsyncCall { target, operands },
            ..
        } => {
            let start = counted_operand_start(function, &target.kind);
            start
                .into_iter()
                .flat_map(|start| operands.iter().copied().enumerate().skip(start))
                .filter(|(_, value)| value_type(function, *value).is_some_and(is_async_owner_type))
                .map(|(index, value)| (index, l::Operand::Value(value)))
                .collect()
        }
        _ => Vec::new(),
    }
}

// These indices describe stores. Borrowed receivers are not stores.
// The consumption check visits every fresh owner, including operand zero.
fn counted_operand_start(function: &l::Function, kind: &l::CallTargetKind) -> Option<usize> {
    match kind {
        l::CallTargetKind::LambdaSelf(_) => Some(
            function
                .parameters
                .iter()
                .take_while(|parameter| parameter.kind != l::ParameterKind::Explicit)
                .count(),
        ),
        l::CallTargetKind::Function(_) | l::CallTargetKind::Intrinsic(_) => Some(0),
        l::CallTargetKind::StaticClosure(_)
        | l::CallTargetKind::ClosureDefault { .. }
        | l::CallTargetKind::Method(_)
        | l::CallTargetKind::Indirect
        | l::CallTargetKind::BuiltinMethod(_) => Some(1),
        l::CallTargetKind::Foreign(_) => None,
    }
}

fn value_use_counts(function: &l::Function) -> Vec<usize> {
    let mut counts = vec![0; function.values.len()];
    for block in &function.blocks {
        for instruction in &block.instructions {
            for operand in &instruction.operands {
                if let l::Operand::Value(value) = operand {
                    if let Some(count) = counts.get_mut(value.0 as usize) {
                        *count += 1;
                    }
                }
            }
        }
        for value in terminator_values(&block.terminator) {
            if let Some(count) = counts.get_mut(value.0 as usize) {
                *count += 1;
            }
        }
    }
    counts
}

pub(super) fn finding(function: &l::Function, message: impl Into<String>) -> VerifyError {
    VerifyError {
        message: format!(
            "function {} (`{}`): {}",
            function.id.0,
            function.source_name,
            message.into()
        ),
    }
}

fn verify_structure_and_types(
    module: &l::Module,
    methods: &super::allocation::MethodBodies,
    fields: &FieldDefinitions,
    operations: &array_ownership::RecordedOperations<'_>,
    function: &l::Function,
    errors: &mut Vec<VerifyError>,
) {
    for block in &function.blocks {
        for edge in block.terminator.targets() {
            if edge.ownership.len() != edge.arguments.len() {
                errors.push(finding(
                    function,
                    format!(
                        "block {} edge to {} needs one ownership flag per argument",
                        block.id.0, edge.block.0
                    ),
                ));
            }
        }
    }
    let mut definitions = vec![0_u32; function.values.len()];
    if function
        .blocks
        .get(function.entry.0 as usize)
        .is_none_or(|block| block.id != function.entry)
    {
        errors.push(finding(
            function,
            format!("entry block {} is missing", function.entry.0),
        ));
    }
    for (index, local) in function.locals.iter().enumerate() {
        if local.id.0 as usize != index {
            errors.push(finding(
                function,
                format!("local table index {index} carries id {}", local.id.0),
            ));
        }
    }
    for (index, value) in function.values.iter().enumerate() {
        if value.id.0 as usize != index {
            errors.push(finding(
                function,
                format!("value table index {index} carries id {}", value.id.0),
            ));
        }
    }
    for parameter in &function.parameters {
        count_definition(function, parameter.value, &mut definitions, errors);
        if function
            .values
            .get(parameter.value.0 as usize)
            .is_some_and(|value| value.fresh_owner)
        {
            errors.push(finding(
                function,
                format!(
                    "parameter value {} is marked as a fresh async owner",
                    parameter.value.0
                ),
            ));
        }
        if let Some(storage) = parameter.storage {
            let parameter_type = value_type(function, parameter.value);
            if function
                .locals
                .get(storage.0 as usize)
                .is_none_or(|local| local.id != storage || Some(&local.ty) != parameter_type)
            {
                errors.push(finding(
                    function,
                    format!(
                        "parameter value {} has invalid address-taken storage {}",
                        parameter.value.0, storage.0
                    ),
                ));
            }
        }
    }
    for (block_index, block) in function.blocks.iter().enumerate() {
        if block.id.0 as usize != block_index {
            errors.push(finding(
                function,
                format!("block table index {block_index} carries id {}", block.id.0),
            ));
        }
        for parameter in &block.parameters {
            count_definition(function, *parameter, &mut definitions, errors);
        }
        for (instruction_index, instruction) in block.instructions.iter().enumerate() {
            if let Some(result) = instruction.result {
                count_definition(function, result, &mut definitions, errors);
            }
            for (operand_index, operand) in instruction.operands.iter().enumerate() {
                if operand_type(function, operand).is_none() {
                    errors.push(finding(
                        function,
                        format!(
                            "block {} instruction {instruction_index} operand {operand_index} names an unknown value",
                            block.id.0
                        ),
                    ));
                }
                verify_constant(
                    function,
                    operand,
                    &format!(
                        "block {} instruction {instruction_index} operand {operand_index}",
                        block.id.0
                    ),
                    errors,
                );
            }
            verify_instruction_contract(
                module,
                (methods, fields, operations),
                function,
                block,
                instruction_index,
                instruction,
                errors,
            );
            for invalidated in &instruction.invalidates {
                if !matches!(
                    value_type(function, *invalidated),
                    Some(l::ValueType::Data(Type::Array(_)))
                ) {
                    errors.push(finding(
                        function,
                        format!(
                            "block {} instruction {instruction_index} invalidates non-array value {}",
                            block.id.0, invalidated.0
                        ),
                    ));
                }
            }
        }
        verify_terminator_types(module, methods, function, block, errors);
    }
    for (id, count) in definitions.into_iter().enumerate() {
        if count != 1 {
            errors.push(finding(
                function,
                format!("value {id} has {count} definitions (expected exactly one)"),
            ));
        }
    }
}

fn count_definition(
    function: &l::Function,
    value: l::ValueId,
    definitions: &mut [u32],
    errors: &mut Vec<VerifyError>,
) {
    if let Some(count) = definitions.get_mut(value.0 as usize) {
        *count += 1;
    } else {
        errors.push(finding(
            function,
            format!("definition names undeclared value {}", value.0),
        ));
    }
}

pub(super) fn value_type(function: &l::Function, value: l::ValueId) -> Option<&l::ValueType> {
    function
        .values
        .get(value.0 as usize)
        .filter(|entry| entry.id == value)
        .map(|entry| &entry.ty)
}

pub(super) fn operand_type<'a>(
    function: &'a l::Function,
    operand: &'a l::Operand,
) -> Option<l::ValueType> {
    match operand {
        l::Operand::Value(value) => value_type(function, *value).cloned(),
        l::Operand::Constant(constant) => Some(l::ValueType::Data(constant.ty.clone())),
    }
}

pub(super) fn verify_operand_type(
    function: &l::Function,
    operand: &l::Operand,
    expected: &l::ValueType,
    context: &str,
    errors: &mut Vec<VerifyError>,
) {
    match operand_type(function, operand) {
        Some(actual) if actual == *expected => {}
        Some(actual) => errors.push(finding(
            function,
            format!("{context} has type {actual:?}, expected {expected:?}"),
        )),
        None => errors.push(finding(
            function,
            format!("{context} names an unknown value"),
        )),
    }
    verify_constant(function, operand, context, errors);
}

fn verify_constant(
    function: &l::Function,
    operand: &l::Operand,
    context: &str,
    errors: &mut Vec<VerifyError>,
) {
    if let l::Operand::Constant(constant) = operand {
        let valid = match constant.kind {
            l::ConstantKind::Boolean(_) => constant.ty == Type::Bool,
            l::ConstantKind::Null => matches!(
                constant.ty,
                Type::Null
                    | Type::Nullable(_, _)
                    | Type::Object
                    | Type::Class(_)
                    | Type::Array(_)
                    | Type::Map(..)
                    | Type::Set(_)
                    | Type::Worker(..)
                    | Type::Inbox(_)
                    | Type::Outbox(_)
                    | Type::Func(_)
                    | Type::Generator(_)
                    | Type::RegExp
            ),
            l::ConstantKind::FloatBits(_) => {
                matches!(constant.ty, Type::F16 | Type::F32 | Type::F64)
            }
            l::ConstantKind::Integer(_) => matches!(
                constant.ty,
                Type::I8
                    | Type::U8
                    | Type::I16
                    | Type::U16
                    | Type::I32
                    | Type::U32
                    | Type::I64
                    | Type::U64
                    | Type::F16
                    | Type::Date
                    | Type::Enum(_)
                    | Type::StringAlias(_)
            ),
        };
        if !valid {
            errors.push(finding(
                function,
                format!(
                    "{context} has an invalid constant/type pairing: {:?}",
                    constant
                ),
            ));
        }
    }
}

#[cfg(test)]
mod switch_tests {
    use super::*;
    use subscript_compiler::{check_program, SourceFile};

    #[test]
    fn verifier_rejects_a_switch_with_no_arm() {
        // Cost: Lower an empty function and verify one constructed terminator; no native compiler.
        let checked = check_program(&[SourceFile::new(
            "switch.ts",
            "export function main(): void {}",
        )])
        .expect("valid source");
        let mut module = lower_module(&checked).expect("valid LIR");
        let function = module
            .functions
            .iter_mut()
            .find(|function| function.source_name == "main")
            .unwrap();
        let block = &mut function.blocks[0];
        block.terminator = l::Terminator::Switch {
            value: l::Operand::Constant(l::Constant {
                ty: Type::I32,
                kind: l::ConstantKind::Integer(1),
            }),
            arms: Vec::new(),
            default: l::BlockTarget {
                block: block.id,
                arguments: Vec::new(),
                ownership: Vec::new(),
            },
        };
        let errors = verify_module(&module).expect_err("a switch requires an arm");
        assert!(
            errors
                .iter()
                .any(|error| error.to_string().contains("switch has no arm")),
            "{errors:?}"
        );
    }

    #[test]
    fn default_only_switch_lowers_without_a_switch_terminator() {
        // Cost: Lower one small corpus entry; no interpreter or native compiler.
        let checked = check_program(&[SourceFile::new(
            "switch.ts",
            include_str!("../../../corpus/accept/a396-default-only-switch.ts"),
        )])
        .expect("valid source");
        let module = lower_module(&checked).expect("valid LIR");
        assert!(!module
            .functions
            .iter()
            .flat_map(|function| &function.blocks)
            .any(|block| matches!(block.terminator, l::Terminator::Switch { .. })));
    }
}
