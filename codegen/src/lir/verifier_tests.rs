//! Verifier tests enforce the LIR graph, type, and ownership contracts.

use super::*;

fn pos() -> Pos {
    Pos::new("verifier.ts", 1, 1)
}

fn base_module() -> l::Module {
    let array_type = Type::Array(Box::new(Type::I32));
    let address_type = l::ValueType::Address(l::AddressType {
        pointee: Type::I32,
        array_base: Some(l::ValueId(0)),
    });
    let function = l::Function {
        symbol: None,
        lambda_group: None,
        id: l::FunctionId(0),
        source_name: "verify".to_string(),
        kind: l::FunctionKind::Free,
        exported: false,
        is_generator: false,
        is_async: false,
        creation_traps: Vec::new(),
        host_entry_traps: None,
        can_raise: false,
        parameters: vec![l::Parameter {
            storage: Some(l::LocalId(0)),
            value: l::ValueId(0),
            source_name: "array".to_string(),
            kind: l::ParameterKind::Explicit,
            pos: pos(),
        }],
        return_type: Type::Void,
        locals: vec![l::Local {
            id: l::LocalId(0),
            source_name: "array".to_string(),
            ty: l::ValueType::Data(array_type.clone()),
            storage: l::LocalStorageClass::Activation,
            mutable: true,
            pos: pos(),
        }],
        values: vec![
            l::Value {
                id: l::ValueId(0),
                ty: l::ValueType::Data(array_type.clone()),
                fresh_owner: false,
                source_name: Some("array".to_string()),
            },
            l::Value {
                id: l::ValueId(1),
                ty: address_type.clone(),
                fresh_owner: false,
                source_name: None,
            },
            l::Value {
                id: l::ValueId(2),
                ty: l::ValueType::Data(Type::I32),
                fresh_owner: false,
                source_name: None,
            },
        ],
        liveness: l::Liveness::default(),
        blocks: vec![l::BasicBlock {
            id: l::BlockId(0),
            source_name: Some("entry".to_string()),
            parameters: Vec::new(),
            instructions: vec![
                l::Instruction {
                    count_action: None,
                    result: Some(l::ValueId(1)),
                    kind: l::InstructionKind::AddressOfIndex { checked: true },
                    operands: vec![
                        l::Operand::Value(l::ValueId(0)),
                        l::Operand::Constant(l::Constant {
                            ty: Type::I32,
                            kind: l::ConstantKind::Integer(0),
                        }),
                    ],
                    invalidates: Vec::new(),
                    traps: vec![
                        l::Trap {
                            kind: l::TrapKind::DevOnlyLifetime(0),
                            pos: pos(),
                        },
                        l::Trap {
                            kind: l::TrapKind::IndexRead,
                            pos: pos(),
                        },
                    ],
                    pos: pos(),
                },
                l::Instruction {
                    count_action: None,
                    result: Some(l::ValueId(2)),
                    kind: l::InstructionKind::LoadAddress,
                    operands: vec![l::Operand::Value(l::ValueId(1))],
                    invalidates: Vec::new(),
                    traps: Vec::new(),
                    pos: pos(),
                },
            ],
            terminator: l::Terminator::Return {
                value: None,
                pos: pos(),
            },
        }],
        entry: l::BlockId(0),
        pos: pos(),
    };
    l::Module {
        host_entries: Vec::new(),
        entry: Some(l::FunctionId(0)),
        async_roots: Vec::new(),
        classes: Vec::new(),
        enums: Vec::new(),
        string_aliases: Vec::new(),
        globals: Vec::new(),
        foreign_functions: Vec::new(),
        functions: vec![function],
        worker_entries: Vec::new(),
        intrinsic_operations: intrinsic_operations(),
        initializer: None,
    }
}

fn wrong_declared_call_module(kind: l::CallTargetKind) -> l::Module {
    let callee = l::Function {
        symbol: None,
        lambda_group: None,
        id: l::FunctionId(0),
        source_name: "declared".to_string(),
        kind: l::FunctionKind::Free,
        exported: false,
        is_generator: false,
        is_async: false,
        creation_traps: Vec::new(),
        host_entry_traps: None,
        can_raise: false,
        parameters: vec![l::Parameter {
            storage: None,
            value: l::ValueId(0),
            source_name: "value".to_string(),
            kind: l::ParameterKind::Explicit,
            pos: pos(),
        }],
        return_type: Type::I32,
        locals: Vec::new(),
        values: vec![l::Value {
            id: l::ValueId(0),
            ty: l::ValueType::Data(Type::I32),
            fresh_owner: false,
            source_name: Some("value".to_string()),
        }],
        liveness: l::Liveness::default(),
        blocks: vec![l::BasicBlock {
            id: l::BlockId(0),
            source_name: Some("entry".to_string()),
            parameters: Vec::new(),
            instructions: Vec::new(),
            terminator: l::Terminator::Return {
                value: Some(l::Operand::Value(l::ValueId(0))),
                pos: pos(),
            },
        }],
        entry: l::BlockId(0),
        pos: pos(),
    };
    let caller = l::Function {
        symbol: None,
        lambda_group: None,
        id: l::FunctionId(1),
        source_name: "caller".to_string(),
        kind: l::FunctionKind::Free,
        exported: false,
        is_generator: false,
        is_async: false,
        creation_traps: Vec::new(),
        host_entry_traps: None,
        can_raise: false,
        parameters: Vec::new(),
        return_type: Type::Void,
        locals: Vec::new(),
        values: vec![
            l::Value {
                id: l::ValueId(0),
                ty: l::ValueType::Data(Type::Str),
                fresh_owner: false,
                source_name: None,
            },
            l::Value {
                id: l::ValueId(1),
                ty: l::ValueType::Data(Type::Bool),
                fresh_owner: false,
                source_name: None,
            },
        ],
        liveness: l::Liveness::default(),
        blocks: vec![l::BasicBlock {
            id: l::BlockId(0),
            source_name: Some("entry".to_string()),
            parameters: Vec::new(),
            instructions: vec![
                l::Instruction {
                    count_action: None,
                    result: Some(l::ValueId(0)),
                    kind: l::InstructionKind::StringLiteral("wrong".to_string()),
                    operands: Vec::new(),
                    invalidates: Vec::new(),
                    traps: Vec::new(),
                    pos: pos(),
                },
                l::Instruction {
                    count_action: None,
                    result: Some(l::ValueId(1)),
                    kind: l::InstructionKind::Call(l::CallTarget {
                        kind,
                        parameter_types: vec![
                            l::ValueType::Data(Type::Str),
                            l::ValueType::Data(Type::I32),
                            l::ValueType::Data(Type::I32),
                        ],
                        return_type: Some(l::ValueType::Data(Type::Bool)),
                    }),
                    operands: vec![
                        l::Operand::Value(l::ValueId(0)),
                        l::Operand::Constant(l::Constant {
                            ty: Type::I32,
                            kind: l::ConstantKind::Integer(1),
                        }),
                        l::Operand::Constant(l::Constant {
                            ty: Type::I32,
                            kind: l::ConstantKind::Integer(2),
                        }),
                    ],
                    invalidates: Vec::new(),
                    traps: Vec::new(),
                    pos: pos(),
                },
            ],
            terminator: l::Terminator::Return {
                value: None,
                pos: pos(),
            },
        }],
        entry: l::BlockId(0),
        pos: pos(),
    };
    l::Module {
        host_entries: Vec::new(),
        entry: Some(l::FunctionId(0)),
        async_roots: Vec::new(),
        classes: Vec::new(),
        enums: Vec::new(),
        string_aliases: Vec::new(),
        globals: Vec::new(),
        foreign_functions: Vec::new(),
        functions: vec![callee, caller],
        worker_entries: Vec::new(),
        intrinsic_operations: intrinsic_operations(),
        initializer: None,
    }
}

fn hand_built_call_module(
    kind: l::CallTargetKind,
    declared_parameters: Vec<l::ValueType>,
    declared_return: Option<l::ValueType>,
    actual_parameters: Vec<l::ValueType>,
    actual_return: Option<l::ValueType>,
) -> l::Module {
    hand_built_call_module_with_count(
        kind,
        declared_parameters,
        declared_return,
        actual_parameters,
        actual_return,
        None,
        Vec::new(),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn hand_built_call_module_with_count(
    kind: l::CallTargetKind,
    declared_parameters: Vec<l::ValueType>,
    declared_return: Option<l::ValueType>,
    actual_parameters: Vec<l::ValueType>,
    actual_return: Option<l::ValueType>,
    count_action: Option<l::CountAction>,
    traps: Vec<l::Trap>,
) -> l::Module {
    let operation_target = match &kind {
        l::CallTargetKind::Intrinsic(intrinsic) => {
            Some(l::CallSignatureTarget::Intrinsic(intrinsic.clone()))
        }
        l::CallTargetKind::BuiltinMethod(method) => {
            Some(l::CallSignatureTarget::BuiltinMethod(*method))
        }
        l::CallTargetKind::LambdaSelf(_)
        | l::CallTargetKind::Function(_)
        | l::CallTargetKind::StaticClosure(_)
        | l::CallTargetKind::ClosureDefault { .. }
        | l::CallTargetKind::Method(_)
        | l::CallTargetKind::Foreign(_)
        | l::CallTargetKind::Indirect => None,
    };
    let target_parameters = if operation_target.is_some() {
        Vec::new()
    } else {
        declared_parameters.clone()
    };
    let parameters = actual_parameters
        .iter()
        .enumerate()
        .map(|(index, _)| l::Parameter {
            storage: None,
            value: l::ValueId(index as u32),
            source_name: format!("arg{index}"),
            kind: l::ParameterKind::Explicit,
            pos: pos(),
        })
        .collect::<Vec<_>>();
    let mut values = actual_parameters
        .into_iter()
        .enumerate()
        .map(|(index, ty)| l::Value {
            id: l::ValueId(index as u32),
            ty,
            fresh_owner: false,
            source_name: Some(format!("arg{index}")),
        })
        .collect::<Vec<_>>();
    let result = actual_return.map(|ty| {
        let id = l::ValueId(values.len() as u32);
        values.push(l::Value {
            id,
            ty,
            fresh_owner: false,
            source_name: None,
        });
        id
    });
    let operands = parameters
        .iter()
        .map(|parameter| l::Operand::Value(parameter.value))
        .collect();
    let function = l::Function {
        symbol: None,
        lambda_group: None,
        id: l::FunctionId(0),
        source_name: "hand-built-caller".to_string(),
        kind: l::FunctionKind::Free,
        exported: false,
        is_generator: false,
        is_async: false,
        creation_traps: Vec::new(),
        host_entry_traps: None,
        can_raise: false,
        parameters,
        return_type: Type::Void,
        locals: Vec::new(),
        values,
        liveness: l::Liveness::default(),
        blocks: vec![l::BasicBlock {
            id: l::BlockId(0),
            source_name: Some("entry".to_string()),
            parameters: Vec::new(),
            instructions: vec![l::Instruction {
                count_action,
                result,
                kind: l::InstructionKind::Call(l::CallTarget {
                    kind,
                    parameter_types: target_parameters,
                    return_type: declared_return.clone(),
                }),
                operands,
                invalidates: Vec::new(),
                traps,
                pos: pos(),
            }],
            terminator: l::Terminator::Return {
                value: None,
                pos: pos(),
            },
        }],
        entry: l::BlockId(0),
        pos: pos(),
    };
    let mut intrinsic_operations = intrinsic_operations();
    if let (Some(row), Some(target)) = (intrinsic_operations.first_mut(), operation_target) {
        row.signatures.push(l::CallSignature {
            target,
            parameter_types: declared_parameters,
            return_type: declared_return,
        });
    }
    l::Module {
        host_entries: Vec::new(),
        entry: Some(l::FunctionId(0)),
        async_roots: Vec::new(),
        classes: Vec::new(),
        enums: Vec::new(),
        string_aliases: Vec::new(),
        globals: Vec::new(),
        foreign_functions: Vec::new(),
        functions: vec![function],
        worker_entries: Vec::new(),
        intrinsic_operations,
        initializer: None,
    }
}

#[test]
fn valid_address_graph_passes() {
    verify_module(&base_module()).expect("valid graph");
}

#[test]
fn checked_index_without_bounds_trap_is_rejected() {
    let mut module = base_module();
    module.functions[0].blocks[0].instructions[0].traps.clear();
    let errors = verify_module(&module).expect_err("missing bounds trap must fail");
    assert!(errors.iter().any(|error| error
        .message
        .contains("index address check disagrees with its bounds trap")));
}

#[test]
fn missing_module_entry_is_rejected() {
    let mut module = base_module();
    module.entry = Some(l::FunctionId(99));
    let errors = verify_module(&module).expect_err("missing module entry must fail");
    assert!(errors.iter().any(|error| error
        .message
        .contains("module entry function 99 is missing")));
}

#[test]
fn entryless_module_is_valid() {
    let mut module = base_module();
    module.entry = None;
    verify_module(&module).expect("host-callable entryless module is valid");
}

#[test]
fn invalid_async_root_is_rejected() {
    let mut module = base_module();
    module.async_roots.push(l::FunctionId(0));
    let errors = verify_module(&module).expect_err("invalid async root must fail");
    assert!(errors.iter().any(|error| error
        .message
        .contains("is not an exported zero-parameter non-entry async function")));
}

#[test]
fn address_use_after_invalidation_is_rejected() {
    let mut module = base_module();
    let function = &mut module.functions[0];
    function.values.push(l::Value {
        id: l::ValueId(3),
        ty: l::ValueType::Data(Type::Array(Box::new(Type::I32))),
        fresh_owner: false,
        source_name: None,
    });
    function.blocks[0].instructions.insert(
        1,
        l::Instruction {
            count_action: None,
            result: Some(l::ValueId(3)),
            kind: l::InstructionKind::Copy,
            operands: vec![l::Operand::Value(l::ValueId(0))],
            invalidates: vec![l::ValueId(0)],
            traps: Vec::new(),
            pos: pos(),
        },
    );
    let errors = verify_module(&module).expect_err("crossing address must fail");
    assert!(errors.iter().any(|error| error
        .message
        .contains("after array value 0 was invalidated")));
}

#[test]
fn use_before_definition_is_rejected() {
    let mut module = base_module();
    module.functions[0].blocks[0].instructions.swap(0, 1);
    let errors = verify_module(&module).expect_err("dominance must fail");
    assert!(errors
        .iter()
        .any(|error| error.message.contains("not dominated")));
}

#[test]
fn duplicate_and_missing_definitions_are_rejected() {
    let mut module = base_module();
    module.functions[0].blocks[0].instructions[1].result = Some(l::ValueId(1));
    let errors = verify_module(&module).expect_err("definition count must fail");
    assert!(errors
        .iter()
        .any(|error| error.message.contains("value 1 has 2 definitions")));
    assert!(errors
        .iter()
        .any(|error| error.message.contains("value 2 has 0 definitions")));
}

#[test]
fn operand_type_mismatch_is_rejected() {
    let mut module = base_module();
    module.functions[0].blocks[0].instructions[1].operands = vec![l::Operand::Value(l::ValueId(0))];
    let errors = verify_module(&module).expect_err("operand type must fail");
    assert!(errors
        .iter()
        .any(|error| error.message.contains("address load signature is invalid")));
}

#[test]
fn suspend_argument_arity_is_checked_against_live_in_parameters() {
    let mut module = base_module();
    let function = &mut module.functions[0];
    function.is_async = true;
    function.locals.clear();
    function.parameters[0].storage = None;
    function.values = vec![
        l::Value {
            id: l::ValueId(0),
            ty: l::ValueType::Data(Type::I32),
            fresh_owner: false,
            source_name: Some("before".to_string()),
        },
        l::Value {
            id: l::ValueId(1),
            ty: l::ValueType::Data(Type::I32),
            fresh_owner: false,
            source_name: Some("after".to_string()),
        },
    ];
    function.parameters[0].value = l::ValueId(0);
    function.blocks = vec![
        l::BasicBlock {
            id: l::BlockId(0),
            source_name: Some("entry".to_string()),
            parameters: Vec::new(),
            instructions: Vec::new(),
            terminator: l::Terminator::Suspend {
                ownership: Vec::new(),
                kind: l::SuspendKind::Async,
                pos: pos(),
                successor: l::BlockId(1),
                resume_value: None,
                arguments: Vec::new(),
                invalidates: Vec::new(),
                traps: Vec::new(),
            },
        },
        l::BasicBlock {
            id: l::BlockId(1),
            source_name: Some("resume".to_string()),
            parameters: vec![l::ValueId(1)],
            instructions: Vec::new(),
            terminator: l::Terminator::Return {
                value: None,
                pos: pos(),
            },
        },
    ];
    let errors = verify_module(&module).expect_err("missing suspend argument must fail");
    assert!(errors.iter().any(|error| error
        .message
        .contains("has 0 arguments for 1 live-in parameters")));
}

#[test]
fn call_disagreeing_with_declared_callee_is_rejected() {
    let module = wrong_declared_call_module(l::CallTargetKind::Function(l::FunctionId(0)));
    let errors = verify_module(&module).expect_err("declared call mismatch must fail");
    assert!(errors.iter().any(|error| error
        .message
        .contains("call signature disagrees with the target declaration")));
}

#[test]
fn foreign_array_call_with_raw_snapshot_operands_is_rejected() {
    // compiler.md §323 rule 3: a pointer/count pair omits the managed array.
    let snapshots = vec![
        l::ValueType::Address(l::AddressType {
            pointee: Type::I32,
            array_base: None,
        }),
        l::ValueType::Data(Type::I32),
    ];
    let foreign = l::CallTargetKind::Foreign(l::ForeignFunctionId(0));
    let mut module = hand_built_call_module(foreign, snapshots.clone(), None, snapshots, None);
    module.foreign_functions.push(l::ForeignFunction {
        completion_result: None,
        id: l::ForeignFunctionId(0),
        source_name: "consume".to_string(),
        parameters: vec![l::ForeignParameter {
            source_name: "values".to_string(),
            ty: Type::Array(Box::new(Type::I32)),
            foreign_provenance: Some(l::ForeignTypeProvenance::Descriptor {
                aggregate: "Values".to_string(),
                element: "int32_t".to_string(),
                element_const: true,
            }),
            pos: pos(),
        }],
        return_type: Type::Void,
        include: "probe.h".to_string(),
        pos: pos(),
    });
    let errors = verify_module(&module).expect_err("raw pair must fail");
    assert!(errors.iter().any(|error| error
        .message
        .contains("call signature disagrees with the target declaration")));
}

#[test]
fn intrinsic_operation_missing_from_lir_table_is_rejected() {
    let module = wrong_declared_call_module(l::CallTargetKind::Intrinsic(l::Intrinsic {
        family: l::IntrinsicFamily::Math,
        operation: 60_000,
        type_argument: None,
        worker_entry: None,
    }));
    let errors = verify_module(&module).expect_err("unknown intrinsic operation must fail");
    assert!(errors.iter().any(|error| error
        .message
        .contains("call target identity/signature is invalid")));
}

#[test]
fn intrinsic_call_with_wrong_arity_operands_and_result_is_rejected() {
    let module = hand_built_call_module(
        l::CallTargetKind::Intrinsic(l::Intrinsic {
            family: l::IntrinsicFamily::Math,
            operation: 0,
            type_argument: None,
            worker_entry: None,
        }),
        vec![l::ValueType::Data(Type::F64)],
        Some(l::ValueType::Data(Type::F64)),
        vec![l::ValueType::Data(Type::Str); 3],
        Some(l::ValueType::Data(Type::Bool)),
    );
    let errors = verify_module(&module).expect_err("wrong intrinsic call must fail");
    assert!(errors.iter().any(|error| error
        .message
        .contains("call disagrees with the signature table")));
}

#[test]
fn builtin_method_call_with_wrong_receiver_arity_and_result_is_rejected() {
    let module = hand_built_call_module(
        l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayPush),
        vec![
            l::ValueType::Data(Type::Array(Box::new(Type::I32))),
            l::ValueType::Data(Type::I32),
        ],
        None,
        vec![l::ValueType::Data(Type::Str)],
        Some(l::ValueType::Data(Type::Bool)),
    );
    let errors = verify_module(&module).expect_err("wrong built-in call must fail");
    assert!(errors.iter().any(|error| error
        .message
        .contains("call disagrees with the signature table")));
}

#[test]
fn indirect_call_is_checked_against_the_callee_function_type() {
    let function_type = Type::Func(Box::new(subscript_compiler::types::FuncType {
        callback_typedef: None,
        params: vec![Type::I32],
        ret: Type::I32,
    }));
    let module = hand_built_call_module(
        l::CallTargetKind::Indirect,
        vec![l::ValueType::Data(function_type.clone()); 3],
        Some(l::ValueType::Data(Type::Bool)),
        vec![l::ValueType::Data(function_type); 3],
        Some(l::ValueType::Data(Type::Bool)),
    );
    let errors = verify_module(&module).expect_err("wrong indirect call must fail");
    assert!(errors.iter().any(|error| {
        error
            .message
            .contains("call signature disagrees with the target declaration")
    }));
}
#[test]
fn each_counted_map_operation_requires_its_static_count_action() {
    let handle = Type::AsyncHandle(Box::new(Type::Void));
    for value in [
        handle.clone(),
        Type::Array(Box::new(handle.clone())),
        Type::Array(Box::new(Type::Array(Box::new(handle.clone())))),
        Type::FixedArray(Box::new(handle), 2),
    ] {
        let map = l::ValueType::Data(Type::Map(Box::new(Type::I32), Box::new(value.clone())));
        for (index, operation) in hir::MapFn::ALL.iter().enumerate().take(8) {
            let inputs = match operation {
                hir::MapFn::New => Vec::new(),
                hir::MapFn::Set | hir::MapFn::GetOr => vec![
                    map.clone(),
                    l::ValueType::Data(Type::I32),
                    l::ValueType::Data(value.clone()),
                ],
                hir::MapFn::Size | hir::MapFn::Clear => vec![map.clone()],
                _ => vec![map.clone(), l::ValueType::Data(Type::I32)],
            };
            let output = match operation {
                hir::MapFn::New | hir::MapFn::Set => Some(map.clone()),
                hir::MapFn::Get | hir::MapFn::GetOr => Some(l::ValueType::Data(value.clone())),
                hir::MapFn::Size => Some(l::ValueType::Data(Type::I32)),
                hir::MapFn::Clear => None,
                _ => Some(l::ValueType::Data(Type::Bool)),
            };
            let module = hand_built_call_module(
                l::CallTargetKind::Intrinsic(l::Intrinsic {
                    family: l::IntrinsicFamily::Map,
                    operation: index as u16,
                    type_argument: None,
                    worker_entry: None,
                }),
                Vec::new(),
                output.clone(),
                inputs,
                output,
            );
            let errors = verify_module(&module).expect_err("missing Map count action");
            assert!(
                errors
                    .iter()
                    .any(|error| error.message.contains("missing or wrong count action")),
                "{operation:?}: {errors:?}"
            );
        }
    }
}
#[test]
fn a_counted_map_release_requires_a_call_trap() {
    let value = Type::Array(Box::new(Type::AsyncHandle(Box::new(Type::Void))));
    let map = l::ValueType::Data(Type::Map(Box::new(Type::I32), Box::new(value.clone())));
    let operation = hir::MapFn::ALL
        .iter()
        .position(|operation| *operation == hir::MapFn::Clear)
        .expect("Map.clear");
    for guarded in [false, true] {
        let traps = if guarded {
            vec![l::Trap {
                kind: l::TrapKind::Call,
                pos: pos(),
            }]
        } else {
            Vec::new()
        };
        let module = hand_built_call_module_with_count(
            l::CallTargetKind::Intrinsic(l::Intrinsic {
                family: l::IntrinsicFamily::Map,
                operation: operation as u16,
                type_argument: None,
                worker_entry: None,
            }),
            Vec::new(),
            None,
            vec![map.clone()],
            None,
            Some(l::CountAction::for_type(&value)),
            traps,
        );
        let mut errors = Vec::new();
        verify_counted_operations::verify(&module, &module.functions[0], &mut errors);
        if guarded {
            assert!(errors.is_empty(), "{errors:?}");
        } else {
            assert!(errors
                .iter()
                .any(|error| error.message.contains("without a Call trap")));
        }
    }
}
