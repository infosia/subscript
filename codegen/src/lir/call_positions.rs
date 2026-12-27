//! Explicit call position facts (§426 rule 3).
use super::*;

/// Derives explicit call facts from the completed module (§426 rule 3).
pub(super) fn set_call_positions(module: &mut l::Module) {
    let facts: HashMap<_, _> = module
        .functions
        .iter()
        .map(|f| (f.id, f.position_source))
        .collect();
    let methods: HashMap<_, _> = module
        .classes
        .iter()
        .flat_map(|c| c.constructor.iter().chain(&c.methods))
        .map(|m| (m.id, m.function))
        .collect();
    for function in &mut module.functions {
        for block in &mut function.blocks {
            let suspended = match &mut block.terminator {
                l::Terminator::Suspend {
                    kind: l::SuspendKind::AsyncCall { target, .. },
                    ..
                } => Some(target),
                _ => None,
            };
            for target in block
                .instructions
                .iter_mut()
                .filter_map(|i| match &mut i.kind {
                    l::InstructionKind::Call(t) | l::InstructionKind::AsyncHandleCreate(t) => {
                        Some(t)
                    }
                    _ => None,
                })
                .chain(suspended)
            {
                let id = match &target.kind {
                    l::CallTargetKind::Function(id)
                    | l::CallTargetKind::LambdaSelf(id)
                    | l::CallTargetKind::StaticClosure(id) => Some(*id),
                    l::CallTargetKind::ClosureDefault { helper, .. } => Some(*helper),
                    l::CallTargetKind::Method(id) => methods.get(id).copied(),
                    _ => None,
                };
                target.position =
                    if id.and_then(|id| facts.get(&id)) == Some(&hir::PositionSource::Caller) {
                        if function.position_source == hir::PositionSource::Caller {
                            l::CallPosition::Received
                        } else {
                            l::CallPosition::Instruction
                        }
                    } else {
                        l::CallPosition::None
                    };
            }
        }
    }
}

/// Resolves a callee item's reserved position at its call site (§426).
pub(super) fn callee_position<'a>(item: &'a Pos, call: &'a Pos) -> &'a Pos {
    if item.is_caller_position() {
        call
    } else {
        item
    }
}
