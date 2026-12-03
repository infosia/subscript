//! compiler.md §389 rules 1, 6: fresh result counts, including counted `map` arrays.

use super::verify::finding;
use super::verify_generator_counts::{walk, Balance, Key, Origins, Point};
use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// compiler.md §389 rules 1, 2, 6: count fresh results and the result
/// arrays of compiler.md §373 rule 8 with one shared walk.
pub(super) fn verify(module: &l::Module, function: &l::Function, errors: &mut Vec<VerifyError>) {
    let mut seeds = Vec::new();
    for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
        let Some(value) = instruction.result else {
            continue;
        };
        let Some(data) = function.values.get(value.0 as usize) else {
            errors.push(finding(
                function,
                format!("instruction result value {} is out of range", value.0),
            ));
            continue;
        };
        if data.fresh_owner && is_async_owner_type(&data.ty) {
            seeds.push(value);
        }
    }
    if seeds.is_empty() {
        return;
    }
    let origins = Origins::new(function);
    let mut family = seeds
        .iter()
        .copied()
        .map(|value| (origins.key(value), BTreeSet::from([value])))
        .collect::<BTreeMap<_, _>>();
    // The count moves through an owned edge to its parameter, and through
    // a local store to the local.
    loop {
        let before = family.values().map(BTreeSet::len).sum::<usize>();
        for block in &function.blocks {
            for instruction in &block.instructions {
                if let (l::InstructionKind::StoreLocal(local), Some(l::Operand::Value(value))) =
                    (&instruction.kind, instruction.operands.first())
                {
                    if let Some(sources) = family.get(&origins.key(*value)).cloned() {
                        family
                            .entry(Key::Local(*local))
                            .or_default()
                            .extend(sources);
                    }
                }
            }
            let skip = usize::from(matches!(
                block.terminator,
                l::Terminator::Suspend {
                    resume_value: Some(_),
                    ..
                }
            ));
            for target in block.terminator.targets() {
                let Some(destination) = function.blocks.get(target.block.0 as usize) else {
                    continue;
                };
                for ((argument, owned), parameter) in target
                    .arguments
                    .iter()
                    .zip(&target.ownership)
                    .zip(destination.parameters.iter().skip(skip))
                {
                    if let (true, l::Operand::Value(value)) = (owned, argument) {
                        if let Some(sources) = family.get(&origins.key(*value)).cloned() {
                            family
                                .entry(origins.key(*parameter))
                                .or_default()
                                .extend(sources);
                        }
                    }
                }
            }
        }
        if family.values().map(BTreeSet::len).sum::<usize>() == before {
            break;
        }
    }
    walk(
        module,
        function,
        &origins,
        Balance::new(),
        |key| family.contains_key(&key),
        &mut |point, balance, errors| {
            if balance.is_empty() {
                return;
            }
            let site = match point {
                Point::Return(block) => format!("the return of block {}", block.0),
                Point::Propagate(block, index) => {
                    format!("the raise of block {} instruction {index}", block.0)
                }
                Point::Suspend(_) => return,
            };
            // compiler.md §389 rule 2: name the source of each remaining value count.
            let sources = function
                .blocks
                .iter()
                .flat_map(|block| {
                    block
                        .instructions
                        .iter()
                        .enumerate()
                        .filter_map(|(index, instruction)| {
                            instruction
                                .result
                                .filter(|value| {
                                    balance.keys().any(|key| {
                                        family
                                            .get(key)
                                            .is_some_and(|sources| sources.contains(value))
                                    })
                                })
                                .map(|value| {
                                    format!(
                                        "block {} instruction {index} ({:?}, value {})",
                                        block.id.0, instruction.kind, value.0
                                    )
                                })
                        })
                })
                .collect::<Vec<_>>()
                .join(", ");
            let subject = "a fresh counted result";
            errors.push(finding(
                function,
                format!("{subject} keeps a count at {site}: {balance:?}; sources: {sources}"),
            ));
        },
        errors,
    );
}
