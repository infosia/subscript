//! Per-element nullable value conversions (§409).
use super::fixed_traversal::FixedSubject;
use super::*;
impl FunctionBuilder<'_, '_> {
    pub(super) fn lower_boxing_spread(
        &mut self,
        subject: &hir::Expr,
        element: &Type,
    ) -> Result<l::Operand, LowerError> {
        self.append_spread_into(subject, element, None)
    }

    pub(super) fn append_spread_into(
        &mut self,
        subject: &hir::Expr,
        element: &Type,
        output: Option<l::Operand>,
    ) -> Result<l::Operand, LowerError> {
        let pos = &subject.pos;
        let ty = match &subject.ty {
            Type::Array(t) | Type::FixedArray(t, _) | Type::Set(t) => t.as_ref(),
            _ => return Err(self.error(pos, "boxing spread requires an array")),
        };
        let kind = match subject.ty {
            Type::Array(_) => hir::ForOfKind::ArrayValues,
            Type::Set(_) => hir::ForOfKind::SetValues,
            _ => hir::ForOfKind::FixedArrayValues,
        };
        let append_existing = output.is_some();
        let output = if let Some(output) = output {
            output
        } else {
            self.emit(
                l::InstructionKind::ArrayLiteral,
                Vec::new(),
                Some(l::ValueType::Data(Type::Array(Box::new(element.clone())))),
                false,
                vec![l::Trap {
                    kind: l::TrapKind::Allocation,
                    pos: pos.clone(),
                }],
                pos.clone(),
            )?
            .ok_or_else(|| self.error(pos, "boxing spread has no result"))?
        };
        self.scopes.push(HashMap::new());
        let (cursor, fixed_subject) = match convert_for_of(kind) {
            Some(kind) => {
                let value = self.require_expr(subject)?;
                self.own_for_of_subject(subject, &value, pos)?;
                let traps = convert_traps(&subject.statement_read_sites(self.lowering.hir));
                let bound = l::IteratorBoundKind::Live;
                let cursor = self.create_iterator(value, kind, ty.clone(), bound, pos, traps)?;
                (Some(cursor), None)
            }
            None => (None, Some(self.fixed_subject(subject, pos)?)),
        };
        let (cursor_binding, bound) = match cursor {
            Some((iterator_type, iterator)) => {
                let bound = self.iterator_bound(&iterator, pos)?;
                let binding =
                    self.declare_hidden_binding("<for-of cursor>", iterator_type, iterator);
                (Some(binding), bound)
            }
            None => (None, self.fixed_bound(&subject.ty, pos)?),
        };
        let index = i32_constant(0);
        let index_binding =
            self.declare_hidden_binding("<for-of index>", l::ValueType::Data(Type::I32), index);
        let bound_binding =
            self.declare_hidden_binding("<for-of bound>", l::ValueType::Data(Type::I32), bound);
        let mut traversal = vec![index_binding, bound_binding];
        traversal.extend(cursor_binding);
        traversal.extend(fixed_subject.iter().flat_map(FixedSubject::kept_bindings));
        let header = self.new_state_block(Vec::new(), Some("for-of.cond".to_string()), &traversal);
        let body_block = self.new_block(Vec::new(), Some("for-of.body".to_string()));
        let step_block =
            self.new_state_block(Vec::new(), Some("for-of.step".to_string()), &traversal);
        let exit = self.new_state_block(Vec::new(), Some("for-of.exit".to_string()), &[]);
        let edge = self.block_target(header, Vec::new())?;
        self.terminate(l::Terminator::Branch(edge), pos)?;
        self.enter_block(header)?;
        let more = self.traversal_has_next(cursor_binding, index_binding, bound_binding, pos)?;
        let exit_target = self.block_target(exit, Vec::new())?;
        self.terminate(
            l::Terminator::ConditionalBranch {
                condition: more,
                then_target: target(body_block, Vec::new()),
                else_target: exit_target,
            },
            pos,
        )?;
        self.controls.push(self.control(exit, Some(step_block)));
        self.current = Some(body_block);
        let index = self.read_binding(index_binding, pos)?;
        let value = match (&fixed_subject, cursor_binding) {
            (Some(fixed), _) => self.fixed_element(fixed, index, ty, pos)?,
            (None, Some(cursor_binding)) => {
                let cursor = self.read_binding(cursor_binding, pos)?;
                let bound = self.read_binding(bound_binding, pos)?;
                self.emit(
                    l::InstructionKind::IteratorValue,
                    vec![cursor, index, bound],
                    Some(l::ValueType::Data(ty.clone())),
                    false,
                    Vec::new(),
                    pos.clone(),
                )?
                .ok_or_else(|| self.error(pos, "iterator value produced no value"))?
            }
            (None, None) => return Err(self.error(pos, "a traversal has no cursor")),
        };
        let boxed = if ty == &Type::Null {
            let kind = if let Type::StringAlias(alias) = element {
                let discriminant = self
                    .lowering
                    .hir
                    .string_aliases
                    .get(alias.0)
                    .map(hir::StringAliasDef::absence_discriminant)
                    .ok_or_else(|| self.error(pos, "spread alias is missing"))?;
                l::ConstantKind::Integer(discriminant)
            } else {
                l::ConstantKind::Null
            };
            l::Operand::Constant(l::Constant {
                ty: element.clone(),
                kind,
            })
        } else {
            let Type::Class(payload) = ty else {
                return Err(self.error(pos, "boxing spread payload is not a class"));
            };
            self.emit(
                l::InstructionKind::BoxValue { payload: *payload },
                vec![value],
                Some(l::ValueType::Data(element.clone())),
                false,
                vec![l::Trap {
                    kind: l::TrapKind::Allocation,
                    pos: pos.clone(),
                }],
                pos.clone(),
            )?
            .ok_or_else(|| self.error(pos, "boxing spread produced no handle"))?
        };
        let boxed = self.coerce_operand(boxed, l::ValueType::Data(element.clone()), pos)?;
        let mut push_traps = vec![l::Trap {
            kind: l::TrapKind::DevOnlyLifetime(0),
            pos: pos.clone(),
        }];
        if append_existing {
            push_traps.push(l::Trap {
                kind: l::TrapKind::Allocation,
                pos: pos.clone(),
            });
        }
        self.emit_store_instruction(
            l::InstructionKind::Call(l::CallTarget {
                empty_removal: subscript_compiler::hir::EmptyRemoval::Trap,
                position: l::CallPosition::None,
                kind: l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::ArrayPush),
                parameter_types: Vec::new(),
                return_type: Some(l::ValueType::Data(Type::I32)),
            }),
            vec![output.clone(), boxed],
            vec![StoredOperand {
                index: 1,
                ty: l::ValueType::Data(element.clone()),
                action: OwnerStoreAction::Acquire(hir::AsyncCopySite::SpreadElement),
                pos: pos.clone(),
            }],
            (Some(l::ValueType::Data(Type::I32)), true),
            push_traps,
            pos.clone(),
        )?;
        if self.current.is_some() {
            let edge = self.block_target(step_block, Vec::new())?;
            self.terminate(l::Terminator::Branch(edge), pos)?;
        }
        let step_reachable = self.block_reachable(step_block);
        if step_reachable {
            self.enter_block(step_block)?;
            let index = self.read_binding(index_binding, pos)?;
            if let Some(cursor_binding) = cursor_binding {
                self.advance_cursor(cursor_binding, &index, bound_binding, pos)?;
            }
            let next_index = self
                .emit(
                    l::InstructionKind::Binary(l::BinaryOp::Add),
                    vec![
                        index,
                        l::Operand::Constant(l::Constant {
                            ty: Type::I32,
                            kind: l::ConstantKind::Integer(1),
                        }),
                    ],
                    Some(l::ValueType::Data(Type::I32)),
                    false,
                    Vec::new(),
                    pos.clone(),
                )?
                .ok_or_else(|| self.error(pos, "advanced iterator index is missing"))?;
            self.bindings[index_binding.0].value = Some(next_index);
            let edge = self.block_target(header, Vec::new())?;
            self.terminate(l::Terminator::Branch(edge), pos)?;
        }
        self.controls.pop();
        self.enter_block(exit)?;
        self.exit_actions(self.scopes.len() - 1, self.usings.len(), pos)?;
        if let Some(fixed) = &fixed_subject {
            self.finish_fixed_subject(fixed, pos)?;
        }
        self.scopes.pop();
        Ok(output)
    }

    fn box_binary(
        &mut self,
        op: l::BinaryOp,
        a: l::Operand,
        b: l::Operand,
        ty: Type,
        pos: &Pos,
    ) -> Result<l::Operand, LowerError> {
        self.emit(
            l::InstructionKind::Binary(op),
            vec![a, b],
            Some(l::ValueType::Data(ty)),
            false,
            vec![],
            pos.clone(),
        )?
        .ok_or_else(|| self.error(pos, "boxing range has no result"))
    }
    fn box_select(
        &mut self,
        condition: l::Operand,
        yes: l::Operand,
        no: l::Operand,
        pos: &Pos,
    ) -> Result<l::Operand, LowerError> {
        let a = self.new_block(vec![], None);
        let b = self.new_block(vec![], None);
        let end = self.new_block(vec![l::ValueType::Data(Type::I32)], None);
        self.terminate(
            l::Terminator::ConditionalBranch {
                condition,
                then_target: target(a, vec![]),
                else_target: target(b, vec![]),
            },
            pos,
        )?;
        self.enter_block(a)?;
        self.terminate(l::Terminator::Branch(target(end, vec![yes])), pos)?;
        self.enter_block(b)?;
        self.terminate(l::Terminator::Branch(target(end, vec![no])), pos)?;
        self.enter_block(end)?;
        Ok(l::Operand::Value(self.blocks[end.0 as usize].parameters[0]))
    }
    fn box_range(
        &mut self,
        n: l::Operand,
        len: l::Operand,
        pos: &Pos,
    ) -> Result<l::Operand, LowerError> {
        let negative =
            self.box_binary(l::BinaryOp::Lt, n.clone(), i32_constant(0), Type::Bool, pos)?;
        let offset = self.box_binary(l::BinaryOp::Add, len.clone(), n.clone(), Type::I32, pos)?;
        let n = self.box_select(negative, offset, n, pos)?;
        let negative =
            self.box_binary(l::BinaryOp::Lt, n.clone(), i32_constant(0), Type::Bool, pos)?;
        let n = self.box_select(negative, i32_constant(0), n, pos)?;
        let over = self.box_binary(l::BinaryOp::Gt, n.clone(), len.clone(), Type::Bool, pos)?;
        self.box_select(over, len, n, pos)
    }
    pub(super) fn lower_boxing_fill(
        &mut self,
        args: &[hir::Expr],
        expr: &hir::Expr,
    ) -> Result<l::Operand, LowerError> {
        let pos = &expr.pos;
        self.scopes.push(HashMap::new());
        let mut values = Vec::new();
        let embedded = self.embedded_header_extension(
            &match &args[0].ty {
                Type::Array(t) => *t.clone(),
                _ => Type::Void,
            },
            &args[1],
        );
        for (index, arg) in args.iter().enumerate() {
            if index == 1 && embedded.is_some() {
                if let hir::ExprKind::Field { obj, .. } = &arg.kind {
                    values.push(self.require_expr(obj)?);
                } else {
                    return Err(self.error(pos, "embedded fill requires a projection"));
                }
            } else {
                values.push(self.require_expr(arg)?);
            }
        }
        if embedded.is_none() {
            values[1] = self.coerce_operand(
                values[1].clone(),
                l::ValueType::Data(args[1].ty.clone()),
                &args[1].pos,
            )?;
        }
        let receiver = values[0].clone();
        let Type::Array(element) = &args[0].ty else {
            return Err(self.error(pos, "boxing fill needs an array"));
        };
        let Type::Class(payload) = args[1].ty else {
            return Err(self.error(pos, "boxing fill needs a value"));
        };
        let len = self
            .emit(
                l::InstructionKind::Length,
                vec![receiver.clone()],
                Some(l::ValueType::Data(Type::I32)),
                false,
                vec![l::Trap {
                    kind: l::TrapKind::DevOnlyLifetime(0),
                    pos: args[0].pos.clone(),
                }],
                pos.clone(),
            )?
            .ok_or_else(|| self.error(pos, "fill length missing"))?;
        let start = self.box_range(
            values.get(2).cloned().unwrap_or(i32_constant(0)),
            len.clone(),
            pos,
        )?;
        let end = self.box_range(values.get(3).cloned().unwrap_or(len.clone()), len, pos)?;
        let binding = self.declare_hidden_binding(
            "<boxing fill index>",
            l::ValueType::Data(Type::I32),
            start,
        );
        let header = self.new_state_block(vec![], None, &[binding]);
        let body = self.new_block(vec![], None);
        let exit = self.new_state_block(vec![], None, &[]);
        let edge = self.block_target(header, vec![])?;
        self.terminate(l::Terminator::Branch(edge), pos)?;
        self.enter_block(header)?;
        let index = self.read_binding(binding, pos)?;
        let condition = self.box_binary(l::BinaryOp::Lt, index.clone(), end, Type::Bool, pos)?;
        let exit_target = self.block_target(exit, vec![])?;
        self.terminate(
            l::Terminator::ConditionalBranch {
                condition,
                then_target: target(body, vec![]),
                else_target: exit_target,
            },
            pos,
        )?;
        self.enter_block(body)?;
        let box_kind = embedded.map_or(l::InstructionKind::BoxValue { payload }, |(payload, _)| {
            l::InstructionKind::BoxEmbeddedHeader { payload }
        });
        let boxed = self
            .emit(
                box_kind,
                vec![values[1].clone()],
                Some(l::ValueType::Data(*element.clone())),
                false,
                vec![l::Trap {
                    kind: l::TrapKind::Allocation,
                    pos: args[1].pos.clone(),
                }],
                args[1].pos.clone(),
            )?
            .ok_or_else(|| self.error(pos, "fill box missing"))?;
        let next = self.box_binary(
            l::BinaryOp::Add,
            index.clone(),
            i32_constant(1),
            Type::I32,
            pos,
        )?;
        let mut call = expr.clone();
        let mut operands = Vec::new();
        for (i, (operand, ty)) in [
            (receiver.clone(), args[0].ty.clone()),
            (boxed, *element.clone()),
            (index, Type::I32),
            (next.clone(), Type::I32),
        ]
        .into_iter()
        .enumerate()
        {
            let name = format!("<boxing fill argument {i}>");
            let argument_binding =
                self.declare_hidden_binding(&name, l::ValueType::Data(ty.clone()), operand);
            if let Some(scope) = self.scopes.last_mut() {
                scope.insert(name.clone(), argument_binding);
            }
            let mut arg = expr.clone();
            if i == 0 {
                arg.pos = args[0].pos.clone();
            }
            arg.ty = ty.clone();
            arg.kind = hir::ExprKind::Local(name, ty, false);
            operands.push(arg);
        }
        call.kind = hir::ExprKind::Call {
            reference_writes: vec![],
            empty_removal: subscript_compiler::hir::EmptyRemoval::Trap,
            box_fill: false,
            callee: hir::Callee::Arr(hir::ArrFn::Fill),
            args: operands.clone(),
        };
        self.lower_call(&hir::Callee::Arr(hir::ArrFn::Fill), &operands, &call, false)?;
        self.bindings[binding.0].value = Some(next);
        let edge = self.block_target(header, vec![])?;
        self.terminate(l::Terminator::Branch(edge), pos)?;
        self.enter_block(exit)?;
        self.scopes.pop();
        Ok(receiver)
    }
}
