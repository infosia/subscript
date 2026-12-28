//! Switch dispatch and clause flow (§428).

use super::*;

impl FunctionBuilder<'_, '_> {
    /// Lowers dispatch, fall-through, and exits with guarded nullable reads (§428).
    pub(super) fn lower_switch(
        &mut self,
        disc: &hir::Expr,
        cases: &[hir::SwitchCase],
        pos: &Pos,
    ) -> Result<(), LowerError> {
        let value = self.require_expr(disc)?;
        let exit = self.new_state_block(Vec::new(), Some("switch.exit".to_string()), &[]);
        let has_case_test = cases.iter().any(|case| case.test.is_some());
        let exhaustive_alias = subscript_compiler::alias_switch_has_all_labels(&disc.ty, cases)
            && cases.iter().all(|case| case.test.is_some());
        let no_match = if exhaustive_alias {
            let block = self.new_block(Vec::new(), Some("switch.exhaustive".to_string()));
            self.blocks[block.0 as usize].terminator =
                Some(l::Terminator::Unreachable { pos: pos.clone() });
            block
        } else {
            exit
        };
        let case_blocks = cases
            .iter()
            .enumerate()
            .map(|(index, _)| {
                self.new_state_block(Vec::new(), Some(format!("switch.case.{index}")), &[])
            })
            .collect::<Vec<_>>();
        let mut default = no_match;
        for (case, block) in cases.iter().zip(&case_blocks) {
            if case.test.is_none() {
                default = *block;
            }
        }
        let nullable_string = disc.ty.nullable_switch_discriminant() == Some(&Type::Str);
        let dynamic_alias = match disc.ty {
            Type::StringAlias(alias)
                if cases
                    .iter()
                    .filter_map(|case| case.test.as_ref())
                    .any(|test| test.ty == Type::Str) =>
            {
                Some(alias)
            }
            _ => None,
        };
        let absence = dynamic_alias
            .and_then(|alias| self.lowering.hir.string_aliases.get(alias.0))
            .map(hir::StringAliasDef::absence_discriminant);
        let all_constant = cases
            .iter()
            .filter_map(|case| case.test.as_ref())
            .all(|test| constant_expr(test).is_some());
        if !has_case_test {
            let edge = self.block_target(default, Vec::new())?;
            self.terminate(l::Terminator::Branch(edge), pos)?;
        } else if all_constant {
            let arms = cases
                .iter()
                .zip(&case_blocks)
                .filter_map(|(case, block)| {
                    case.test.as_ref().map(|test| {
                        Ok(l::SwitchArm {
                            value: constant_expr(test).ok_or_else(|| {
                                self.error(&test.pos, "switch case has no constant")
                            })?,
                            target: self.block_target(*block, Vec::new())?,
                        })
                    })
                })
                .collect::<Result<Vec<_>, LowerError>>()?;
            let default = self.block_target(default, Vec::new())?;
            self.terminate(
                l::Terminator::Switch {
                    value,
                    arms,
                    default,
                },
                pos,
            )?;
        } else {
            let tests = cases
                .iter()
                .enumerate()
                .filter_map(|(index, case)| case.test.as_ref().map(|test| (index, test)))
                .collect::<Vec<_>>();
            if tests.is_empty() {
                let edge = self.block_target(default, Vec::new())?;
                self.terminate(l::Terminator::Branch(edge), pos)?;
            }
            for (test_index, (case_index, test)) in tests.iter().enumerate() {
                let test_value = self.require_expr(test)?;
                let make_miss = |builder: &mut Self| {
                    if test_index + 1 == tests.len() {
                        default
                    } else {
                        builder.new_state_block(
                            Vec::new(),
                            Some(format!("switch.test.{}", test_index + 1)),
                            &[],
                        )
                    }
                };
                let guarded = (nullable_string && test.ty != Type::Null)
                    || (dynamic_alias.is_some() && test.ty == Type::Str);
                let guarded_miss = guarded.then(|| make_miss(self));
                // §428 rule 8: evaluate the label once, then guard the string read.
                if let Some(miss) = guarded_miss {
                    let is_null = self
                        .emit(
                            l::InstructionKind::Binary(l::BinaryOp::Eq),
                            vec![
                                value.clone(),
                                l::Operand::Constant(l::Constant {
                                    ty: if nullable_string {
                                        Type::Null
                                    } else {
                                        disc.ty.clone()
                                    },
                                    kind: absence
                                        .map_or(l::ConstantKind::Null, l::ConstantKind::Integer),
                                }),
                            ],
                            Some(l::ValueType::Data(Type::Bool)),
                            false,
                            Vec::new(),
                            test.pos.clone(),
                        )?
                        .ok_or_else(|| self.error(&test.pos, "switch null test has no value"))?;
                    let comparison =
                        self.new_state_block(Vec::new(), Some("switch.string".to_string()), &[]);
                    let then_target = self.block_target(miss, Vec::new())?;
                    let else_target = self.block_target(comparison, Vec::new())?;
                    self.terminate(
                        l::Terminator::ConditionalBranch {
                            condition: is_null,
                            then_target,
                            else_target,
                        },
                        &test.pos,
                    )?;
                    self.enter_block(comparison)?;
                }
                let (left_value, test_value) = if let Some(alias) =
                    dynamic_alias.filter(|_| test.ty == Type::Str)
                {
                    let subject = self
                        .emit(
                            l::InstructionKind::AliasString(alias),
                            vec![value.clone()],
                            Some(l::ValueType::Data(Type::Str)),
                            false,
                            convert_traps(&cases[*case_index].comparison_trap_sites(disc)),
                            test.pos.clone(),
                        )?
                        .ok_or_else(|| self.error(&test.pos, "alias switch string has no value"))?;
                    (subject, self.string_operand(test_value, &test.pos)?)
                } else if nullable_string && test.ty == Type::Null {
                    (value.clone(), test_value)
                } else if nullable_string {
                    (
                        self.string_operand(value.clone(), &test.pos)?,
                        self.string_operand(test_value, &test.pos)?,
                    )
                } else {
                    (
                        value.clone(),
                        self.coerce_operand(
                            test_value,
                            l::ValueType::Data(disc.ty.clone()),
                            &test.pos,
                        )?,
                    )
                };
                let equal = self
                    .emit(
                        l::InstructionKind::Binary(l::BinaryOp::Eq),
                        vec![left_value, test_value],
                        Some(l::ValueType::Data(Type::Bool)),
                        false,
                        Vec::new(),
                        test.pos.clone(),
                    )?
                    .ok_or_else(|| self.error(&test.pos, "switch test has no value"))?;
                let miss = guarded_miss.unwrap_or_else(|| make_miss(self));
                let then_target = self.block_target(case_blocks[*case_index], Vec::new())?;
                let else_target = self.block_target(miss, Vec::new())?;
                self.terminate(
                    l::Terminator::ConditionalBranch {
                        condition: equal,
                        then_target,
                        else_target,
                    },
                    &test.pos,
                )?;
                if test_index + 1 != tests.len() {
                    self.enter_block(miss)?;
                }
            }
        }
        self.controls.push(self.control(exit, None));
        let mut previous_end = None;
        for (index, (case, block)) in cases.iter().zip(&case_blocks).enumerate() {
            if let Some(end) = previous_end {
                self.current = Some(end);
                let edge = self.block_target(*block, Vec::new())?;
                self.terminate(l::Terminator::Branch(edge), &case.pos)?;
            }
            self.enter_block(*block)?;
            self.lower_scoped(&case.body)?;
            previous_end = self.current;
            if index + 1 == cases.len() {
                if let Some(end) = previous_end.take() {
                    self.current = Some(end);
                    let edge = self.block_target(exit, Vec::new())?;
                    self.terminate(l::Terminator::Branch(edge), &case.pos)?;
                }
            }
        }
        self.controls.pop();
        let exit_reachable = self.block_reachable(exit);
        if exit_reachable {
            self.enter_block(exit)?;
        } else {
            self.current = None;
        }
        Ok(())
    }
}
