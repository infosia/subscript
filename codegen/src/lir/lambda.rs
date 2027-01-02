//! Lowering for lambdas, async calls, and async handles.

use super::*;

type ResolvedAsyncTarget = (
    l::CallTarget,
    Vec<l::Operand>,
    Vec<StoredOperand>,
    Option<exception::HandlerFrame>,
);

impl<'a, 'm> FunctionBuilder<'a, 'm> {
    pub(super) fn lower_lambda(
        &mut self,
        params: &[hir::Param],
        ret: &Type,
        body: &[hir::Stmt],
        captures: &[hir::Capture],
        expr: &hir::Expr,
    ) -> Result<l::Operand, LowerError> {
        self.lower_lambda_with_id(params, ret, body, captures, expr)
            .map(|(_, closure)| closure)
    }

    pub(super) fn lower_lambda_with_id(
        &mut self,
        params: &[hir::Param],
        ret: &Type,
        body: &[hir::Stmt],
        captures: &[hir::Capture],
        expr: &hir::Expr,
    ) -> Result<(l::FunctionId, l::Operand), LowerError> {
        if let hir::ExprKind::Lambda {
            group: Some(group), ..
        } = &expr.kind
        {
            if self
                .lowering
                .group_members
                .get(group)
                .is_some_and(|members| members.len() > 1)
            {
                return self.lower_group_lambda(*group, expr);
            }
        }
        let mut capture_values = captures
            .iter()
            .map(|capture| {
                let binding = self.lookup_binding(&capture.name, &expr.pos)?;
                if capture.by_reference {
                    return self.reference_capture_operand(binding, capture, &expr.pos);
                }
                self.read_binding(binding, &expr.pos)
            })
            .collect::<Result<Vec<_>, _>>()?;
        // A lambda body is its own function; the check derives its fact
        // (compiler.md §115.6 rule 3).
        let hir::ExprKind::Lambda {
            id: lambda_id,
            can_raise,
            is_async,
            owns_environment,
            ..
        } = &expr.kind
        else {
            return Err(self.error(&expr.pos, "a lambda lowers from a lambda expression"));
        };
        let can_raise = *can_raise;
        let is_async = *is_async;
        // §181 rule 2 and §186 rule 4: an owning lambda allocates its environment.
        let owned_environment = *owns_environment && !captures.is_empty();
        let id = self.lowering.allocate_function_id();
        let function = FunctionInput {
            position_source: hir::PositionSource::Own,
            symbol: None,
            lambda_id: Some(*lambda_id),
            default_owner: None,
            is_default: false,
            owned_environment,
            name: format!(
                "<lambda {}:{}:{}>",
                expr.pos.file, expr.pos.line, expr.pos.col
            ),
            exported: false,
            is_generator: false,
            is_async,
            creation_traps: if is_async {
                vec![hir::TrapSite::Allocation {
                    pos: expr.pos.clone(),
                }]
            } else {
                Vec::new()
            },
            host_entry_traps: None,
            can_raise,
            params: params.to_vec(),
            ret: ret.clone(),
            body: body.to_vec(),
            pos: expr.pos.clone(),
        };
        let mut lowered_captures = captures.to_vec();
        if owned_environment {
            let class = ClassId(self.lowering.classes.len());
            let first_field = self
                .lowering
                .classes
                .iter()
                .map(|class| class.fields.len())
                .sum::<usize>() as u32;
            let fields = captures
                .iter()
                .enumerate()
                .map(|(index, capture)| l::Field {
                    id: l::FieldId(first_field + index as u32),
                    source_name: capture.name.clone(),
                    ty: capture.ty.clone(),
                    is_defaulted: false,
                    is_absence_capable: false,
                    foreign_provenance: None,
                    pos: expr.pos.clone(),
                })
                .collect();
            self.lowering.classes.push(l::Class {
                id: class,
                source_name: if is_async {
                    format!("<async environment {}>", id.0)
                } else {
                    format!("<callback environment {}>", id.0)
                },
                is_value: false,
                is_descriptor: false,
                is_boundary: false,
                copies_boundary_bytes: false,
                boundary_header: None,
                is_embedded_header: false,
                callback_lifetime: subscript_compiler::types::CallbackLifetime::Context,
                alignment: None,
                fields,
                field_releases: Vec::new(),
                constructor: None,
                methods: Vec::new(),
                index_signature: None,
                pos: expr.pos.clone(),
            });
            self.lowering
                .field_definitions
                .add_class(class.0, &self.lowering.classes[class.0]);
            self.lowering
                .handle_classes
                .push(subscript_compiler::types::HandleClass::Reference);
            let environment = self
                .emit(
                    l::InstructionKind::AllocateClass(class),
                    Vec::new(),
                    Some(l::ValueType::Data(Type::Class(class))),
                    false,
                    vec![l::Trap {
                        kind: l::TrapKind::Allocation,
                        pos: expr.pos.clone(),
                    }],
                    expr.pos.clone(),
                )?
                .ok_or_else(|| self.error(&expr.pos, "owned environment has no value"))?;
            for (index, value) in capture_values.into_iter().enumerate() {
                self.store_class_field(class, index, environment.clone(), value, &expr.pos)?;
            }
            capture_values = vec![environment];
            // The body builder reads each captured binding from this class.
            let mut environment_capture = captures[0].clone();
            environment_capture.name = "<owned environment>".into();
            environment_capture.ty = Type::Class(class);
            lowered_captures.insert(0, environment_capture);
        }
        self.lowering.lambda_environments.insert(
            *lambda_id,
            (id, owned_environment, lowered_captures.clone()),
        );
        self.lowering.lower_function_input(
            id,
            function,
            l::FunctionKind::Lambda,
            None,
            lowered_captures,
        )?;
        let closure = self
            .emit(
                l::InstructionKind::MakeClosure(id),
                capture_values,
                Some(l::ValueType::Data(expr.ty.clone())),
                false,
                convert_traps(
                    &expr.trap_sites_with_lookup(&self.lowering.lookup, self.lowering.reload),
                ),
                expr.pos.clone(),
            )?
            .ok_or_else(|| self.error(&expr.pos, "lambda produced no function value"))?;
        Ok((id, closure))
    }

    fn resolve_async_target(
        &mut self,
        callee: &hir::AsyncCallee,
        args: &[hir::Expr],
        return_type: Option<l::ValueType>,
        pos: &Pos,
        guard_defaults: bool,
    ) -> Result<ResolvedAsyncTarget, LowerError> {
        let (kind, mut operands, params) = match callee {
            hir::AsyncCallee::Function(name) => {
                let record = self
                    .lowering
                    .free_functions
                    .get(name)
                    .cloned()
                    .ok_or_else(|| {
                        self.error(
                            pos,
                            format!("unknown async function `{}`", name.source_name()),
                        )
                    })?;
                let function = self
                    .lowering
                    .lookup
                    .function(name)
                    .cloned()
                    .ok_or_else(|| self.error(pos, "async function body is missing"))?;
                (
                    l::CallTargetKind::Function(record.id),
                    Vec::new(),
                    function
                        .params
                        .iter()
                        .map(CallParam::from)
                        .collect::<Vec<_>>(),
                )
            }
            hir::AsyncCallee::Method {
                class,
                receiver,
                name,
            } => {
                let record = self.lowering.method_record(class.0, name, pos)?;
                let function = self
                    .lowering
                    .lookup
                    .method(&Type::Class(*class), name)
                    .cloned()
                    .ok_or_else(|| self.error(pos, "async method body is missing"))?;
                (
                    l::CallTargetKind::Method(record.method.expect("async method id")),
                    vec![self.require_expr(receiver)?],
                    function
                        .params
                        .iter()
                        .map(CallParam::from)
                        .collect::<Vec<_>>(),
                )
            }
        };
        let mut parameter_types = if let hir::AsyncCallee::Method { class, .. } = callee {
            vec![l::ValueType::Data(Type::Class(*class))]
        } else {
            Vec::new()
        };
        parameter_types.extend(
            params
                .iter()
                .map(|parameter| l::ValueType::Data(parameter.ty.clone())),
        );
        let explicit_offset = operands.len();
        let receiver = operands.first().cloned().map(PreparedBase::Value);
        let mut pending = self.lower_explicit_arguments(&params, args, false, None, pos)?;
        let guarded = guard_defaults && self.needs_async_defaults(&params, args.len());
        if guarded {
            self.begin_async_defaults(pos)?;
        }
        self.lower_argument_defaults(
            defaults::DefaultOwner::from_target(&kind),
            &params,
            args,
            defaults::DefaultEnvironment {
                receiver: receiver.as_ref(),
                closure: None,
            },
            false,
            &mut pending,
            pos,
        )?;
        operands.extend(self.finish_call_arguments(pending)?);
        let boundary = if guarded { self.handlers.pop() } else { None };
        let target = l::CallTarget {
            empty_removal: subscript_compiler::hir::EmptyRemoval::Trap,
            position: l::CallPosition::None,
            kind,
            parameter_types,
            return_type,
        };
        let stored = params
            .iter()
            .enumerate()
            .map(|(index, parameter)| StoredOperand {
                index: explicit_offset + index,
                ty: l::ValueType::Data(parameter.ty.clone()),
                action: OwnerStoreAction::Acquire(hir::AsyncCopySite::CallArgument),
                pos: args.get(index).map_or_else(
                    || call_positions::callee_position(&parameter.pos, pos).clone(),
                    |argument| argument.pos.clone(),
                ),
            })
            .collect();
        Ok((target, operands, stored, boundary))
    }

    pub(super) fn lower_async_call(
        &mut self,
        callee: &hir::AsyncCallee,
        args: &[hir::Expr],
        expr: &hir::Expr,
    ) -> Result<Option<l::Operand>, LowerError> {
        let return_type = (expr.ty != Type::Void).then(|| l::ValueType::Data(expr.ty.clone()));
        let (target, operands, stored, boundary) =
            self.resolve_async_target(callee, args, return_type.clone(), &expr.pos, true)?;
        self.acquire_stored_operands(&operands, stored)?;
        if boundary.is_some() {
            self.finish_input_holds(None, &Type::Void, &expr.pos, true)?;
        }

        let typed_operands = operands
            .into_iter()
            .map(|operand| self.terminator_value(operand, &expr.pos))
            .collect::<Result<Vec<_>, _>>()?;
        let successor = self.new_block(
            return_type.clone().into_iter().collect(),
            Some("async-call.resume".to_string()),
        );
        let resume_value = return_type
            .as_ref()
            .map(|_| self.blocks[successor.0 as usize].parameters[0]);
        let (mut raise, traps) = split_await_raise(convert_traps(
            &expr.trap_sites_with_lookup(&self.lowering.lookup, self.lowering.reload),
        ));
        if boundary.is_some() && raise.is_empty() {
            raise.push(l::Trap {
                kind: l::TrapKind::Raise(l::RaiseEdge::Propagate),
                pos: expr.pos.clone(),
            });
        }
        let edge = self.block_target(successor, Vec::new())?;
        self.terminate(
            l::Terminator::Suspend {
                ownership: edge.ownership,
                kind: l::SuspendKind::AsyncCall {
                    target,
                    operands: typed_operands,
                },
                pos: expr.pos.clone(),
                successor,
                resume_value,
                arguments: edge.arguments,
                invalidates: self.array_values.clone(),
                traps,
            },
            &expr.pos,
        )?;
        self.finish_direct_async_defaults(boundary, successor, resume_value, expr)?;
        self.current = Some(successor);
        self.emit_await_raise(raise, &expr.ty, &expr.pos)?;
        if let Some(value) = resume_value {
            if expr.ty.counted_type().is_some() {
                self.values[value.0 as usize].fresh_owner = true;
            }
        }
        Ok(resume_value.map(l::Operand::Value))
    }

    pub(super) fn lower_async_handle_create(
        &mut self,
        callee: &hir::AsyncCallee,
        args: &[hir::Expr],
        expr: &hir::Expr,
    ) -> Result<l::Operand, LowerError> {
        self.scopes.push(HashMap::new());
        let Type::AsyncHandle(value) = &expr.ty else {
            return Err(self.error(&expr.pos, "async handle creation has a non-handle type"));
        };
        let return_type = (**value != Type::Void).then(|| l::ValueType::Data((**value).clone()));
        let (target, operands, stored, boundary) =
            self.resolve_async_target(callee, args, return_type, &expr.pos, true)?;
        let value = self
            .emit_store_instruction(
                l::InstructionKind::AsyncHandleCreate(target),
                operands,
                stored,
                (Some(l::ValueType::Data(expr.ty.clone())), true),
                convert_traps(
                    &expr.trap_sites_with_lookup(&self.lowering.lookup, self.lowering.reload),
                ),
                expr.pos.clone(),
            )?
            .ok_or_else(|| self.error(&expr.pos, "async handle creation produced no value"))?;
        let value = self.finish_async_defaults(boundary, value, expr)?;
        self.finish_input_holds(Some(value), &expr.ty, &expr.pos, true)?
            .ok_or_else(|| self.error(&expr.pos, "async handle creation lost its value"))
    }

    pub(super) fn lower_async_handle_await(
        &mut self,
        handle: &hir::Expr,
        expr: &hir::Expr,
    ) -> Result<Option<l::Operand>, LowerError> {
        let handle = self.require_expr(handle)?;
        let owned = matches!(&handle, l::Operand::Value(value)
            if self.values.get(value.0 as usize).is_some_and(|value| value.fresh_owner)
                && !self.moved_async_owners.contains(value));
        let handle = self.terminator_value(handle, &expr.pos)?;
        let return_type = (expr.ty != Type::Void).then(|| l::ValueType::Data(expr.ty.clone()));
        let successor = self.new_block(
            return_type.clone().into_iter().collect(),
            Some("async-handle.resume".to_string()),
        );
        let resume_value = return_type
            .as_ref()
            .map(|_| self.blocks[successor.0 as usize].parameters[0]);
        let (raise, traps) = split_await_raise(convert_traps(
            &expr.trap_sites_with_lookup(&self.lowering.lookup, self.lowering.reload),
        ));
        let edge = self.block_target(successor, Vec::new())?;
        self.terminate(
            l::Terminator::Suspend {
                ownership: edge.ownership,
                kind: l::SuspendKind::AsyncHandle { handle, owned },
                pos: expr.pos.clone(),
                successor,
                resume_value,
                arguments: edge.arguments,
                invalidates: self.array_values.clone(),
                traps,
            },
            &expr.pos,
        )?;
        self.current = Some(successor);
        self.emit_await_raise(raise, &expr.ty, &expr.pos)?;
        if let Some(value) = resume_value {
            if expr.ty.counted_type().is_some() {
                self.values[value.0 as usize].fresh_owner = true;
            }
        }
        Ok(resume_value.map(l::Operand::Value))
    }

    /// Starts the resume successor of an `await` with its raise site
    /// (`compiler.md` §116.1 rule 2), when the `await` is one.
    fn emit_await_raise(
        &mut self,
        raise: Vec<l::Trap>,
        ty: &Type,
        pos: &Pos,
    ) -> Result<(), LowerError> {
        self.emit(
            l::InstructionKind::AwaitRaise,
            Vec::new(),
            None,
            false,
            raise,
            pos.clone(),
        )?;
        let block = self
            .current
            .ok_or_else(|| self.error(pos, "await has no successor"))?;
        if let Some(instruction) = self.blocks[block.0 as usize].instructions.last_mut() {
            instruction.count_action = Some(l::CountAction::for_type(ty));
            if ty.counted_type().is_some() {
                instruction.traps.push(l::Trap {
                    kind: l::TrapKind::Call,
                    pos: pos.clone(),
                });
            }
        }
        Ok(())
    }
}

/// Splits the `Raise` site of an `await` from the traps of its suspension.
/// The raise site belongs to the resume successor, where the handler edge
/// reads the bindings after the resume (`compiler.md` §116.2 rule 3).
fn split_await_raise(traps: Vec<l::Trap>) -> (Vec<l::Trap>, Vec<l::Trap>) {
    traps
        .into_iter()
        .partition(|trap| matches!(trap.kind, l::TrapKind::Raise(_)))
}
