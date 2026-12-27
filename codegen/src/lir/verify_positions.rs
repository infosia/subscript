//! Position-source contracts (§426 rules 1, 3, and 5).
use super::*;

/// Resolves direct script call identities (§426 rule 3).
fn target_id(
    methods: &HashMap<l::MethodId, l::FunctionId>,
    kind: &l::CallTargetKind,
) -> Option<l::FunctionId> {
    match kind {
        l::CallTargetKind::Function(id)
        | l::CallTargetKind::LambdaSelf(id)
        | l::CallTargetKind::StaticClosure(id) => Some(*id),
        l::CallTargetKind::ClosureDefault { helper, .. } => Some(*helper),
        l::CallTargetKind::Method(id) => methods.get(id).copied(),
        _ => None,
    }
}

/// Rejects inconsistent function and call position facts (§426 rule 5).
pub(super) fn verify(module: &l::Module, errors: &mut Vec<VerifyError>) {
    let methods: HashMap<_, _> = module
        .classes
        .iter()
        .flat_map(|c| c.constructor.iter().chain(&c.methods))
        .map(|m| (m.id, m.function))
        .collect();
    let callers: HashSet<_> = module
        .functions
        .iter()
        .filter_map(|f| (f.position_source == hir::PositionSource::Caller).then_some(f.id))
        .collect();
    let caller = |id| callers.contains(&id);
    for function in &module.functions {
        let received = function.position_source == hir::PositionSource::Caller;
        let mut report = |message: &str| {
            errors.push(VerifyError {
                message: format!("function {}: {message}", function.id.0),
            })
        };
        if received {
            if function.kind != l::FunctionKind::SynthesizedHelper {
                report("caller-position function is not a synthesized helper");
            }
            if function.is_async {
                report("caller-position function is async");
            }
            if function.is_generator {
                report("caller-position function is a generator");
            }
        }
        let mut position = |pos: &Pos, site: &str, body: bool| {
            if !received && pos.is_caller_position() {
                report(&format!("reserved position in own-position {site}"));
            }
            if received && body && !pos.is_caller_position() {
                report(&format!("nonreserved position in caller-position {site}"));
            }
        };
        for p in &function.parameters {
            position(&p.pos, "parameter", false);
        }
        for p in &function.locals {
            position(&p.pos, "local", false);
        }
        for t in function
            .creation_traps
            .iter()
            .chain(function.host_entry_traps.iter().flatten())
        {
            position(&t.pos, "trap", true);
        }
        for block in &function.blocks {
            for i in &block.instructions {
                position(&i.pos, "instruction", true);
                for t in &i.traps {
                    position(&t.pos, "trap", true);
                }
            }
            match &block.terminator {
                l::Terminator::Return { pos, .. } | l::Terminator::Unreachable { pos } => {
                    position(pos, "terminator", true)
                }
                l::Terminator::Trap(t) => position(&t.pos, "trap", true),
                l::Terminator::Suspend { pos, traps, .. } => {
                    position(pos, "terminator", true);
                    for t in traps {
                        position(&t.pos, "trap", true);
                    }
                }
                _ => {}
            }
        }
        for block in &function.blocks {
            if let l::Terminator::Suspend {
                kind: l::SuspendKind::AsyncCall { target, .. },
                ..
            } = &block.terminator
            {
                let callee = target_id(&methods, &target.kind).is_some_and(caller);
                if callee && target.position == l::CallPosition::None {
                    report("caller-position call has no position fact");
                }
                if received && target.position == l::CallPosition::Instruction {
                    report("instruction call position in caller-position function");
                }
                if !received && target.position == l::CallPosition::Received {
                    report("received call position in own-position function");
                }
                if !callee && target.position != l::CallPosition::None {
                    report("position fact for callee with own positions");
                }
            }
            for i in &block.instructions {
                match &i.kind {
                    l::InstructionKind::MakeClosure(id) => {
                        if received {
                            report("caller-position function makes a lambda or lambda group");
                        }
                        if caller(*id) {
                            report("caller-position function used as a function value");
                        }
                    }
                    l::InstructionKind::FunctionRef(id) if caller(*id) => {
                        report("caller-position function used as a function value")
                    }
                    l::InstructionKind::Call(target)
                    | l::InstructionKind::AsyncHandleCreate(target) => {
                        let callee = target_id(&methods, &target.kind).is_some_and(caller);
                        if callee && target.position == l::CallPosition::None {
                            report("caller-position call has no position fact");
                        }
                        if received && target.position == l::CallPosition::Instruction {
                            report("instruction call position in caller-position function");
                        }
                        if !received && target.position == l::CallPosition::Received {
                            report("received call position in own-position function");
                        }
                        if !callee && target.position != l::CallPosition::None {
                            report("position fact for callee with own positions");
                        }
                        if let l::CallTargetKind::StaticClosure(id) = target.kind {
                            if caller(id) {
                                report("caller-position function used as a wrapper");
                            }
                        }
                        if let l::CallTargetKind::ClosureDefault { lambda, .. } = target.kind {
                            if caller(lambda) {
                                report("caller-position function used as a wrapper");
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
