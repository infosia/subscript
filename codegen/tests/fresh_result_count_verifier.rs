//! compiler.md §389 rules 1–7: build count defects from accepted LIR controls.
//! Corpus coverage: `lir::every_hir_execution_fact_is_carried_by_lir` (normal)
//! and `reload::reload_mode_reproduces_every_committed_golden` (reload).
//! Cost: small source controls; measured test time: 0.02 s.

use subscript_codegen::lir::{lower_module_for_reload, verify_module};
use subscript_compiler::{check_program, lir as l, SourceFile};

fn control(source: &str, reload: bool) -> l::Module {
    let hir = check_program(&[SourceFile::new("fresh-result.ts", source)]).expect("control checks");
    let module = lower_module_for_reload(&hir, reload).expect("control lowers");
    verify_module(&module).expect("control verifies");
    module
}

fn reports(module: &l::Module, site: &str) {
    let errors = verify_module(module).expect_err("count defect fails");
    assert!(
        errors.iter().any(|error| error.message.contains(site)
            && error.message.contains("sources: block ")
            && error.message.contains("instruction ")),
        "{errors:?}"
    );
}

// compiler.md §389 rules 1, 2, 3, 7: a call result exists only after success.
#[test]
fn fresh_call_result_is_released_on_each_edge() {
    let source = r#"
async function work(): Promise<void> {}
function make(): Promise<void>[] { return [work()]; }
function quiet(): void {}
export function main(): void { const h = make(); quiet(); }
"#;
    let mut module = control(source, true);
    let function = module
        .functions
        .iter_mut()
        .find(|f| f.source_name == "main")
        .expect("main");
    let mut removed = 0;
    for block in &mut function.blocks {
        if block.source_name.as_deref() == Some("release.landing") {
            block.instructions.retain(|i| {
                if i.kind == l::InstructionKind::AsyncHandleArrayRelease {
                    removed += 1;
                    false
                } else {
                    true
                }
            });
        }
    }
    assert!(removed > 0);
    reports(&module, "the raise of block");
}

// compiler.md §389 rule 4: an owned await consumes the fresh handle.
#[test]
fn owned_await_consumes_a_fresh_handle() {
    let mut module = control("async function work(): Promise<void> {} export async function main(): Promise<void> { await Promise.all([work()]); }", false);
    let mut changed = 0;
    for function in &mut module.functions {
        for block in &mut function.blocks {
            if let l::Terminator::Suspend {
                kind: l::SuspendKind::AsyncHandle { owned, .. },
                ..
            } = &mut block.terminator
            {
                if *owned {
                    *owned = false;
                    changed += 1;
                }
            }
        }
    }
    assert!(changed > 0);
    reports(&module, "keeps a count");
}

// compiler.md §389 rules 1, 2: each seed has a missing-release control.
#[test]
fn one_removed_release_is_reported_for_each_seed() {
    for expression in ["work()", "Promise.all([work()])", "Promise.race([work()])"] {
        let source = format!("async function work(): Promise<void> {{}} export async function main(): Promise<void> {{ const h = {expression}; await h; }}");
        let mut module = control(&source, false);
        let function = module
            .functions
            .iter_mut()
            .find(|f| f.source_name == "main")
            .expect("main");
        let mut removed = false;
        for block in &mut function.blocks {
            block.instructions.retain(|i| {
                if !removed && i.kind == l::InstructionKind::AsyncHandleRelease {
                    removed = true;
                    false
                } else {
                    true
                }
            });
        }
        assert!(removed, "{expression}");
        reports(&module, "the return of block");
    }
}

// compiler.md §389 rule 1: host completion and group join create handles.
#[test]
fn other_new_handles_have_missing_release_controls() {
    let mirror = "// @subscript-c-header include=\"completion.h\"\n// @subscript-c-completion function=\"done\" result=\"void\"\ndeclare function done(): Promise<void>;";
    for source in [
        "export async function main(): Promise<void> { const g = new TaskGroup(); const h = g.join(); await h; }",
        "export async function main(): Promise<void> { const h = done(); await h; }",
    ] {
        let hir = check_program(&[SourceFile::ambient("completion.d.ts", mirror), SourceFile::new("handle.ts", source)]).expect("checks");
        let mut module = lower_module_for_reload(&hir, false).expect("lowers");
        verify_module(&module).expect("control verifies");
        let function = module.functions.iter_mut().find(|f| f.source_name == "main").expect("main");
        let mut removed = false;
        for block in &mut function.blocks {
            block.instructions.retain(|i| {
                if !removed && i.kind == l::InstructionKind::AsyncHandleRelease { removed = true; false } else { true }
            });
        }
        assert!(removed);
        reports(&module, "the return of block");
    }
}

// compiler.md §389 rule 5: a cleared counted local has no new owner.
#[test]
fn zero_store_after_release_has_no_owner() {
    let source = "async function work(): Promise<void> {} function make(): Promise<void>[] { return [work()]; } function quiet(): void {} export function main(): void { const h = make(); quiet(); }";
    let mut module = control(source, true);
    let function = module
        .functions
        .iter_mut()
        .find(|f| f.source_name == "main")
        .expect("main");
    let block = function
        .blocks
        .iter_mut()
        .find(|b| matches!(b.terminator, l::Terminator::Return { .. }))
        .expect("return");
    let index = block
        .instructions
        .iter()
        .position(|i| i.kind == l::InstructionKind::AsyncHandleArrayRelease)
        .expect("release");
    let release = block.instructions[index].clone();
    let l::Operand::Value(original) = release.operands[0] else {
        panic!("value")
    };
    let ty = function.values[original.0 as usize].ty.clone();
    let local = l::LocalId(function.locals.len() as u32);
    function.locals.push(l::Local {
        id: local,
        source_name: "holder".into(),
        ty: ty.clone(),
        mutable: true,
        storage: l::LocalStorageClass::Activation,
        pos: function.pos.clone(),
    });
    let loaded = l::ValueId(function.values.len() as u32);
    let zero = l::ValueId(loaded.0 + 1);
    for id in [loaded, zero] {
        function.values.push(l::Value {
            id,
            ty: ty.clone(),
            fresh_owner: false,
            source_name: None,
        });
    }
    let instruction = |kind: l::InstructionKind, result, operands| l::Instruction {
        kind: kind.clone(),
        result,
        operands,
        count_action: None,
        traps: if kind == l::InstructionKind::AsyncHandleArrayRetain {
            vec![l::Trap {
                kind: l::TrapKind::DevOnlyLifetime(0),
                pos: function.pos.clone(),
            }]
        } else {
            Vec::new()
        },
        invalidates: Vec::new(),
        pos: function.pos.clone(),
    };
    let mut released = release.clone();
    released.operands = vec![l::Operand::Value(loaded)];
    block.instructions.splice(
        index..index,
        [
            instruction(
                l::InstructionKind::AsyncHandleArrayRetain,
                None,
                vec![l::Operand::Value(original)],
            ),
            instruction(
                l::InstructionKind::StoreLocal(local),
                None,
                vec![l::Operand::Value(original)],
            ),
            instruction(l::InstructionKind::LoadLocal(local), Some(loaded), vec![]),
            released,
            instruction(l::InstructionKind::Zero, Some(zero), vec![]),
            instruction(
                l::InstructionKind::AsyncHandleArrayRetain,
                None,
                vec![l::Operand::Value(zero)],
            ),
            instruction(
                l::InstructionKind::StoreLocal(local),
                None,
                vec![l::Operand::Value(zero)],
            ),
        ],
    );
    verify_module(&module).expect("Zero store does not create an owner");
    let function = module
        .functions
        .iter_mut()
        .find(|f| f.source_name == "main")
        .expect("main");
    let block = function
        .blocks
        .iter_mut()
        .find(|b| matches!(b.terminator, l::Terminator::Return { .. }))
        .expect("return");
    // compiler.md §389 rule 5: a nonzero store after release creates an unreleased owner.
    let store = block
        .instructions
        .iter_mut()
        .find(|i| {
            i.kind == l::InstructionKind::StoreLocal(local)
                && i.operands == vec![l::Operand::Value(zero)]
        })
        .expect("zero store");
    store.operands = vec![l::Operand::Value(original)];
    reports(&module, "the return of block");
}

// compiler.md §389 rules 1, 2: an array literal needs a release on each raise edge.
#[test]
fn array_literal_is_released_on_each_raise_edge() {
    for reload in [false, true] {
        let mut module = control(
            r#"
async function work(x: i32): Promise<i32> { return x; }
function boom(x: i32): void { if (x === 1) { throw new Error("boom"); } }
export async function main(): Promise<void> {
    try { const hs = [work(1), work(2)]; boom(1); await Promise.all(hs); }
    catch (e) { print("caught"); }
}
"#,
            reload,
        );
        let function = module
            .functions
            .iter_mut()
            .find(|f| f.source_name == "main")
            .expect("main");
        let mut removed = 0;
        for block in &mut function.blocks {
            if block.source_name.as_deref() == Some("release.landing") {
                block.instructions.retain(|i| {
                    if i.kind == l::InstructionKind::AsyncHandleArrayRelease {
                        removed += 1;
                        false
                    } else {
                        true
                    }
                });
            }
        }
        assert!(removed > 0);
        let errors = verify_module(&module).expect_err("missing releases");
        assert!(
            errors.iter().any(|e| e.message.contains("sources:")
                && e.message.contains("ArrayLiteral")
                && e.message.contains("different incoming count balances")),
            "{errors:?}"
        );
    }
}
