use super::*;

fn lower(source: &str) -> l::Module {
    let hir = subscript_compiler::check_program(&[subscript_compiler::SourceFile::new(
        "test.ts", source,
    )])
    .expect("source checks");
    crate::lir::lower_module(&hir).expect("source lowers")
}

#[test]
fn captured_boolean_has_pointee_storage() {
    // compiler.md §413.2. Cost: one source check, LIR lowering, and C emission; no C compiler or execution.
    let module = lower("function b3(start: boolean): string { let dirty = start; let n: i32 = 0; const touch = (): void => { n += 1; dirty = true; }; touch(); if (dirty) { return `dirty ${n}`; } return \"clean\"; } export function main(): void { print(b3(false)); }");
    let mut verified = 0;
    let program = super::super::emit_lir_c(&module, true).expect("C emission");
    for function in &module.functions {
        for block in &function.blocks {
            for instruction in &block.instructions {
                if let l::InstructionKind::AddressOfLocal(id) = instruction.kind {
                    if matches!(
                        function.locals[id.0 as usize].ty,
                        l::ValueType::Data(Type::Bool)
                    ) {
                        verified += 1;
                        assert!(program.source.contains(&format!("bool l{} = 0;", id.0)));
                        assert!(program.source.lines().any(|line| line.contains("bool*")
                            && line.contains(&format!("= &l{};", id.0))));
                    }
                }
            }
        }
    }
    assert!(verified >= 1);
}

#[test]
fn mismatched_local_address_stops_emission() {
    // compiler.md §413.2. Cost: one source check, LIR lowering, and rejected C emission; no C compiler or execution.
    let mut module = lower("export function main(): void { let flag = false; const f = (): void => { flag = true; }; f(); print(`${flag}`); }");
    let mut changed = false;
    for function in &mut module.functions {
        for block in &function.blocks {
            for instruction in &block.instructions {
                if let l::InstructionKind::AddressOfLocal(_) = instruction.kind {
                    let result = instruction.result.expect("address result");
                    if let l::ValueType::Address(address) =
                        &mut function.values[result.0 as usize].ty
                    {
                        address.pointee = Type::I32;
                        changed = true;
                    }
                }
            }
        }
    }
    assert!(changed);
    let error = Emitter::new(&module)
        .expect("emitter")
        .emit(true)
        .expect_err("address mismatch");
    assert!(
        error.contains("local") && error.contains("bool") && error.contains("int32_t"),
        "{error}"
    );
}

#[test]
fn unaddressed_boolean_keeps_value_storage() {
    // compiler.md §413.2. Cost: one source check and LIR lowering; no C compiler or execution.
    let mut module = lower("export function main(): void { let flag = false; for (let i = 0; i < 3; i += 1) { if (i > 0) { flag = !flag; } } print(`${flag}`); }");
    // compiler.md §413 rule 4: this source uses SSA; add an unaddressed LIR slot.
    let function = module
        .functions
        .iter_mut()
        .find(|function| function.source_name == "main")
        .expect("main");
    let id = l::LocalId(function.locals.len() as u32);
    function.locals.push(l::Local {
        source_name: "flag".into(),
        mutable: true,
        pos: function.pos.clone(),
        id,
        ty: l::ValueType::Data(Type::Bool),
        storage: l::LocalStorageClass::Activation,
    });
    let program = super::super::emit_lir_c(&module, true).expect("C emission");
    assert!(program.source.contains(&format!("int32_t l{} = 0;", id.0)));
}

#[test]
fn global_boolean_storage_matches_address() {
    // compiler.md §413.2. Cost: one source check, LIR lowering, and C emission; no C compiler or execution.
    let mut module = lower("let globalFlag = false; export function main(): void { let flag = false; const f = (): void => { flag = true; }; f(); print(`${flag} ${globalFlag}`); }");
    let global = module
        .globals
        .iter()
        .find(|global| global.source_name == "globalFlag")
        .expect("global")
        .id;
    for function in &mut module.functions {
        for block in &mut function.blocks {
            for instruction in &mut block.instructions {
                if matches!(instruction.kind, l::InstructionKind::AddressOfLocal(_)) {
                    instruction.kind = l::InstructionKind::AddressOfGlobal(global);
                }
            }
        }
    }
    let program = super::super::emit_lir_c(&module, true).expect("C emission");
    assert!(program.source.contains(&format!("bool g{};", global.0)));
    assert!(program.source.lines().any(|line| line.contains("bool*")
        && line.contains(&format!("= &subscript_globals(ctx)->g{};", global.0))));
}
