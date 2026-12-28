//! Ordered spreads use one result and verify independent element types.
use subscript_codegen::lir::{lower_module, verify_module};
use subscript_compiler::{lir as l, SourceFile, Type};

#[test]
fn append_rejects_an_incompatible_source_element() {
    let hir = subscript_compiler::check_program(&[SourceFile::new(
        "append.ts",
        "export function main():void { const xs:i32[]=[1]; const f=():i32=>2; const r=[...xs,f()]; print(`${r.length}`); }",
    )]).expect("check");
    let mut module = lower_module(&hir).expect("lower");
    let function = module.functions.iter_mut().find(|function| function.blocks.iter().any(|block| block.instructions.iter().any(|instruction| matches!(&instruction.kind, l::InstructionKind::Call(target) if target.kind == l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend))))).expect("append function");
    let source = function.blocks.iter().flat_map(|block| &block.instructions).find_map(|instruction| {
        if matches!(&instruction.kind, l::InstructionKind::Call(target) if target.kind == l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend)) {
            if let l::Operand::Value(value) = instruction.operands[1] { return Some(value); }
        }
        None
    }).expect("source");
    function.values[source.0 as usize].ty = l::ValueType::Data(Type::Array(Box::new(Type::Str)));
    let findings = verify_module(&module).expect_err("reject incompatible elements");
    assert!(findings.iter().any(|finding| finding
        .message
        .contains("append element representations disagree")));
}

#[test]
fn append_rejects_wrong_arity_and_reserve_type() {
    let hir = subscript_compiler::check_program(&[SourceFile::new("append.ts",
        "export function main():void { const xs:i32[]=[1]; const f=():i32=>2; const r=[...xs,f()]; print(`${r.length}`); }")]).expect("check");
    let module = lower_module(&hir).expect("lower");
    for wrong_count in [false, true] {
        let mut broken = module.clone();
        for instruction in broken
            .functions
            .iter_mut()
            .flat_map(|f| &mut f.blocks)
            .flat_map(|b| &mut b.instructions)
        {
            if matches!(&instruction.kind, l::InstructionKind::Call(target) if target.kind == l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend))
            {
                if wrong_count {
                    instruction.operands.pop();
                } else {
                    instruction.operands[2] = l::Operand::Constant(l::Constant {
                        ty: Type::Bool,
                        kind: l::ConstantKind::Boolean(false),
                    });
                }
            }
        }
        assert!(verify_module(&broken)
            .expect_err("invalid signature")
            .iter()
            .any(|e| e.message.contains("append signature is invalid")));
    }
}

#[test]
fn fixed_append_requires_an_acquire_and_rejects_array_count_action() {
    let hir = subscript_compiler::check_program(&[SourceFile::new("fixed.ts",
        "function* g():Generator<i32>{yield 1;} export function main():void { const xs:FixedArray<Generator<i32>,2>=[g(),g()]; const r=[...xs,g()]; for(const it of r) for(const n of it) print(`${n}`); }")]).expect("check");
    let module = lower_module(&hir).expect("lower");
    for wrong_action in [false, true] {
        let mut broken = module.clone();
        for function in &mut broken.functions {
            for block in &mut function.blocks {
                if !wrong_action {
                    block.instructions.retain(|instruction| {
                        instruction.kind != l::InstructionKind::AsyncHandleArrayRetain
                    });
                } else {
                    for instruction in &mut block.instructions {
                        if matches!(&instruction.kind, l::InstructionKind::Call(target) if target.kind == l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend))
                        {
                            instruction.count_action = Some(l::CountAction::for_type(
                                &Type::Array(Box::new(Type::Generator(Box::new(Type::I32)))),
                            ));
                        }
                    }
                }
            }
        }
        let errors = verify_module(&broken).expect_err("reject invalid append owner action");
        assert!(
            errors
                .iter()
                .any(|error| error.message.contains(if wrong_action {
                    "wrong count action"
                } else {
                    "without a fresh single-use owner or a preceding retain"
                })),
            "{errors:?}"
        );
    }
}

#[test]
fn append_accepts_nullable_reference_widening() {
    let hir = subscript_compiler::check_program(&[SourceFile::new("nullable.ts",
        "class A { n:i32=1; } export function main():void { const xs:A[]=[new A()]; const fx:FixedArray<null,2>=[null,null]; const f=():null=>null; const a:(A|null)[]=[...xs,f()]; const b:(A|null)[]=[...fx,new A()]; print(`${a.length+b.length}`); }")]).expect("check");
    let module = lower_module(&hir).expect("nullable reference sources lower");
    verify_module(&module).expect("nullable reference sources verify");
}

#[test]
fn dynamic_append_checks_the_source_count_action() {
    for (element, values) in [("i32", "1"), ("Generator<i32>", "g()")] {
        let source = format!("function* g():Generator<i32>{{yield 1;}} export function main():void {{ const xs:{element}[]=[{values}]; const f=():{element}=>{values}; const r=[...xs,f()]; print(`${{r.length}}`); }}");
        let hir =
            subscript_compiler::check_program(&[SourceFile::new("dynamic.ts", source)]).unwrap();
        let mut module = lower_module(&hir).unwrap();
        for instruction in module
            .functions
            .iter_mut()
            .flat_map(|f| &mut f.blocks)
            .flat_map(|b| &mut b.instructions)
        {
            if matches!(&instruction.kind, l::InstructionKind::Call(target) if target.kind == l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend))
            {
                instruction.count_action = Some(l::CountAction::for_type(&if element == "i32" {
                    Type::Generator(Box::new(Type::I32))
                } else {
                    Type::I32
                }));
            }
        }
        let errors = verify_module(&module).expect_err("wrong dynamic source action");
        assert!(
            errors
                .iter()
                .any(|e| e.message.contains("wrong count action")),
            "{errors:?}"
        );
    }
}

#[test]
fn append_rejects_source_kinds_and_target_metadata() {
    let hir = subscript_compiler::check_program(&[SourceFile::new("append.ts",
        "export function main():void { const xs:i32[]=[1]; const f=():i32=>2; const r=[...xs,f()]; print(`${r.length}`); }")]).unwrap();
    let module = lower_module(&hir).unwrap();
    for case in 0..5 {
        let mut broken = module.clone();
        for f in &mut broken.functions {
            for instruction in f.blocks.iter_mut().flat_map(|b| &mut b.instructions) {
                if let l::InstructionKind::Call(target) = &mut instruction.kind {
                    if target.kind
                        != l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend)
                    {
                        continue;
                    }
                    match case {
                        0..=2 => {
                            if let l::Operand::Value(v) = instruction.operands[1] {
                                f.values[v.0 as usize].ty = l::ValueType::Data(match case {
                                    0 => Type::Set(Box::new(Type::Str)),
                                    1 => Type::Str,
                                    _ => Type::FixedArray(Box::new(Type::Str), 1),
                                });
                            }
                        }
                        3 => target.return_type = Some(l::ValueType::Data(Type::Bool)),
                        _ => target.parameter_types.push(l::ValueType::Data(Type::I32)),
                    }
                }
            }
        }
        let errors = verify_module(&broken).expect_err("invalid append");
        let message = if case < 3 {
            "append element representations disagree"
        } else {
            "append signature is invalid"
        };
        assert!(
            errors.iter().any(|e| e.message.contains(message)),
            "{errors:?}"
        );
    }
}

#[test]
fn fixed_append_rejects_a_retain_of_another_value() {
    let hir = subscript_compiler::check_program(&[SourceFile::new("fixed.ts",
        "function* g():Generator<i32>{yield 1;} export function main():void { const xs:FixedArray<Generator<i32>,2>=[g(),g()]; const r=[...xs,g()]; print(`${r.length}`); }")]).unwrap();
    let mut module = lower_module(&hir).unwrap();
    for f in &mut module.functions {
        for b in &mut f.blocks {
            let other = b.instructions.iter().find_map(|i| match &i.kind {
                l::InstructionKind::Call(t)
                    if t.kind
                        == l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend) =>
                {
                    Some(i.operands[0].clone())
                }
                _ => None,
            });
            if let Some(other) = other {
                for i in &mut b.instructions {
                    if i.kind == l::InstructionKind::AsyncHandleArrayRetain {
                        i.operands[0] = other.clone();
                    }
                }
            }
        }
    }
    let errors = verify_module(&module).expect_err("wrong retain source");
    assert!(
        errors.iter().any(|e| e
            .message
            .contains("without a fresh single-use owner or a preceding retain")),
        "{errors:?}"
    );
}
