//! Append spread sources at their source positions (§434).
use super::*;
impl FunctionBuilder<'_, '_> {
    /// Build one result before evaluation reaches later writers.
    pub(super) fn lower_ordered_spread(
        &mut self,
        expr: &hir::Expr,
        elements: &[hir::ArrayLitElem],
        element_type: &Type,
    ) -> Result<l::Operand, LowerError> {
        let output = self
            .emit(
                l::InstructionKind::ArrayLiteral,
                vec![],
                Some(l::ValueType::Data(expr.ty.clone())),
                false,
                vec![l::Trap {
                    kind: l::TrapKind::Allocation,
                    pos: expr.pos.clone(),
                }],
                expr.pos.clone(),
            )?
            .ok_or_else(|| self.error(&expr.pos, "spread result is missing"))?;
        self.hold_input(&output, &expr.pos)?;
        let binding = self.declare_hidden_binding(
            "<spread result>",
            l::ValueType::Data(expr.ty.clone()),
            output,
        );
        for (index, element) in elements.iter().enumerate() {
            let pos = &element.expr.pos;
            if element.spread.is_some() {
                if super::spread_compat::accepts(&element.expr.ty, element_type, &|id| {
                    self.lowering
                        .hir
                        .classes
                        .get(id.0)
                        .is_some_and(|c| c.is_value)
                })
                .is_ok()
                {
                    let source = self.require_expr(&element.expr)?;
                    let output = self.read_binding(binding, pos)?;
                    let reserve = elements[index + 1..]
                        .iter()
                        .filter(|e| e.spread.is_none())
                        .count();
                    let mut traps = vec![
                        l::Trap {
                            kind: l::TrapKind::DevOnlyLifetime(0),
                            pos: pos.clone(),
                        },
                        l::Trap {
                            kind: l::TrapKind::Allocation,
                            pos: pos.clone(),
                        },
                    ];
                    if matches!(element.expr.ty, Type::Array(_) | Type::Set(_)) {
                        traps.push(l::Trap {
                            kind: l::TrapKind::DevOnlyLifetime(1),
                            pos: pos.clone(),
                        });
                    }
                    if matches!(element.expr.ty, Type::FixedArray(..)) {
                        self.acquire_stored_operands(
                            std::slice::from_ref(&source),
                            vec![StoredOperand {
                                index: 0,
                                ty: l::ValueType::Data(element.expr.ty.clone()),
                                action: OwnerStoreAction::Acquire(
                                    hir::AsyncCopySite::SpreadElement,
                                ),
                                pos: pos.clone(),
                            }],
                        )?;
                    }
                    self.emit(
                        l::InstructionKind::Call(l::CallTarget {
                            empty_removal: subscript_compiler::hir::EmptyRemoval::Trap,
                            position: l::CallPosition::None,
                            kind: l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayAppend),
                            parameter_types: vec![],
                            return_type: Some(l::ValueType::Data(Type::I32)),
                        }),
                        vec![output, source.clone(), i32_constant(reserve as i32)],
                        Some(l::ValueType::Data(Type::I32)),
                        true,
                        traps,
                        pos.clone(),
                    )?;
                    if let l::Operand::Value(value) = &source {
                        if self
                            .values
                            .get(value.0 as usize)
                            .is_some_and(|definition| definition.fresh_owner)
                            && !self.moved_async_owners.contains(value)
                        {
                            self.release_owner(
                                source.clone(),
                                &l::ValueType::Data(element.expr.ty.clone()),
                                pos,
                            )?;
                            self.moved_async_owners.insert(*value);
                        }
                    }
                } else {
                    let output = self.read_binding(binding, pos)?;
                    self.append_spread_into(&element.expr, element_type, Some(output))?;
                }
            } else {
                let value = self.lower_stored_expr(element_type, &element.expr)?;
                let output = self.read_binding(binding, pos)?;
                self.emit_store_instruction(
                    l::InstructionKind::Call(l::CallTarget {
                        empty_removal: subscript_compiler::hir::EmptyRemoval::Trap,
                        position: l::CallPosition::None,
                        kind: l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayPush),
                        parameter_types: vec![],
                        return_type: Some(l::ValueType::Data(Type::I32)),
                    }),
                    vec![output, value],
                    vec![StoredOperand {
                        index: 1,
                        ty: l::ValueType::Data(element_type.clone()),
                        action: OwnerStoreAction::Acquire(hir::AsyncCopySite::SpreadElement),
                        pos: pos.clone(),
                    }],
                    (Some(l::ValueType::Data(Type::I32)), true),
                    vec![
                        l::Trap {
                            kind: l::TrapKind::DevOnlyLifetime(0),
                            pos: pos.clone(),
                        },
                        l::Trap {
                            kind: l::TrapKind::Allocation,
                            pos: pos.clone(),
                        },
                    ],
                    pos.clone(),
                )?;
            }
        }
        self.read_binding(binding, &expr.pos)
    }
}
