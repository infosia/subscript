//! Execution-fact tests compare HIR contracts with explicit LIR operations.

use super::*;

#[test]
fn every_hir_execution_fact_is_carried_by_lir() {
    let accept = corpus::corpus_accept();
    let mut findings = Vec::new();
    for id in corpus::entry_ids(&accept) {
        let sources = corpus::entry_sources(&accept, &id);
        let hir = check_program(&sources)
            .unwrap_or_else(|diagnostics| panic!("{id}: checker rejected: {diagnostics:?}"));
        let lir = lower_module(&hir).unwrap_or_else(|error| panic!("{id}: lower failed: {error}"));
        let dropped = lir_facts::dropped_facts(&hir, &lir);
        findings.extend(
            dropped
                .into_iter()
                .map(|finding| format!("{id}: {finding}")),
        );
    }
    assert!(
        findings.is_empty(),
        "LIR dropped {} HIR execution fact(s):\n{}",
        findings.len(),
        findings.join("\n")
    );
}

#[test]
fn iteration_spelling_selects_the_lir_cursor_bound() {
    let accept = corpus::corpus_accept();
    let sources = corpus::entry_sources(&accept, "a170-iteration-bound-spelling");
    let hir = check_program(&sources).expect("a170 checks clean");
    let lir = lower_module(&hir).expect("a170 lowers to LIR");
    let bounds = lir
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instructions)
        .filter_map(|instruction| match instruction.kind {
            InstructionKind::IteratorCreate { kind, bound } => Some((kind, bound)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        bounds
            .iter()
            .filter(|(_, bound)| *bound == IteratorBoundKind::Fixed)
            .copied()
            .collect::<Vec<_>>(),
        vec![(ForOfKind::ArrayValues, IteratorBoundKind::Fixed)]
    );
    assert!(bounds.iter().any(|(kind, bound)| {
        *kind == ForOfKind::ArrayValues && *bound == IteratorBoundKind::Live
    }));
    assert!(bounds.iter().any(|(kind, bound)| {
        *kind == ForOfKind::MapValues && *bound == IteratorBoundKind::Live
    }));
    assert_eq!(
        interpret(&lir).expect("a170 interpreter run"),
        corpus::golden_bytes(&accept, "a170-iteration-bound-spelling")
    );
}

#[test]
fn iteration_fact_check_rejects_a_fixed_for_of_cursor() {
    let source = "export function main(): void {\n  const values: i32[] = [1, 2];\n  for (const value of values) { print(`${value}`); }\n}\n";
    let hir = check_program(&[SourceFile::new("fixed-for-of.ts", source)])
        .expect("fixed for-of witness checks clean");
    let mut lir = lower_module(&hir).expect("fixed for-of witness lowers");
    let create = lir
        .functions
        .iter_mut()
        .flat_map(|function| &mut function.blocks)
        .flat_map(|block| &mut block.instructions)
        .find(|instruction| matches!(instruction.kind, InstructionKind::IteratorCreate { .. }))
        .expect("for-of iterator creation");
    let InstructionKind::IteratorCreate { bound, .. } = &mut create.kind else {
        unreachable!()
    };
    *bound = IteratorBoundKind::Fixed;
    assert_eq!(
        lir_facts::dropped_facts(&hir, &lir),
        vec![
            "fixed-for-of.ts:3:3: iterator bound Fixed disagrees with for-of spelling, which requires Live"
        ]
    );
}

#[test]
fn static_array_callback_fact_check_rejects_a_non_direct_target() {
    let accept = corpus::corpus_accept();
    let sources = corpus::entry_sources(&accept, "a171-static-array-callbacks");
    let hir = check_program(&sources).expect("a171 checks clean");
    let mut lir = lower_module(&hir).expect("a171 lowers to LIR");
    let call = lir
        .functions
        .iter_mut()
        .flat_map(|function| &mut function.blocks)
        .flat_map(|block| &mut block.instructions)
        .find(|instruction| {
            matches!(
                &instruction.kind,
                InstructionKind::Call(target)
                    if matches!(target.kind, lir::CallTargetKind::Function(_))
                        && instruction.pos.file == "a171-static-array-callbacks.ts"
                        && instruction.pos.line == 43
            )
        })
        .expect("named map direct callback call");
    let InstructionKind::Call(target) = &mut call.kind else {
        unreachable!()
    };
    target.kind = lir::CallTargetKind::Indirect;
    let findings = lir_facts::dropped_facts(&hir, &lir);
    assert!(findings.iter().any(|finding| finding.contains(
        "static Array callback carries 0 matching direct call target(s); HIR requires 1"
    )));
}

#[test]
fn static_array_callback_fact_check_rejects_a_missing_capacity_allocation() {
    let accept = corpus::corpus_accept();
    let sources = corpus::entry_sources(&accept, "a171-static-array-callbacks");
    let hir = check_program(&sources).expect("a171 checks clean");
    let mut lir = lower_module(&hir).expect("a171 lowers to LIR");
    let allocation = lir
        .functions
        .iter_mut()
        .flat_map(|function| &mut function.blocks)
        .flat_map(|block| &mut block.instructions)
        .find(|instruction| instruction.kind == InstructionKind::ArrayWithCapacity)
        .expect("static map capacity allocation");
    allocation.kind = InstructionKind::Copy;
    let findings = lir_facts::dropped_facts(&hir, &lir);
    assert!(findings.iter().any(|finding| {
        finding.contains("carries 0 capacity allocation(s) and 1 push site(s)")
    }));
}

#[test]
fn verifier_rejects_a_static_closure_target_with_another_environment() {
    let accept = corpus::corpus_accept();
    let mut lir = lower_entry(&accept, "a171-static-array-callbacks");
    let replacement = lir
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instructions)
        .find_map(|instruction| match &instruction.kind {
            InstructionKind::Call(target)
                if instruction.pos.line == 88
                    && instruction.pos.file == "a171-static-array-callbacks.ts" =>
            {
                match target.kind {
                    lir::CallTargetKind::StaticClosure(function) => Some(function),
                    _ => None,
                }
            }
            _ => None,
        })
        .expect("miss lambda direct target");
    let target = lir
        .functions
        .iter_mut()
        .flat_map(|function| &mut function.blocks)
        .flat_map(|block| &mut block.instructions)
        .find_map(|instruction| match &mut instruction.kind {
            InstructionKind::Call(target)
                if instruction.pos.line == 85
                    && instruction.pos.file == "a171-static-array-callbacks.ts" =>
            {
                Some(target)
            }
            _ => None,
        })
        .expect("find lambda direct target");
    target.kind = lir::CallTargetKind::StaticClosure(replacement);
    let errors = verify_module(&lir).expect_err("mismatched static closure must reject");
    assert!(errors.iter().any(|error| {
        error
            .message
            .contains("call target identity/signature is invalid")
    }));
}

#[test]
fn item_12_compares_host_entry_traps_in_both_directions() {
    let source = "type WireMode = CEnum<{ \"m0\": 16; \"m1\": 23 }>;\n\
                  export function configure(mode: WireMode): void {}\n\
                  export function main(): void {}\n";
    let hir = check_program(&[SourceFile::new("wire-entry.ts", source)])
        .expect("wire entry checks cleanly");
    let mut lir = lower_module(&hir).expect("wire entry lowers to LIR");
    let trap = lir
        .functions
        .iter_mut()
        .find(|function| function.source_name == "configure")
        .expect("configure LIR function")
        .host_entry_traps
        .as_mut()
        .expect("configure host entry")
        .pop()
        .expect("wire validation trap");
    let missing = lir_facts::dropped_facts(&hir, &lir);
    assert!(missing
        .iter()
        .any(|finding| finding.contains("carries 0 site(s); HIR requires 1")));

    lir.functions
        .iter_mut()
        .find(|function| function.source_name == "configure")
        .expect("configure LIR function")
        .host_entry_traps
        .as_mut()
        .expect("configure host entry")
        .extend([trap.clone(), trap]);
    let extra = lir_facts::dropped_facts(&hir, &lir);
    assert!(extra
        .iter()
        .any(|finding| finding.contains("carries 2 site(s); HIR requires 1")));
}
