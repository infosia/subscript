//! Terminator operations expose control-flow targets and value uses in edge order.

use super::*;

impl Terminator {
    /// Returns every control-flow target in edge order.
    #[must_use]
    pub fn targets(&self) -> Vec<BlockTarget> {
        match self {
            Self::Branch(target) => vec![target.clone()],
            Self::ConditionalBranch {
                then_target,
                else_target,
                ..
            } => vec![then_target.clone(), else_target.clone()],
            Self::Switch { arms, default, .. } => arms
                .iter()
                .map(|arm| arm.target.clone())
                .chain(std::iter::once(default.clone()))
                .collect(),
            Self::Suspend {
                successor,
                arguments,
                ownership,
                ..
            } => vec![BlockTarget {
                block: *successor,
                arguments: arguments.clone(),
                ownership: ownership.clone(),
            }],
            Self::Return { .. } | Self::Unreachable { .. } | Self::Trap(_) => Vec::new(),
        }
    }

    /// Returns every successor block id in edge order.
    #[must_use]
    pub fn successors(&self) -> Vec<BlockId> {
        self.targets()
            .into_iter()
            .map(|target| target.block)
            .collect()
    }

    /// Returns every value that the terminator reads.
    ///
    /// Suspend invalidations name movable storage. The resume value is a
    /// definition. Neither is a read.
    #[must_use]
    pub fn value_uses(&self) -> Vec<ValueId> {
        let mut values = Vec::new();
        let mut push_operand = |operand: &Operand| {
            if let Operand::Value(value) = operand {
                values.push(*value);
            }
        };
        match self {
            Self::Branch(target) => target.arguments.iter().for_each(&mut push_operand),
            Self::ConditionalBranch {
                condition,
                then_target,
                else_target,
            } => {
                push_operand(condition);
                then_target.arguments.iter().for_each(&mut push_operand);
                else_target.arguments.iter().for_each(&mut push_operand);
            }
            Self::Switch {
                value,
                arms,
                default,
            } => {
                push_operand(value);
                for arm in arms {
                    arm.target.arguments.iter().for_each(&mut push_operand);
                }
                default.arguments.iter().for_each(&mut push_operand);
            }
            Self::Return { value, .. } => {
                if let Some(value) = value {
                    push_operand(value);
                }
            }
            Self::Suspend {
                kind, arguments, ..
            } => {
                arguments.iter().for_each(&mut push_operand);
                match kind {
                    SuspendKind::Yield(value) => values.extend(value),
                    SuspendKind::Async => {}
                    SuspendKind::AsyncCall { operands, .. } => {
                        values.extend(operands.iter().copied());
                    }
                    SuspendKind::AsyncHandle { handle, .. } => values.push(*handle),
                }
            }
            Self::Unreachable { .. } | Self::Trap(_) => {}
        }
        values
    }

    /// Replaces each read or invalidation value with the mapper's result.
    ///
    /// The resume value is a definition and is not mapped.
    pub fn map_values(&mut self, mut map: impl FnMut(ValueId) -> ValueId) {
        let map_operand = |operand: &mut Operand, map: &mut dyn FnMut(ValueId) -> ValueId| {
            if let Operand::Value(value) = operand {
                *value = map(*value);
            }
        };
        match self {
            Self::Branch(target) => {
                for operand in &mut target.arguments {
                    map_operand(operand, &mut map);
                }
            }
            Self::ConditionalBranch {
                condition,
                then_target,
                else_target,
            } => {
                map_operand(condition, &mut map);
                for operand in then_target
                    .arguments
                    .iter_mut()
                    .chain(&mut else_target.arguments)
                {
                    map_operand(operand, &mut map);
                }
            }
            Self::Switch {
                value,
                arms,
                default,
            } => {
                map_operand(value, &mut map);
                for arm in arms {
                    for operand in &mut arm.target.arguments {
                        map_operand(operand, &mut map);
                    }
                }
                for operand in &mut default.arguments {
                    map_operand(operand, &mut map);
                }
            }
            Self::Return { value, .. } => {
                if let Some(value) = value {
                    map_operand(value, &mut map);
                }
            }
            Self::Suspend {
                kind,
                arguments,
                invalidates,
                ..
            } => {
                for argument in arguments {
                    map_operand(argument, &mut map);
                }
                for value in invalidates {
                    *value = map(*value);
                }
                match kind {
                    SuspendKind::Yield(value) => {
                        if let Some(value) = value {
                            *value = map(*value);
                        }
                    }
                    SuspendKind::Async => {}
                    SuspendKind::AsyncCall { operands, .. } => {
                        for value in operands {
                            *value = map(*value);
                        }
                    }
                    SuspendKind::AsyncHandle { handle, .. } => *handle = map(*handle),
                }
            }
            Self::Unreachable { .. } | Self::Trap(_) => {}
        }
    }

    /// Returns the source position for a terminator that can own a trap site.
    #[must_use]
    pub fn trap_site_position(&self) -> Option<&Pos> {
        match self {
            Self::Return { pos, .. } | Self::Suspend { pos, .. } => Some(pos),
            Self::Trap(trap) => Some(&trap.pos),
            Self::Branch(_) | Self::ConditionalBranch { .. } | Self::Switch { .. } => None,
            Self::Unreachable { .. } => None,
        }
    }
}
