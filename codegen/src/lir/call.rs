//! Lowering for calls: target resolution, arguments, and argument defaults.

use super::*;

/// The evaluation order of compiler.md §295 rule 1a and §57.1.
fn call_operand_order<'e>(
    params: &'e [CallParam],
    args: &'e [hir::Expr],
    class: Option<&'e hir::ClassDef>,
) -> impl Iterator<Item = (&'e hir::Expr, bool)> {
    args.iter()
        .map(|arg| (arg, false))
        .chain(class.into_iter().flat_map(|class| {
            class
                .fields
                .iter()
                .filter_map(|field| field.init.as_ref())
                .map(|init| (init, false))
        }))
        .chain(
            params
                .iter()
                .skip(args.len())
                .filter_map(|param| param.default.as_ref().map(|default| (default, true))),
        )
}

impl<'a, 'm> FunctionBuilder<'a, 'm> {
    // compiler.md §440 rule 5: defaults use the owner's parameter facts.
    fn lambda_default_params(
        &self,
        id: hir::LambdaId,
        pos: &Pos,
    ) -> Result<&[hir::Param], LowerError> {
        match self
            .lowering
            .lambda_owners
            .get(&id)
            .map(|owner| &owner.kind)
        {
            Some(hir::ExprKind::Lambda { params, .. }) => Ok(params),
            _ => Err(self.error(pos, "lambda default owner is missing")),
        }
    }

    pub(super) fn lower_call(
        &mut self,
        callee: &hir::Callee,
        args: &[hir::Expr],
        expr: &hir::Expr,
        result_used: bool,
    ) -> Result<Option<l::Operand>, LowerError> {
        if matches!(expr.kind, hir::ExprKind::Call { box_fill: true, .. }) {
            return self.lower_boxing_fill(args, expr).map(Some);
        }
        self.scopes.push(HashMap::new());
        let result = self.lower_call_with_holds(callee, args, expr, result_used)?;
        self.finish_input_holds(result, &expr.ty, &expr.pos, result_used)
    }

    fn lower_call_with_holds(
        &mut self,
        callee: &hir::Callee,
        args: &[hir::Expr],
        expr: &hir::Expr,
        result_used: bool,
    ) -> Result<Option<l::Operand>, LowerError> {
        if let hir::Callee::Arr(operation) = callee {
            let static_operation = matches!(
                operation,
                hir::ArrFn::Map
                    | hir::ArrFn::Filter
                    | hir::ArrFn::Reduce
                    | hir::ArrFn::ReduceRight
                    | hir::ArrFn::ForEach
                    | hir::ArrFn::Some
                    | hir::ArrFn::Every
                    | hir::ArrFn::FindIndex
            );
            let dynamic_receiver = matches!(
                args.first().map(|argument| &argument.ty),
                Some(Type::Array(_))
            );
            // compiler.md §235 rule 5c: a converted callback is known too.
            let known_callback = args.get(1).is_some_and(|callback| {
                let callback = match &callback.kind {
                    hir::ExprKind::Cast(inner) => inner,
                    _ => callback,
                };
                matches!(
                    callback.kind,
                    hir::ExprKind::FuncRef(_) | hir::ExprKind::Lambda { .. }
                )
            });
            let fixed_receiver = args
                .first()
                .is_some_and(|receiver| is_fixed_array_callback(callee, receiver));
            // compiler.md §373 rule 7: a `map` with a counted result has one
            // lowering, the inline loop, for each callback form.
            let counted_map = *operation == hir::ArrFn::Map
                && is_async_owner_type(&l::ValueType::Data(expr.ty.clone()));
            if fixed_receiver
                || (static_operation && dynamic_receiver && (known_callback || counted_map))
            {
                return self.lower_static_array_callback(*operation, args, expr);
            }
        }
        if let hir::Callee::Standard(operation) = callee {
            let mut operands = Vec::new();
            for argument in args {
                operands.push(self.require_expr(argument)?);
            }
            let kind =
                self.host_completion_kind(l::HostCompletionTarget::Standard(*operation), expr)?;
            return self.emit(
                kind,
                operands,
                Some(l::ValueType::Data(expr.ty.clone())),
                true,
                convert_traps(
                    &expr.trap_sites_with_lookup(&self.lowering.lookup, self.lowering.reload),
                ),
                expr.pos.clone(),
            );
        }
        if matches!(
            callee,
            hir::Callee::Map(hir::MapFn::ForEach) | hir::Callee::Set(hir::SetFn::ForEach)
        ) {
            return self.lower_for_each(callee, args, expr);
        }
        if matches!(callee, hir::Callee::Set(hir::SetFn::New)) && !args.is_empty() {
            return self.lower_set_from_source(args, expr);
        }
        if matches!(callee, hir::Callee::Map(hir::MapFn::New)) && !args.is_empty() {
            let [source] = args else {
                return Err(self.error(&expr.pos, "Map copy needs one source"));
            };
            let source = self.require_expr(source)?;
            return self.emit(
                l::InstructionKind::MapFromSource,
                vec![source],
                Some(l::ValueType::Data(expr.ty.clone())),
                false,
                convert_traps(
                    &expr.trap_sites_with_lookup(&self.lowering.lookup, self.lowering.reload),
                ),
                expr.pos.clone(),
            );
        }
        if matches!(callee, hir::Callee::Ambient(hir::AmbientFn::Unreachable)) {
            let trap = convert_traps(
                &expr.trap_sites_with_lookup(&self.lowering.lookup, self.lowering.reload),
            )
            .into_iter()
            .find(|trap| trap.kind == l::TrapKind::Unreachable)
            .unwrap_or(l::Trap {
                kind: l::TrapKind::Unreachable,
                pos: expr.pos.clone(),
            });
            self.terminate(l::Terminator::Trap(trap), &expr.pos)?;
            return Ok(None);
        }

        let (declared_parameter_types, return_type) =
            self.declared_hir_call_signature(callee, args, expr)?;
        let (kind, mut operands, mut params, receiver_for_defaults) =
            self.resolve_call(callee, expr)?;
        if params.is_empty()
            && matches!(
                kind,
                l::CallTargetKind::Intrinsic(_) | l::CallTargetKind::BuiltinMethod(_)
            )
        {
            params = self
                .operation_call_params(&kind, &operands, args, return_type.as_ref())?
                .unwrap_or_else(|| {
                    args.iter()
                        .enumerate()
                        .map(|(index, argument)| CallParam {
                            name: format!("arg{index}"),
                            ty: argument.ty.clone(),
                            default: None,
                            default_can_raise: false,
                            pos: argument.pos.clone(),
                        })
                        .collect()
                });
        }
        let foreign = matches!(kind, l::CallTargetKind::Foreign(_));
        let explicit_offset = operands.len();
        if matches!(
            kind,
            l::CallTargetKind::BuiltinMethod(l::BuiltinMethod::GeneratorNext)
        ) || call_operand_order(&params, args, None)
            .any(|(operand, default_call)| self.can_change_or_raise(operand, default_call))
        {
            let stable_receiver =
                matches!(callee, hir::Callee::Method { recv, .. } if !self.input_needs_hold(recv));
            if !stable_receiver {
                for operand in &operands {
                    self.hold_input(operand, &expr.pos)?;
                }
            }
        }
        let default_closure = if callee.lambda_defaults().is_some_and(|d| {
            self.lowering
                .lambda_environments
                .get(&d.id)
                .is_some_and(|(_, _, captures)| !captures.is_empty())
        }) {
            match callee {
                hir::Callee::NamedLambda { .. } => operands.first().cloned(),
                hir::Callee::LambdaSelf { id, signature, .. } => self.emit(
                    l::InstructionKind::MakeClosure(self.lowering.lambda_environments[id].0),
                    operands.clone(),
                    Some(l::ValueType::Data(Type::Func(Box::new(signature.clone())))),
                    false,
                    Vec::new(),
                    expr.pos.clone(),
                )?,
                _ => None,
            }
        } else {
            None
        };
        let mut pending = self.lower_explicit_arguments(&params, args, foreign, None, &expr.pos)?;
        let guarded = callee
            .lambda_defaults()
            .is_some_and(|d| self.lowering.async_lambdas.contains(&d.id))
            && self.needs_async_defaults(&params, args.len());
        if guarded {
            self.begin_async_defaults(&expr.pos)?;
        }
        self.lower_argument_defaults(
            callee
                .lambda_defaults()
                .map(|defaults| defaults::DefaultOwner::Lambda(defaults.id))
                .or_else(|| defaults::DefaultOwner::from_target(&kind)),
            &params,
            args,
            defaults::DefaultEnvironment {
                receiver: receiver_for_defaults.as_ref(),
                closure: default_closure.as_ref(),
            },
            foreign,
            &mut pending,
            &expr.pos,
        )?;
        let explicit = self.finish_call_arguments(pending)?;
        let boundary = if guarded { self.handlers.pop() } else { None };
        operands.extend(explicit);
        if matches!(kind, l::CallTargetKind::Method(_)) {
            if let Some(PreparedBase::Place(place)) = receiver_for_defaults {
                operands[0] = self.materialize_address_inner(&place, &expr.pos, false)?;
            }
        }
        let table_signature = matches!(
            kind,
            l::CallTargetKind::Intrinsic(_) | l::CallTargetKind::BuiltinMethod(_)
        );
        let parameter_types = if foreign {
            operands
                .iter()
                .map(|operand| self.operand_type(operand, &expr.pos))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            declared_parameter_types
        };
        let target = l::CallTarget {
            empty_removal: match &expr.kind {
                hir::ExprKind::Call { empty_removal, .. } => *empty_removal,
                _ => hir::EmptyRemoval::Trap,
            },
            position: l::CallPosition::None,
            kind,
            parameter_types: if table_signature {
                Vec::new()
            } else {
                parameter_types
            },
            return_type: return_type.clone(),
        };
        let stored: Vec<StoredOperand> = if foreign {
            Vec::new()
        } else {
            params
                .iter()
                .enumerate()
                .filter(|(index, _)| match callee {
                    hir::Callee::Arr(hir::ArrFn::Unshift) => *index == 1,
                    hir::Callee::Arr(_) => false,
                    hir::Callee::Map(hir::MapFn::Set) => *index == 2,
                    hir::Callee::Map(_) => false,
                    _ => true,
                })
                .map(|(index, parameter)| StoredOperand {
                    index: explicit_offset + index,
                    ty: l::ValueType::Data(parameter.ty.clone()),
                    action: OwnerStoreAction::Acquire(hir::AsyncCopySite::CallArgument),
                    pos: args.get(index).map_or_else(
                        || call_positions::callee_position(&parameter.pos, &expr.pos).clone(),
                        |argument| argument.pos.clone(),
                    ),
                })
                .collect()
        };
        // Nullable boundary boxes are emitted while each argument is lowered;
        // keep their allocation sites on those instructions instead of also
        // attaching them to the eventual call.
        let mut sites = expr.trap_sites_with_lookup(&self.lowering.lookup, self.lowering.reload);
        for site in &mut sites {
            if let hir::TrapSite::DevOnlyLifetime {
                operand: hir::LifetimeOperand::Argument(index),
                ..
            }
            | hir::TrapSite::DevOnlyRelease {
                operand: hir::LifetimeOperand::Argument(index),
                ..
            } = site
            {
                *index += explicit_offset;
            }
        }
        let completion = matches!(callee, hir::Callee::Foreign(name) if self.lowering.lookup.has_completion(name));
        let mut call_traps: Vec<_> = convert_traps(&sites)
            .into_iter()
            .filter(|trap| {
                completion
                    || matches!(
                        callee,
                        hir::Callee::Regex(hir::RegexFn::Source | hir::RegexFn::Flags)
                    )
                    || trap.kind != l::TrapKind::Allocation
            })
            .collect();
        if foreign {
            for (index, parameter) in params.iter().enumerate() {
                if matches!(parameter.ty, Type::Array(_)) {
                    let pos = args.get(index).map_or(
                        call_positions::callee_position(&parameter.pos, &expr.pos),
                        |argument| &argument.pos,
                    );
                    let mut reads =
                        self.read_lifetime(&l::ValueType::Data(parameter.ty.clone()), pos);
                    for read in &mut reads {
                        read.kind = l::TrapKind::DevOnlyLifetime(index);
                    }
                    call_traps.extend(reads);
                }
            }
        }
        let mut temporaries = operands
            .iter()
            .enumerate()
            .filter_map(|(index, operand)| {
                let l::Operand::Value(value) = operand else {
                    return None;
                };
                if !self
                    .values
                    .get(value.0 as usize)
                    .is_some_and(|definition| definition.fresh_owner)
                    || self.moved_async_owners.contains(value)
                    || stored.iter().any(|store| store.index == index)
                {
                    return None;
                }
                let ty = self.values[value.0 as usize].ty.clone();
                is_async_owner_type(&ty).then(|| (operand.clone(), ty))
            })
            .collect::<Vec<_>>();
        // compiler.md §116 rule 4b and §121 rule 5: a fresh counted operand
        // that the call borrows has a holder on the raise edge of the call.
        // The hold binding takes its count, and the exit of the call scope
        // releases it on each path.
        if call_traps
            .iter()
            .any(|trap| matches!(trap.kind, l::TrapKind::Raise(_)))
        {
            for (value, _) in std::mem::take(&mut temporaries) {
                self.hold_input(&value, &expr.pos)?;
            }
        }
        let instruction_kind = if let l::CallTargetKind::Foreign(id) = target.kind {
            if completion {
                self.host_completion_kind(l::HostCompletionTarget::Foreign(id), expr)?
            } else {
                l::InstructionKind::Call(target)
            }
        } else {
            l::InstructionKind::Call(target)
        };
        let mut result = self.emit_store_instruction(
            instruction_kind,
            operands,
            stored,
            (return_type, true),
            call_traps,
            expr.pos.clone(),
        )?;
        if result_used && !temporaries.is_empty() {
            if let Some(l::Operand::Value(value)) = &result {
                let definition = self.values[value.0 as usize].clone();
                if is_async_owner_type(&definition.ty) && !definition.fresh_owner {
                    let kind = if matches!(definition.ty, l::ValueType::Data(Type::AsyncHandle(_)))
                    {
                        l::InstructionKind::AsyncHandleRetain
                    } else {
                        l::InstructionKind::AsyncHandleArrayRetain
                    };
                    result = self.emit(
                        kind,
                        vec![l::Operand::Value(*value)],
                        Some(definition.ty.clone()),
                        false,
                        self.read_lifetime(&definition.ty, &expr.pos),
                        expr.pos.clone(),
                    )?;
                }
            }
        }
        for (value, ty) in temporaries {
            self.discard_owner(hir::AsyncCopySite::DiscardedResult, value, &ty, &expr.pos)?;
        }
        if let Some(value) = result {
            result = Some(self.finish_async_defaults(boundary, value, expr)?);
        }
        Ok(result)
    }

    fn operation_call_params(
        &self,
        kind: &l::CallTargetKind,
        prefix: &[l::Operand],
        arguments: &[hir::Expr],
        return_type: Option<&l::ValueType>,
    ) -> Result<Option<Vec<CallParam>>, LowerError> {
        let target = match kind {
            l::CallTargetKind::Intrinsic(intrinsic) => {
                l::CallSignatureTarget::Intrinsic(intrinsic.clone())
            }
            l::CallTargetKind::BuiltinMethod(method) => {
                l::CallSignatureTarget::BuiltinMethod(*method)
            }
            _ => return Ok(None),
        };
        let prefix_types = prefix
            .iter()
            .map(|operand| {
                self.operand_type(
                    operand,
                    arguments
                        .first()
                        .map_or(&self.function.pos, |argument| &argument.pos),
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        let signature = self
            .lowering
            .hir
            .operation_signatures
            .iter()
            .filter_map(lower_operation_signature)
            .find(|signature| {
                signature.target == target
                    && signature.return_type.as_ref() == return_type
                    && signature.parameter_types.len() == prefix.len() + arguments.len()
                    && signature.parameter_types[..prefix.len()] == prefix_types
                    && signature.parameter_types[prefix.len()..]
                        .iter()
                        .zip(arguments)
                        .all(|(expected, argument)| match expected {
                            l::ValueType::Data(expected) => {
                                expected == &argument.ty
                                    || matches!(expected, Type::Nullable(inner, _)
                                        if argument.ty == Type::Null || inner.as_ref() == &argument.ty)
                                    || self.is_value_box_narrowing(expected, &argument.ty)
                                    || self.embedded_header_extension(expected, argument).is_some()
                            }
                            l::ValueType::Address(_) | l::ValueType::Iterator(_) => false,
                        })
            });
        Ok(signature.map(|signature| {
            signature.parameter_types[prefix.len()..]
                .iter()
                .zip(arguments)
                .enumerate()
                .map(|(index, (parameter, argument))| CallParam {
                    name: format!("arg{index}"),
                    ty: match parameter {
                        l::ValueType::Data(ty) => ty.clone(),
                        l::ValueType::Address(_) | l::ValueType::Iterator(_) => argument.ty.clone(),
                    },
                    default: None,
                    default_can_raise: false,
                    pos: argument.pos.clone(),
                })
                .collect()
        }))
    }

    fn declared_hir_call_signature(
        &self,
        callee: &hir::Callee,
        args: &[hir::Expr],
        expr: &hir::Expr,
    ) -> Result<(Vec<l::ValueType>, Option<l::ValueType>), LowerError> {
        let data_result = |ty: &Type| (*ty != Type::Void).then(|| l::ValueType::Data(ty.clone()));
        let data_params = |params: &[hir::Param]| {
            params
                .iter()
                .map(|parameter| l::ValueType::Data(parameter.ty.clone()))
                .collect::<Vec<_>>()
        };
        let foreign_params = |params: &[hir::Param]| data_params(params);
        match callee {
            hir::Callee::Standard(_) => {
                Err(self.error(&expr.pos, "standard operation bypassed completion lowering"))
            }
            hir::Callee::Func(name) => {
                let function = self.lowering.lookup.function(name).ok_or_else(|| {
                    self.error(
                        &expr.pos,
                        format!("missing body for `{}`", name.source_name()),
                    )
                })?;
                Ok((data_params(&function.params), data_result(&function.ret)))
            }
            hir::Callee::Foreign(name) => {
                let function = self.lowering.lookup.foreign(name).ok_or_else(|| {
                    self.error(&expr.pos, format!("missing foreign declaration `{name}`"))
                })?;
                Ok((foreign_params(&function.params), data_result(&function.ret)))
            }
            hir::Callee::LambdaSelf { signature, .. } => {
                let mut parameters = self
                    .parameters
                    .iter()
                    .filter(|parameter| parameter.kind != l::ParameterKind::Explicit)
                    .map(|parameter| self.values[parameter.value.0 as usize].ty.clone())
                    .collect::<Vec<_>>();
                parameters.extend(signature.params.iter().cloned().map(l::ValueType::Data));
                Ok((parameters, data_result(&signature.ret)))
            }
            hir::Callee::Value(value) | hir::Callee::NamedLambda { value, .. } => {
                let Type::Func(signature) = &value.ty else {
                    return Err(self.error(&value.pos, "indirect callee is not function-typed"));
                };
                let mut parameters = vec![l::ValueType::Data(value.ty.clone())];
                parameters.extend(signature.params.iter().cloned().map(l::ValueType::Data));
                Ok((parameters, data_result(&signature.ret)))
            }
            hir::Callee::Method { recv, name } => {
                if let Type::Class(class_id) = recv.ty {
                    let class =
                        self.lowering.hir.classes.get(class_id.0).ok_or_else(|| {
                            self.error(&recv.pos, "method receiver class is missing")
                        })?;
                    let method = self
                        .lowering
                        .lookup
                        .method(&recv.ty, name)
                        .ok_or_else(|| self.error(&expr.pos, "method body is missing"))?;
                    let receiver = if class.is_value {
                        l::ValueType::Address(l::AddressType {
                            pointee: Type::Class(class_id),
                            array_base: None,
                        })
                    } else {
                        l::ValueType::Data(Type::Class(class_id))
                    };
                    let mut parameters = vec![receiver];
                    parameters.extend(data_params(&method.params));
                    return Ok((parameters, data_result(&method.ret)));
                }
                let mut parameters = vec![l::ValueType::Data(recv.ty.clone())];
                parameters.extend(
                    args.iter()
                        .map(|argument| l::ValueType::Data(argument.ty.clone())),
                );
                Ok((parameters, data_result(&expr.ty)))
            }
            _ => Ok((
                args.iter()
                    .map(|argument| l::ValueType::Data(argument.ty.clone()))
                    .collect(),
                data_result(&expr.ty),
            )),
        }
    }

    fn resolve_call(
        &mut self,
        callee: &hir::Callee,
        expr: &hir::Expr,
    ) -> Result<CallResolution, LowerError> {
        match callee {
            hir::Callee::Standard(_) => {
                Err(self.error(&expr.pos, "standard operation bypassed completion lowering"))
            }
            hir::Callee::Func(name) => {
                let record = self
                    .lowering
                    .free_functions
                    .get(name)
                    .cloned()
                    .ok_or_else(|| {
                        self.error(
                            &expr.pos,
                            format!("unknown function `{}`", name.source_name()),
                        )
                    })?;
                let function = self
                    .lowering
                    .lookup
                    .function(name)
                    .cloned()
                    .ok_or_else(|| {
                        self.error(
                            &expr.pos,
                            format!("missing body for `{}`", name.source_name()),
                        )
                    })?;
                Ok((
                    l::CallTargetKind::Function(record.id),
                    Vec::new(),
                    function
                        .params
                        .iter()
                        .map(CallParam::from)
                        .collect::<Vec<_>>(),
                    None,
                ))
            }
            hir::Callee::Foreign(name) => {
                let id = self
                    .lowering
                    .foreign_functions
                    .get(name)
                    .copied()
                    .ok_or_else(|| self.error(&expr.pos, format!("unknown foreign `{name}`")))?;
                let params = self
                    .lowering
                    .lookup
                    .foreign(name)
                    .map(|function| function.params.iter().map(CallParam::from).collect())
                    .ok_or_else(|| {
                        self.error(&expr.pos, format!("missing foreign declaration `{name}`"))
                    })?;
                Ok((l::CallTargetKind::Foreign(id), Vec::new(), params, None))
            }
            hir::Callee::LambdaSelf { id, .. } => {
                if self.kind != l::FunctionKind::Lambda
                    || (self.function.lambda_id != Some(*id)
                        && !self.lowering.group_functions.contains_key(&self.id))
                {
                    return Err(self.error(&expr.pos, "group call is outside a member"));
                }
                let target = self
                    .lowering
                    .lambda_environments
                    .get(id)
                    .map(|(id, _, _)| *id)
                    .ok_or_else(|| self.error(&expr.pos, "group member code is missing"))?;
                let environment = self
                    .parameters
                    .iter()
                    .filter(|parameter| {
                        matches!(
                            parameter.kind,
                            l::ParameterKind::Capture | l::ParameterKind::OwnedEnvironment
                        )
                    })
                    .map(|parameter| l::Operand::Value(parameter.value))
                    .collect();
                Ok((
                    l::CallTargetKind::LambdaSelf(target),
                    environment,
                    self.lambda_default_params(*id, &expr.pos)?
                        .iter()
                        .map(CallParam::from)
                        .collect(),
                    None,
                ))
            }
            hir::Callee::Value(value) | hir::Callee::NamedLambda { value, .. } => {
                let callee_value = self.require_expr(value)?;
                let Type::Func(signature) = &value.ty else {
                    return Err(self.error(&value.pos, "indirect callee is not function-typed"));
                };
                let params = if let Some(defaults) = callee.lambda_defaults() {
                    self.lambda_default_params(defaults.id, &expr.pos)?
                        .iter()
                        .map(CallParam::from)
                        .collect()
                } else {
                    signature
                        .params
                        .iter()
                        .enumerate()
                        .map(|(index, ty)| CallParam {
                            name: format!("arg{index}"),
                            ty: ty.clone(),
                            default: None,
                            default_can_raise: false,
                            pos: value.pos.clone(),
                        })
                        .collect()
                };
                Ok((
                    l::CallTargetKind::Indirect,
                    vec![callee_value],
                    params,
                    None,
                ))
            }
            hir::Callee::Method { recv, name } => {
                self.resolve_method_call(callee, recv, name, expr)
            }
            hir::Callee::Ambient(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::Ambient,
                intrinsic_index(&hir::AmbientFn::ALL, value),
                None,
                None,
            )),
            hir::Callee::ContextBytes { function, ty } => Ok(intrinsic_resolution(
                l::IntrinsicFamily::ContextBytes,
                intrinsic_index(&hir::ContextBytesFn::ALL, function),
                Some(ty.clone()),
                None,
            )),
            hir::Callee::Math(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::Math,
                intrinsic_index(&hir::MathFn::ALL, value),
                None,
                None,
            )),
            hir::Callee::Num(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::Number,
                intrinsic_index(&hir::NumFn::ALL, value),
                None,
                None,
            )),
            hir::Callee::Date(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::Date,
                intrinsic_index(&hir::DateFn::ALL, value),
                None,
                None,
            )),
            hir::Callee::Text(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::Text,
                intrinsic_index(&hir::TextFn::ALL, value),
                None,
                None,
            )),
            hir::Callee::Json(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::Json,
                intrinsic_index(&hir::JsonFn::ALL, value),
                None,
                None,
            )),
            hir::Callee::Str(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::String,
                intrinsic_index(&hir::StrFn::ALL, value),
                None,
                None,
            )),
            hir::Callee::Regex(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::Regex,
                intrinsic_index(&hir::RegexFn::ALL, value),
                None,
                None,
            )),
            hir::Callee::Arr(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::Array,
                intrinsic_index(&hir::ArrFn::ALL, value),
                None,
                None,
            )),
            hir::Callee::Map(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::Map,
                intrinsic_index(&hir::MapFn::ALL, value),
                None,
                None,
            )),
            hir::Callee::Set(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::Set,
                intrinsic_index(&hir::SetFn::ALL, value),
                None,
                None,
            )),
            hir::Callee::Worker(value) => Ok(intrinsic_resolution(
                l::IntrinsicFamily::Worker,
                intrinsic_index(&hir::WorkerFn::ALL, &value.intrinsic_identity()),
                None,
                match value {
                    hir::WorkerFn::Spawn(index) => Some(*index as u32),
                    _ => None,
                },
            )),
        }
    }

    fn resolve_method_call(
        &mut self,
        callee: &hir::Callee,
        recv: &hir::Expr,
        name: &hir::Symbol,
        expr: &hir::Expr,
    ) -> Result<CallResolution, LowerError> {
        if let Type::Class(class_id) = recv.ty {
            let class = self
                .lowering
                .hir
                .classes
                .get(class_id.0)
                .ok_or_else(|| self.error(&recv.pos, "method receiver class is missing"))?;
            let record = self
                .lowering
                .methods
                .get(&(class_id.0, name.clone()))
                .cloned()
                .ok_or_else(|| {
                    self.error(
                        &expr.pos,
                        format!(
                            "class `{}` has no resolved method `{}`",
                            class.name,
                            name.source_name()
                        ),
                    )
                })?;
            let method = self
                .lowering
                .lookup
                .method(&recv.ty, name)
                .ok_or_else(|| self.error(&expr.pos, "method body is missing"))?;
            let (receiver, prepared) = if class.is_value {
                if is_place_expr(recv) {
                    let place = self.prepare_place(recv)?;
                    let placeholder = self.materialize_address(&place, &recv.pos)?;
                    (placeholder, Some(PreparedBase::Place(Box::new(place))))
                } else {
                    let value = self.require_expr(recv)?;
                    let address = match self.operand_type(&value, &recv.pos)? {
                        l::ValueType::Address(_) => value,
                        l::ValueType::Data(Type::Class(id)) if id == class_id => self
                            .emit(
                                l::InstructionKind::AddressOfValue,
                                vec![value],
                                Some(l::ValueType::Address(l::AddressType {
                                    pointee: Type::Class(class_id),
                                    array_base: None,
                                })),
                                false,
                                Vec::new(),
                                recv.pos.clone(),
                            )?
                            .expect("temporary value-class address"),
                        other => {
                            return Err(self.error(
                                &recv.pos,
                                format!("value-class receiver has invalid LIR type {other:?}"),
                            ));
                        }
                    };
                    (address.clone(), Some(PreparedBase::Value(address)))
                }
            } else {
                let value = self.require_expr(recv)?;
                (value.clone(), Some(PreparedBase::Value(value)))
            };
            return Ok((
                l::CallTargetKind::Method(record.method.expect("method id")),
                vec![receiver],
                method.params.iter().map(CallParam::from).collect(),
                prepared,
            ));
        }
        let Some((hir::OperationSignatureTarget::BuiltinMethod(method), _)) =
            hir::operation_signature_target(callee)
        else {
            return Err(self.error(
                &expr.pos,
                format!(
                    "unrepresented built-in method `{}` on `{}`",
                    name.source_name(),
                    recv.ty
                ),
            ));
        };
        Ok((
            l::CallTargetKind::BuiltinMethod(lower_builtin_method(method)),
            vec![self.require_expr(recv)?],
            Vec::new(),
            None,
        ))
    }

    /// Lowers the explicit arguments left to right (compiler.md §57.1
    /// step 1). Every absent argument is trailing, so the parameters
    /// this step leaves out are the ones a default supplies.
    pub(super) fn lower_explicit_arguments(
        &mut self,
        params: &[CallParam],
        args: &[hir::Expr],
        foreign: bool,
        class: Option<&hir::ClassDef>,
        call_pos: &Pos,
    ) -> Result<PendingArguments, LowerError> {
        let mut pending = PendingArguments {
            values: Vec::with_capacity(params.len()),
            groups: vec![Vec::new(); params.len()],
            delayed_array_snapshots: Vec::new(),
        };
        for (index, parameter) in params.iter().enumerate() {
            let Some(argument) = args.get(index) else {
                break;
            };
            let value = if foreign {
                self.lower_foreign_argument_value(&parameter.ty, argument)?
            } else {
                self.lower_argument_value(&parameter.ty, argument)?
            };
            let later_can_change_or_raise = call_operand_order(params, args, class)
                .skip(index + 1)
                .any(|(operand, default_call)| self.can_change_or_raise(operand, default_call));
            if later_can_change_or_raise && self.input_needs_hold(argument) {
                self.hold_input(&value, &argument.pos)?;
            }
            self.record_argument(
                index,
                parameter,
                Some(argument),
                value,
                foreign,
                &mut pending,
                call_pos,
            )?;
        }
        if args.len() > params.len() {
            return Err(self.error(
                &args[params.len()].pos,
                format!(
                    "call has {} checked arguments but target has {} parameters",
                    args.len(),
                    params.len()
                ),
            ));
        }
        Ok(pending)
    }

    /// Lowers the default of every absent argument left to right, with
    /// `this` bound to `receiver` (compiler.md §57.1 step 4). A default
    /// reads the parameters before it, so the substitutions carry the
    /// values that are already lowered.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_argument_defaults(
        &mut self,
        owner: Option<defaults::DefaultOwner>,
        params: &[CallParam],
        args: &[hir::Expr],
        environment: defaults::DefaultEnvironment<'_>,
        foreign: bool,
        pending: &mut PendingArguments,
        call_pos: &Pos,
    ) -> Result<(), LowerError> {
        for (index, parameter) in params.iter().enumerate().skip(args.len()) {
            let default = parameter.default.as_ref().ok_or_else(|| {
                self.error(
                    call_positions::callee_position(&parameter.pos, call_pos),
                    format!("missing argument `{}` with no default", parameter.name),
                )
            })?;
            let owner = owner.ok_or_else(|| {
                self.error(&default.pos, "parameter default has no function identity")
            })?;
            let value =
                self.lower_default_function(owner, params, index, default, environment, pending)?;
            if call_operand_order(&params[index + 1..], &[], None)
                .any(|(operand, default_call)| self.can_change_or_raise(operand, default_call))
            {
                self.hold_input(
                    &value,
                    call_positions::callee_position(&parameter.pos, call_pos),
                )?;
            }
            self.record_argument(index, parameter, None, value, foreign, pending, call_pos)?;
        }
        Ok(())
    }

    /// Coerces one lowered argument to its parameter type and keeps it
    /// at its parameter position.
    #[allow(clippy::too_many_arguments)]
    fn record_argument(
        &mut self,
        index: usize,
        parameter: &CallParam,
        argument: Option<&hir::Expr>,
        value: l::Operand,
        foreign: bool,
        pending: &mut PendingArguments,
        call_pos: &Pos,
    ) -> Result<(), LowerError> {
        let pos = call_positions::callee_position(&parameter.pos, call_pos);
        let actual = self.operand_type(&value, pos)?;
        let expected = l::ValueType::Data(parameter.ty.clone());
        let value = if actual == expected
            || foreign && self.foreign_boundary_pointer_representation(&parameter.ty, &actual)
        {
            value
        } else {
            self.coerce_operand(value, expected, pos)?
        };
        pending.values.push(value.clone());
        if foreign {
            if let Type::Array(element) = &parameter.ty {
                let pos = argument.map_or_else(
                    || call_positions::callee_position(&parameter.pos, call_pos).clone(),
                    |argument| argument.pos.clone(),
                );
                pending
                    .delayed_array_snapshots
                    .push((index, value, (**element).clone(), pos));
                return Ok(());
            }
        }
        pending.groups[index] = vec![value];
        Ok(())
    }

    /// Keeps the managed arguments that the call converts (compiler.md §323 rule 3).
    pub(super) fn finish_call_arguments(
        &mut self,
        mut pending: PendingArguments,
    ) -> Result<Vec<l::Operand>, LowerError> {
        // compiler.md §323 rule 3: the call owns the data/count derivation.
        for (index, value, _, _) in std::mem::take(&mut pending.delayed_array_snapshots) {
            pending.groups[index] = vec![value];
        }
        Ok(pending.groups.into_iter().flatten().collect())
    }
}
