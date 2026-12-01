//! The count of a counted array that an inline `map` loop makes (§373).

use super::verify::finding;
use super::verify_generator_counts::{walk, Balance, Key, Origins, Point};
use super::*;
use std::collections::BTreeSet;

/// compiler.md §373 rule 8: an `ArrayWithCapacity` of a counted element
/// type is the result array of an inline `map` loop, and it starts with
/// one count. The walk moves that count by the count operations and the
/// owned edges. At each exit of the function, by a return or by a raise
/// that leaves it, the array has no count. A binding that acquires the
/// array again leaves one count at the return; a raise that does not
/// release the array leaves one count at the raise.
pub(super) fn verify(module: &l::Module, function: &l::Function, errors: &mut Vec<VerifyError>) {
    let seeds = function
        .blocks
        .iter()
        .flat_map(|block| &block.instructions)
        .filter(|instruction| instruction.kind == l::InstructionKind::ArrayWithCapacity)
        .filter_map(|instruction| instruction.result)
        .filter(|value| {
            function
                .values
                .get(value.0 as usize)
                .is_some_and(|value| is_async_owner_type(&value.ty))
        })
        .collect::<Vec<_>>();
    if seeds.is_empty() {
        return;
    }
    let origins = Origins::new(function);
    let mut family = seeds
        .into_iter()
        .map(|value| origins.key(value))
        .collect::<BTreeSet<_>>();
    // The count moves through an owned edge to its parameter, and through
    // a local store to the local.
    loop {
        let before = family.len();
        for block in &function.blocks {
            for instruction in &block.instructions {
                if let (l::InstructionKind::StoreLocal(local), Some(l::Operand::Value(value))) =
                    (&instruction.kind, instruction.operands.first())
                {
                    if family.contains(&origins.key(*value)) {
                        family.insert(Key::Local(*local));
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
                        if family.contains(&origins.key(*value)) {
                            family.insert(origins.key(*parameter));
                        }
                    }
                }
            }
        }
        if family.len() == before {
            break;
        }
    }
    walk(
        module,
        function,
        &origins,
        Balance::new(),
        |key| family.contains(&key),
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
            errors.push(finding(
                function,
                format!("the result array of a counted `map` keeps a count at {site}: {balance:?}"),
            ));
        },
        errors,
    );
}
