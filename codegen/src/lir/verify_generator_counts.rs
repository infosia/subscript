//! Independent frame-owner balances for generator cleanup descriptions (§176).

use super::verify::{counted_instruction_stores, counted_terminator_stores, finding};
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Key {
    Value(l::ValueId),
    Local(l::LocalId),
}

pub(super) type Balance = BTreeMap<Key, i64>;

pub(super) struct Origins(BTreeMap<l::ValueId, Key>);

impl Origins {
    pub(super) fn new(function: &l::Function) -> Self {
        let locals = function
            .blocks
            .iter()
            .flat_map(|block| &block.instructions)
            .filter_map(|instruction| match instruction.kind {
                l::InstructionKind::LoadLocal(local) => {
                    instruction.result.map(|value| (value, local))
                }
                _ => None,
            })
            .collect::<BTreeMap<_, _>>();
        let mut origins = Self(
            function
                .values
                .iter()
                .map(|value| {
                    let origin = function
                        .liveness
                        .value_origins
                        .get(value.id.0 as usize)
                        .copied()
                        .unwrap_or(value.id);
                    (
                        value.id,
                        locals
                            .get(&origin)
                            .copied()
                            .map_or(Key::Value(origin), Key::Local),
                    )
                })
                .collect(),
        );
        // compiler.md §271 rule 7: an advance preserves the cursor owner.
        loop {
            let mut changed = false;
            for instruction in function.blocks.iter().flat_map(|block| &block.instructions) {
                if instruction.kind != l::InstructionKind::IteratorAdvance {
                    continue;
                }
                if let (Some(result), Some(l::Operand::Value(source))) =
                    (instruction.result, instruction.operands.first())
                {
                    let from = origins.key(result);
                    let to = origins.key(*source);
                    if from != to {
                        for key in origins.0.values_mut() {
                            if *key == from {
                                *key = to;
                            }
                        }
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        origins
    }

    pub(super) fn key(&self, value: l::ValueId) -> Key {
        self.0.get(&value).copied().unwrap_or(Key::Value(value))
    }
}

fn change(balance: &mut Balance, key: Key, amount: i64) {
    let value = balance.entry(key).or_default();
    *value += amount;
    if *value == 0 {
        balance.remove(&key);
    }
}

fn operand_key(origins: &Origins, operand: &l::Operand) -> Option<Key> {
    match operand {
        l::Operand::Value(value) => Some(origins.key(*value)),
        _ => None,
    }
}

fn compare(
    function: &l::Function,
    origins: &Origins,
    state: Option<l::BlockId>,
    balance: &Balance,
    errors: &mut Vec<VerifyError>,
) {
    let descriptions = function
        .liveness
        .generator_cleanup
        .iter()
        .filter(|description| description.suspension == state)
        .collect::<Vec<_>>();
    if descriptions.len() != 1 {
        errors.push(finding(
            function,
            format!("generator state {state:?} needs one cleanup description"),
        ));
        return;
    }
    let mut described = Balance::new();
    for value in &descriptions[0].owners {
        change(&mut described, origins.key(*value), 1);
    }
    if described != *balance {
        errors.push(finding(function, format!("generator state {state:?} cleanup count differs: balance {balance:?}, description {described:?}")));
    }
}

pub(super) fn verify(module: &l::Module, function: &l::Function, errors: &mut Vec<VerifyError>) {
    if !function.is_generator {
        return;
    }
    let origins = Origins::new(function);
    let mut start = Balance::new();
    for parameter in &function.parameters {
        if parameter.kind != l::ParameterKind::Capture
            && is_async_owner_type(&function.values[parameter.value.0 as usize].ty)
        {
            change(&mut start, origins.key(parameter.value), 1);
        }
    }
    // Start owners use the builder parameter rule, so a comparison adds no independent evidence.
    for description in &function.liveness.generator_cleanup {
        if let Some(id) = description.suspension {
            if !function
                .blocks
                .get(id.0 as usize)
                .is_some_and(|block| matches!(block.terminator, l::Terminator::Suspend { .. }))
            {
                errors.push(finding(
                    function,
                    format!("cleanup description block {} has no suspension", id.0),
                ));
            }
        }
    }
    let mut flags = BTreeMap::new();
    for block in &function.blocks {
        for target in block.terminator.targets() {
            if target.ownership.len() != target.arguments.len() {
                errors.push(finding(
                    function,
                    format!(
                        "block {} edge to {} has a missing ownership flag",
                        block.id.0, target.block.0
                    ),
                ));
                continue;
            }
            let Some(destination) = function.blocks.get(target.block.0 as usize) else {
                continue;
            };
            let skip = usize::from(matches!(
                block.terminator,
                l::Terminator::Suspend {
                    resume_value: Some(_),
                    ..
                }
            ));
            for (parameter, owned) in destination
                .parameters
                .iter()
                .skip(skip)
                .zip(&target.ownership)
            {
                if flags
                    .insert(*parameter, *owned)
                    .is_some_and(|previous| previous != *owned)
                {
                    errors.push(finding(
                        function,
                        format!("block parameter {} has mixed ownership flags", parameter.0),
                    ));
                }
            }
        }
    }
    let visited = walk(
        module,
        function,
        &origins,
        start,
        |_| true,
        &mut |point, balance, errors| {
            if let Point::Suspend(id) = point {
                compare(function, &origins, Some(id), balance, errors);
            }
        },
        errors,
    );
    for block in &function.blocks {
        if matches!(block.terminator, l::Terminator::Suspend { .. }) && !visited.contains(&block.id)
        {
            errors.push(finding(
                function,
                format!(
                    "suspension block {} is unreachable by the count walk",
                    block.id.0
                ),
            ));
        }
    }
}

/// A point of the count walk where a caller compares the balance.
#[derive(Clone, Copy, Debug)]
pub(super) enum Point {
    /// The balance before the suspension of the block.
    Suspend(l::BlockId),
    /// The balance after the return of the block moves its counted value.
    Return(l::BlockId),
    /// The balance at an instruction whose raise leaves the function.
    Propagate(l::BlockId, usize),
}

fn change_kept(keep: &impl Fn(Key) -> bool, balance: &mut Balance, key: Key, amount: i64) {
    if keep(key) {
        change(balance, key, amount);
    }
}

/// Walks each path of the function and moves the count of each kept key
/// by the count operations of the instructions and the owned edges. It
/// reports a balance below zero and a join with different balances, and
/// gives each `Point` to `observe`. It returns the visited blocks.
pub(super) fn walk(
    module: &l::Module,
    function: &l::Function,
    origins: &Origins,
    start: Balance,
    keep: impl Fn(Key) -> bool,
    observe: &mut dyn FnMut(Point, &Balance, &mut Vec<VerifyError>),
    errors: &mut Vec<VerifyError>,
) -> HashSet<l::BlockId> {
    // compiler.md §389 rule 5: a Zero value has no owner count.
    let empty = function
        .blocks
        .iter()
        .flat_map(|b| &b.instructions)
        .filter(|i| i.kind == l::InstructionKind::Zero)
        .filter_map(|i| i.result)
        .map(|v| origins.key(v))
        .collect::<std::collections::BTreeSet<_>>();
    let keep = |key| keep(key) && !empty.contains(&key);
    let mut incoming = vec![None; function.blocks.len()];
    incoming[function.entry.0 as usize] = Some(start);
    let mut queue = VecDeque::from([function.entry]);
    let mut visited = HashSet::new();
    while let Some(id) = queue.pop_front() {
        if !visited.insert(id) {
            continue;
        }
        let Some(block) = function.blocks.get(id.0 as usize) else {
            continue;
        };
        let Some(mut balance) = incoming[id.0 as usize].clone() else {
            continue;
        };
        for (index, instruction) in block.instructions.iter().enumerate() {
            let fresh = if let Some(value) = instruction.result {
                match function.values.get(value.0 as usize) {
                    Some(data) => data.fresh_owner && is_async_owner_type(&data.ty),
                    None => {
                        errors.push(finding(
                            function,
                            format!("instruction result value {} is out of range", value.0),
                        ));
                        false
                    }
                }
            } else {
                false
            };
            if fresh {
                if let Some(value) = instruction.result {
                    change_kept(&keep, &mut balance, origins.key(value), 1);
                }
            }
            match instruction.kind {
                l::InstructionKind::AsyncHandleRetain
                | l::InstructionKind::AsyncHandleArrayRetain
                    if instruction.result.is_none() =>
                {
                    if let Some(value) = instruction
                        .operands
                        .first()
                        .and_then(|v| operand_key(origins, v))
                    {
                        change_kept(&keep, &mut balance, value, 1);
                    }
                }
                l::InstructionKind::AsyncHandleRelease
                | l::InstructionKind::AsyncHandleArrayRelease => {
                    if let Some(value) = instruction
                        .operands
                        .first()
                        .and_then(|v| operand_key(origins, v))
                    {
                        if balance.contains_key(&value)
                            || !displaced(block, index, &instruction.operands[0])
                        {
                            change_kept(&keep, &mut balance, value, -1);
                        }
                    }
                }
                _ => {}
            }
            for (_, operand) in counted_instruction_stores(module, function, instruction) {
                if operand_key(origins, operand).is_some_and(|key| empty.contains(&key)) {
                    continue;
                }
                if let Some(value) = operand_key(origins, operand) {
                    change_kept(&keep, &mut balance, value, -1);
                }
                if let l::InstructionKind::StoreLocal(local) = instruction.kind {
                    change_kept(&keep, &mut balance, Key::Local(local), 1);
                }
            }
            // compiler.md §389 rule 3: the result does not exist on its raise edge.
            let mut raised = balance.clone();
            if fresh {
                if let Some(value) = instruction.result {
                    change_kept(&keep, &mut raised, origins.key(value), -1);
                }
            }
            negative(function, block.id, &balance, errors);
            if matches!(instruction.raise_edge(), Some(l::RaiseEdge::Propagate)) {
                observe(Point::Propagate(id, index), &raised, errors);
            }
            if let Some(handler) = instruction.handler() {
                propagate(function, handler, raised, &mut incoming, &mut queue, errors);
            }
        }
        for (_, operand) in counted_terminator_stores(function, &block.terminator) {
            if let Some(value) = operand_key(origins, &operand) {
                change_kept(&keep, &mut balance, value, -1);
            }
        }
        // compiler.md §389 rule 4: an owned await consumes its handle.
        if let l::Terminator::Suspend {
            kind:
                l::SuspendKind::AsyncHandle {
                    handle,
                    owned: true,
                },
            ..
        } = block.terminator
        {
            change_kept(&keep, &mut balance, origins.key(handle), -1);
        }
        match block.terminator {
            l::Terminator::Suspend { .. } => observe(Point::Suspend(id), &balance, errors),
            l::Terminator::Return { .. } => observe(Point::Return(id), &balance, errors),
            _ => {}
        }
        for target in block.terminator.targets() {
            let Some(destination) = function.blocks.get(target.block.0 as usize) else {
                continue;
            };
            let mut routed = balance.clone();
            let skip = usize::from(matches!(
                block.terminator,
                l::Terminator::Suspend {
                    resume_value: Some(_),
                    ..
                }
            ));
            for (argument, owned) in target.arguments.iter().zip(&target.ownership) {
                if *owned {
                    if let Some(value) = operand_key(origins, argument) {
                        change_kept(&keep, &mut routed, value, -1);
                    }
                }
            }
            negative(function, id, &routed, errors);
            for (parameter, owned) in destination
                .parameters
                .iter()
                .skip(skip)
                .zip(&target.ownership)
            {
                if *owned {
                    change_kept(&keep, &mut routed, origins.key(*parameter), 1);
                }
            }
            propagate(
                function,
                target.block,
                routed,
                &mut incoming,
                &mut queue,
                errors,
            );
        }
    }
    visited
}

fn negative(
    function: &l::Function,
    block: l::BlockId,
    balance: &Balance,
    errors: &mut Vec<VerifyError>,
) {
    if balance.values().any(|count| *count < 0) {
        errors.push(finding(
            function,
            format!(
                "block {} has a count balance below zero: {balance:?}",
                block.0
            ),
        ));
    }
}

fn propagate(
    function: &l::Function,
    block: l::BlockId,
    balance: Balance,
    incoming: &mut [Option<Balance>],
    queue: &mut VecDeque<l::BlockId>,
    errors: &mut Vec<VerifyError>,
) {
    let Some(slot) = incoming.get_mut(block.0 as usize) else {
        return;
    };
    if let Some(previous) = slot {
        if previous != &balance {
            // compiler.md §389 rule 2: each different key names its source instruction.
            let origins = Origins::new(function);
            let mut keys = previous
                .keys()
                .chain(balance.keys())
                .copied()
                .filter(|key| previous.get(key) != balance.get(key))
                .collect::<std::collections::BTreeSet<_>>();
            loop {
                let before = keys.len();
                for source in &function.blocks {
                    for instruction in &source.instructions {
                        if let l::InstructionKind::StoreLocal(local) = instruction.kind {
                            if keys.contains(&Key::Local(local)) {
                                if let Some(key) = instruction
                                    .operands
                                    .first()
                                    .and_then(|v| operand_key(&origins, v))
                                {
                                    keys.insert(key);
                                }
                            }
                        }
                    }
                    for target in source.terminator.targets() {
                        if let Some(destination) = function.blocks.get(target.block.0 as usize) {
                            let skip = usize::from(matches!(
                                source.terminator,
                                l::Terminator::Suspend {
                                    resume_value: Some(_),
                                    ..
                                }
                            ));
                            for (parameter, argument) in destination
                                .parameters
                                .iter()
                                .skip(skip)
                                .zip(&target.arguments)
                            {
                                if keys.contains(&origins.key(*parameter)) {
                                    if let Some(key) = operand_key(&origins, argument) {
                                        keys.insert(key);
                                    }
                                }
                            }
                        }
                    }
                }
                if keys.len() == before {
                    break;
                }
            }
            let sources = function
                .blocks
                .iter()
                .flat_map(|source| {
                    let keys = &keys;
                    let origins = &origins;
                    source.instructions.iter().enumerate().filter_map(
                        move |(index, instruction)| {
                            instruction
                                .result
                                .filter(|value| keys.contains(&origins.key(*value)))
                                .map(|value| {
                                    format!(
                                        "block {} instruction {index} ({:?}, value {})",
                                        source.id.0, instruction.kind, value.0
                                    )
                                })
                        },
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            errors.push(finding(function, format!(
                "block {} has different incoming count balances: {previous:?}, {balance:?}; sources: {sources}", block.0
            )));
        }
    } else {
        *slot = Some(balance);
        queue.push_back(block);
    }
}

// A replaced container slot owns this borrowed load. Its release changes no frame owner.
fn displaced(block: &l::BasicBlock, release: usize, operand: &l::Operand) -> bool {
    let l::Operand::Value(value) = operand else {
        return false;
    };
    let Some(load) = block.instructions[..release]
        .iter()
        .rposition(|instruction| {
            instruction.result == Some(*value)
                && matches!(
                    instruction.kind,
                    l::InstructionKind::LoadAddress | l::InstructionKind::LoadGlobal(_)
                )
        })
    else {
        return false;
    };
    let old = &block.instructions[load];
    let mut replaced = false;
    for instruction in &block.instructions[load + 1..release] {
        if !instruction.invalidates.is_empty()
            || matches!(instruction.kind, l::InstructionKind::Call(_))
        {
            return false;
        }
        let same_slot = match (&old.kind, &instruction.kind) {
            (l::InstructionKind::LoadAddress, l::InstructionKind::StoreAddress) => {
                old.operands.first() == instruction.operands.first()
            }
            (l::InstructionKind::LoadGlobal(a), l::InstructionKind::StoreGlobal(b)) => a == b,
            _ => false,
        };
        if same_slot {
            if replaced {
                return false;
            }
            replaced = true;
        }
    }
    replaced
}
