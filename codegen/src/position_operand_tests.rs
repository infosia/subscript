//! Native caller-position forwarding and reserved-position guards (§426 rules 2–4).
use subscript_compiler::{check_program, hir::PositionSource, lir as l, Pos, SourceFile};

fn reserved_own_module() -> l::Module {
    let hir = check_program(&[SourceFile::entry(
        "position.ts",
        "export function main(): void { let x: i32 = 0; print(`${10 / x}`); }",
    )])
    .unwrap();
    let mut module = crate::lir::lower_module(&hir).unwrap();
    let function = module
        .functions
        .iter_mut()
        .find(|f| f.source_name == "main")
        .unwrap();
    let instruction = function
        .blocks
        .iter_mut()
        .flat_map(|b| &mut b.instructions)
        .find(|i| !i.traps.is_empty())
        .unwrap();
    instruction.pos = Pos::caller_position();
    for trap in &mut instruction.traps {
        trap.pos = Pos::caller_position();
    }
    module
}

#[test]
fn c_reserved_position_table_is_internal_error() {
    let error = crate::cemit::emit_unverified_test(&reserved_own_module())
        .err()
        .unwrap();
    assert!(
        error.to_string().contains("reserved caller position"),
        "{error}"
    );
}

#[test]
fn jit_reserved_position_table_is_internal_error() {
    let builder =
        cranelift_jit::JITBuilder::new(cranelift_module::default_libcall_names()).unwrap();
    let mut jit = cranelift_jit::JITModule::new(builder);
    let error = crate::lower::lower_unverified(
        &mut jit,
        &reserved_own_module(),
        crate::lower::LowerOptions::default(),
        crate::position_table::PositionTable::new(),
        std::collections::HashMap::new(),
    )
    .err()
    .unwrap();
    // SAFETY: no generated code ran and no pointer escaped.
    unsafe {
        jit.free_memory();
    }

    assert!(
        error.to_string().contains("reserved caller position"),
        "{error}"
    );
}

#[test]
fn interpreter_reserved_position_report_boundary_is_internal_error() {
    let error = crate::interpreter::interpret(&reserved_own_module())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("reserved caller position reached report"),
        "{error}"
    );
}

#[test]
fn caller_function_rejects_instruction_call_position() {
    let mut module = chain_module();
    for f in &mut module.functions {
        if f.position_source == PositionSource::Caller {
            for b in &mut f.blocks {
                for i in &mut b.instructions {
                    if let l::InstructionKind::Call(t) = &mut i.kind {
                        if t.position == l::CallPosition::Received {
                            t.position = l::CallPosition::Instruction;
                        }
                    }
                }
            }
        }
    }
    let errors = crate::lir::verify_module(&module).unwrap_err();
    assert!(format!("{errors:?}").contains("instruction call position in caller-position function"));
}

fn chain_module() -> l::Module {
    chain_module_with_body("return 10 / x;")
}

fn chain_module_with_body(body: &str) -> l::Module {
    let hir = check_program(&[SourceFile::entry("position.ts", format!("function b(x: i32): i32 {{ {body} }}\nfunction a(x: i32): i32 {{ return b(x); }}\nexport function main(): void {{\n\n\n\n print(`${{a(0)}}`);\n}}\n"))]).unwrap();
    let mut module = crate::lir::lower_module(&hir).unwrap();
    let helpers: Vec<_> = module
        .functions
        .iter()
        .filter(|f| matches!(f.source_name.as_str(), "a" | "b"))
        .map(|f| f.id)
        .collect();
    assert_eq!(helpers.len(), 2);
    for function in &mut module.functions {
        let caller = helpers.contains(&function.id);
        if caller {
            function.kind = l::FunctionKind::SynthesizedHelper;
            function.position_source = PositionSource::Caller;
            function.symbol = None;
            for parameter in &mut function.parameters {
                parameter.pos = Pos::caller_position();
            }
        }
        for block in &mut function.blocks {
            for instruction in &mut block.instructions {
                if caller {
                    instruction.pos = Pos::caller_position();
                    for trap in &mut instruction.traps {
                        trap.pos = Pos::caller_position();
                    }
                }
                if let l::InstructionKind::Call(target) = &mut instruction.kind {
                    if matches!(target.kind, l::CallTargetKind::Function(id) if helpers.contains(&id))
                    {
                        target.position = if caller {
                            l::CallPosition::Received
                        } else {
                            l::CallPosition::Instruction
                        };
                    }
                }
            }
            if caller {
                match &mut block.terminator {
                    l::Terminator::Return { pos, .. } | l::Terminator::Unreachable { pos } => {
                        *pos = Pos::caller_position()
                    }
                    l::Terminator::Trap(trap) => trap.pos = Pos::caller_position(),
                    _ => {}
                }
            }
        }
    }
    crate::lir::verify_module(&module).unwrap();
    module
}

#[test]
fn jit_caller_position_chain_reports_first_call() {
    let (module, lowered) = crate::jit::compile::compile_lowered(
        100,
        &chain_module(),
        &[],
        crate::lower::LowerOptions::default(),
        crate::position_table::PositionTable::new(),
        std::collections::HashMap::new(),
    )
    .unwrap();
    let mut ctx = subscript_runtime::Context::new();
    type Entry = unsafe extern "C" fn(*mut subscript_runtime::Context);
    // SAFETY: the finalized entries take one Context, and the module outlives both calls.
    unsafe {
        let init: Entry = std::mem::transmute(module.get_finalized_function(lowered.init));
        let main: Entry =
            std::mem::transmute(module.get_finalized_function(lowered.main_id().unwrap()));
        init(&mut *ctx);
        main(&mut *ctx);
    }
    let trap = ctx.trap_record().unwrap();
    assert_eq!(lowered.positions.report_position(trap.pos_id).line, 7);
    drop(ctx);
    // SAFETY: execution is complete and no code pointers survive.
    unsafe {
        module.free_memory();
    }
}

#[test]
fn c_caller_position_chain_reports_first_call() {
    let lir = chain_module();
    let program = crate::cemit::CProgram::from_lir(&lir, true).unwrap();
    let a = lir
        .functions
        .iter()
        .find(|f| f.source_name == "a")
        .unwrap()
        .id
        .0;
    let b = lir
        .functions
        .iter()
        .find(|f| f.source_name == "b")
        .unwrap()
        .id
        .0;
    for id in [a, b] {
        assert!(
            program
                .source
                .matches(&format!(
                    "sub_f{id}(void* ctx, int32_t a0, uint32_t sub_caller_position)"
                ))
                .count()
                >= 2,
            "{}",
            program.source
        );
    }
    assert!(
        program
            .source
            .contains(&format!("sub_f{b}(ctx, v0, sub_caller_position)")),
        "{}",
        program.source
    );
    let call = program
        .source
        .lines()
        .find(|line| line.contains(&format!("= sub_f{a}(ctx")))
        .unwrap();
    let literal = call
        .rsplit(", ")
        .next()
        .unwrap()
        .trim_end_matches(");")
        .trim_end_matches('u')
        .parse::<u32>()
        .unwrap();
    assert_eq!(program.positions.report_position(literal).line, 7);
    assert!(program.source.lines().any(|line| line.contains("subscript_rt_trap(") && line.contains("sub_caller_position")), "{}", program.source);
    let output = crate::ship::tests::run_c_program_with_entry(&program, crate::ship::AOT_ENTRY_C);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(&format!(" {literal}")),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn interpreter_caller_position_chain_reports_first_call() {
    let error = crate::interpreter::interpret(&chain_module())
        .unwrap_err()
        .to_string();
    assert!(error.contains("position.ts:7:"), "{error}");
    assert!(error.contains("trap"), "{error}");
}

#[test]
fn interpreter_caller_position_throw_reports_first_call() {
    let module = chain_module_with_body("throw new Error(`helper failure`);");
    let error = crate::interpreter::interpret(&module)
        .unwrap_err()
        .to_string();
    assert!(error.contains("position.ts:7:"), "{error}");
    assert!(error.contains("helper failure"), "{error}");
    assert!(error.contains("trap"), "{error}");
}
