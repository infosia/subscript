//! Block graph walk, instruction dispatch, assignment, and trap bookkeeping.

use super::*;

impl<'e, 'm, 'f> Body<'e, 'm, 'f> {
    pub(super) fn emit_graph(&mut self, out: &mut String) -> Result<(), String> {
        for root in self.graph_roots.clone() {
            self.emit_dominator_subtree(out, root)?;
        }
        Ok(())
    }

    fn emit_dominator_subtree(
        &mut self,
        out: &mut String,
        block_id: l::BlockId,
    ) -> Result<(), String> {
        let block = self
            .function
            .blocks
            .get(block_id.0 as usize)
            .filter(|block| block.id == block_id)
            .ok_or_else(|| internal(format!("block {} is missing", block_id.0)))?
            .clone();
        let _ = writeln!(out, "b{}:\n    ;\n    {{", block.id.0);
        #[cfg(test)]
        let _ = writeln!(out, "    // root-point {} 0", block.id.0);
        let entry_clears = self.root_storage.clear_at_block_entry[block.id.0 as usize].clone();
        self.emit_root_clears(out, &entry_clears)?;
        for value in self.block_value_declarations[block.id.0 as usize].clone() {
            if self.delayed_declarations.contains_key(&self.value(value)) {
                continue;
            }
            let _ = writeln!(
                out,
                "    {} v{} = {};",
                self.emitter.value_ctype(self.value_type(value)?)?,
                value.0,
                self.emitter.zero(self.value_type(value)?)?
            );
        }
        for (instruction_index, instruction) in block.instructions.iter().enumerate() {
            #[cfg(test)]
            let _ = writeln!(
                out,
                "    // root-point {} {}",
                block.id.0,
                instruction_index + 1
            );
            self.emit_raise_site(out, instruction).map_err(|error| {
                internal(format!(
                    "function {} block {} instruction {:?}: {error}",
                    self.function.id.0, block.id.0, instruction.kind
                ))
            })?;
            let mut clears = self.root_storage.clear_after_instruction[block.id.0 as usize]
                [instruction_index]
                .clone();
            if let Some(result) = instruction
                .result
                .filter(|result| self.dead_forward_iterator_results.contains(result))
            {
                if let Some(slot) = self.root_storage.value_slots[result.0 as usize] {
                    // The result has no use, so C emits no assignment. Remove
                    // the clear for that omitted root assignment too.
                    clears.retain(|candidate| *candidate != slot);
                }
            }
            self.emit_root_clears(out, &clears)?;
        }
        #[cfg(test)]
        let _ = writeln!(
            out,
            "    // root-point {} {}",
            block.id.0,
            block.instructions.len() + 1
        );
        self.emit_terminator(out, &block)?;
        for child in self.dominator_children[block.id.0 as usize].clone() {
            self.emit_dominator_subtree(out, child)?;
        }
        out.push_str("    }\n");
        Ok(())
    }

    pub(super) fn consume_lifetime_sites(&mut self, traps: &[l::Trap]) -> Vec<l::Trap> {
        traps
            .iter()
            .filter_map(|trap| match trap.kind {
                l::TrapKind::DevOnlyLifetime(_) | l::TrapKind::DevOnlyRelease(_) => {
                    self.consume(trap);
                    None
                }
                _ => Some(trap.clone()),
            })
            .collect()
    }

    pub(super) fn emit_instruction(
        &mut self,
        out: &mut String,
        instruction: &l::Instruction,
    ) -> Result<(), String> {
        let mut remaining;
        let instruction = if instruction.traps.iter().any(|trap| {
            matches!(
                trap.kind,
                l::TrapKind::DevOnlyLifetime(_) | l::TrapKind::DevOnlyRelease(_)
            )
        }) {
            remaining = instruction.clone();
            remaining.traps = self.consume_lifetime_sites(&instruction.traps);
            &remaining
        } else {
            instruction
        };
        let operands = instruction
            .operands
            .iter()
            .map(|operand| self.operand(operand))
            .collect::<Result<Vec<_>, _>>()?;
        let operand_types = instruction
            .operands
            .iter()
            .map(|operand| self.operand_type(operand))
            .collect::<Result<Vec<_>, _>>()?;
        let result = instruction.result.map(|id| self.value(id));
        match &instruction.kind {
            l::InstructionKind::Throw => self.emit_throw(out, instruction, &operands),
            l::InstructionKind::CatchEntry => self.emit_catch_entry(out, result),
            l::InstructionKind::FinalizerEnter(_) | l::InstructionKind::GeneratorFinalizer(_) => {
                Ok(())
            }
            l::InstructionKind::GeneratorIsClosing => {
                self.assign(out, result, "(coroutine_out == NULL)")
            }
            l::InstructionKind::GeneratorClose => {
                let l::ValueType::Data(Type::Generator(ty)) = &operand_types[0] else {
                    return Err(internal("generator close type is missing"));
                };
                let temporary = self.fresh();
                let destination = if **ty == Type::Void {
                    "NULL".into()
                } else {
                    let _ = writeln!(
                        out,
                        "    {} {temporary} = {};",
                        self.emitter.ctype(ty)?,
                        self.emitter.zero(&l::ValueType::Data((**ty).clone()))?
                    );
                    format!("&{temporary}")
                };
                let offset = subscript_runtime::generator_layout::CLOSE_OUTPUT_OFFSET;
                let _ = writeln!(
                    out,
                    "    if (((SubCoroutinePrefix*)({0}))->state > 0) {{",
                    operands[0]
                );
                let _ = writeln!(
                    out,
                    "    *(void**)((unsigned char*)({0}) + {offset}) = {destination};",
                    operands[0]
                );
                let done = self.fresh();
                let _ = writeln!(
                    out,
                    "    uint8_t {done} = ((SubCoroutinePrefix*)({0}))->resume(ctx, {0}, NULL);",
                    operands[0]
                );
                let _ = writeln!(
                    out,
                    "    *(void**)((unsigned char*)({0}) + {offset}) = NULL;",
                    operands[0]
                );
                if matches!(&**ty, Type::Generator(_)) {
                    let pos = self.emitter.pos_id(&instruction.pos);
                    let _ = writeln!(out, "    if (!{done}) {{");
                    self.emit_frame_count(
                        out,
                        &temporary,
                        subscript_runtime::generator_layout::HOLDERS_OFFSET,
                        Some((pos, &[])),
                    )?;
                    out.push_str("    }\n");
                } else if ty.counted_type().is_some() {
                    let bytes = crate::counted::description(&self.emitter.layouts, ty)?;
                    let words = bytes
                        .chunks_exact(8)
                        .map(|word| {
                            let mut bytes = [0; 8];
                            bytes.copy_from_slice(word);
                            format!("{}ULL", u64::from_ne_bytes(bytes))
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    let pos = self.emitter.pos_id(&instruction.pos);
                    let call = self.emitter.runtime_call(
                        "void",
                        "subscript_rt_counted_value",
                        &[
                            "void*".into(),
                            "const void*".into(),
                            "const void*".into(),
                            "uint32_t".into(),
                            "uint32_t".into(),
                        ],
                        &[
                            "ctx".into(),
                            destination,
                            format!("(const uint64_t[]){{{words}}}"),
                            "1u".into(),
                            pos.to_string(),
                        ],
                    );
                    let _ = writeln!(out, "    if (!{done}) {{ {call}; }}");
                } else {
                    let _ = writeln!(out, "    (void){done};");
                }
                let _ = writeln!(out, "    }} else if (((SubCoroutinePrefix*)({0}))->state == 0) ((SubCoroutinePrefix*)({0}))->state = -1;", operands[0]);
                self.emit_pending_check(out);
                Ok(())
            }
            l::InstructionKind::ExceptionMessage | l::InstructionKind::ExceptionPosition => {
                let (ret, name) =
                    if matches!(instruction.kind, l::InstructionKind::ExceptionMessage) {
                        ("void*", "subscript_rt_exception_message")
                    } else {
                        ("uint32_t", "subscript_rt_exception_position")
                    };
                let call = self
                    .emitter
                    .runtime_call(ret, name, &["void*".into()], &["ctx".into()]);
                self.assign(out, result, &call)
            }
            l::InstructionKind::ExceptionRestore => {
                let mut args = vec!["ctx".into()];
                args.extend(operands);
                let call = self.emitter.runtime_call(
                    "void",
                    "subscript_rt_exception_restore",
                    &[
                        "void*".into(),
                        "void*".into(),
                        "void*".into(),
                        "uint32_t".into(),
                    ],
                    &args,
                );
                let _ = writeln!(out, "    {call};");
                self.emit_pending_check(out);
                Ok(())
            }
            l::InstructionKind::ExceptionPark => self.emit_exception_park(out),
            l::InstructionKind::ExceptionResume => self.emit_exception_resume(out),
            l::InstructionKind::CollectionPoll => {
                self.emit_collection_poll(out);
                Ok(())
            }
            // compiler.md §116.2 rule 3: the resume made the exception of
            // an exception completion pending; the raise site checks it.
            l::InstructionKind::AwaitRaise => {
                self.consumed_traps.extend(
                    instruction
                        .traps
                        .iter()
                        .filter(|trap| trap.kind == l::TrapKind::Call)
                        .cloned(),
                );
                self.emit_pending_check(out);
                Ok(())
            }
            l::InstructionKind::Copy => {
                if let Some(id) = instruction.result {
                    if self.is_function_value(id)? {
                        return self.assign_function_value(out, id, &operands[0]);
                    }
                }
                self.assign(out, result, &operands[0])
            }
            l::InstructionKind::AliasString(alias) => {
                let trap = self.take_pending_trap(&instruction.traps, l::TrapKind::Allocation)?;
                let call =
                    self.format_value(l::FormatKind::StringAlias(*alias), &operands[0], &trap)?;
                self.assign(out, result, &call)?;
                self.emit_pending_check(out);
                Ok(())
            }
            l::InstructionKind::StringLiteral(text) => {
                let trap = self.take_pending_trap(&instruction.traps, l::TrapKind::Allocation)?;
                let pos = self.emitter.pos_id(&trap.pos);
                let data = self.emitter.language_string_pointer(text.as_bytes());
                let call = self.emitter.runtime_call(
                    "void*",
                    "subscript_rt_str_lit",
                    &[
                        "void*".into(),
                        "const unsigned char*".into(),
                        "uint64_t".into(),
                        "uint32_t".into(),
                    ],
                    &[
                        "ctx".into(),
                        data,
                        format!("{}ull", text.len()),
                        format!("{pos}u"),
                    ],
                );
                self.assign(out, result, &call)?;
                self.emit_pending_check(out);
                Ok(())
            }
            l::InstructionKind::Zero => {
                let id = instruction
                    .result
                    .ok_or_else(|| internal("Zero has no result"))?;
                let zero = self.emitter.zero(self.value_type(id)?)?;
                self.assign(out, result, &zero)
            }
            l::InstructionKind::LoadLocal(local) => {
                let source = self.convert_local(*local, &self.local(*local), false)?;
                self.assign(out, result, &source)
            }
            l::InstructionKind::StoreLocal(local) => {
                let source = self.convert_local(*local, &operands[0], true)?;
                let local = self.local(*local);
                if local == source {
                    Ok(())
                } else {
                    self.assign(out, Some(local.clone()), &source)?;
                    self.emit_store_barrier(out, instruction, &local, &operand_types)
                }
            }
            l::InstructionKind::AddressOfLocal(local) => {
                self.verify_local_address(*local, instruction.result)?;
                if instruction
                    .result
                    .is_some_and(|result| self.folded_addresses.contains(&result))
                {
                    Ok(())
                } else {
                    self.assign(out, result, &format!("&{}", self.local(*local)))
                }
            }
            l::InstructionKind::LoadGlobal(global) => self.assign(
                out,
                result,
                &format!("subscript_globals(ctx)->g{}", global.0),
            ),
            l::InstructionKind::StoreGlobal(global) => self.assign(
                out,
                Some(format!("subscript_globals(ctx)->g{}", global.0)),
                &operands[0],
            ),
            l::InstructionKind::AddressOfGlobal(global) => self.assign(
                out,
                result,
                &format!("&subscript_globals(ctx)->g{}", global.0),
            ),
            l::InstructionKind::FunctionRef(function) => self.assign(
                out,
                result,
                &format!("(SubFn){{ (void*)&sub_w{}, NULL }}", function.0),
            ),
            l::InstructionKind::Unary(operator) => {
                let expression = match operator {
                    l::UnaryOp::Neg => format!("(-({}))", operands[0]),
                    l::UnaryOp::Not => format!("(!({}))", operands[0]),
                    l::UnaryOp::BitNot => format!("(~({}))", operands[0]),
                };
                self.assign(out, result, &expression)
            }
            l::InstructionKind::Binary(operator) => {
                self.emit_binary(out, instruction, *operator, &operands, &operand_types)
            }
            l::InstructionKind::Cast
            | l::InstructionKind::Coerce
            | l::InstructionKind::StringOperand
            | l::InstructionKind::NarrowNonNull(_) => {
                self.emit_conversion(out, instruction, &operands[0], &operand_types[0])
            }
            l::InstructionKind::AllocateClass(class) => {
                self.emit_allocate_class(out, instruction, *class, result)
            }
            l::InstructionKind::BoxValue { payload }
            | l::InstructionKind::BoxEmbeddedHeader { payload } => {
                self.emit_box_boundary_value(out, instruction, *payload, &operands[0], result)
            }
            l::InstructionKind::AddressOfValue => {
                let id = instruction
                    .result
                    .ok_or_else(|| internal("AddressOfValue has no result"))?;
                if self.coroutine && self.stable_values.contains(&id) {
                    let _ = writeln!(out, "    frame->stable_v{} = {};", id.0, operands[0]);
                    let slot = format!("frame->stable_v{}", id.0);
                    self.emit_store_barrier(out, instruction, &slot, &operand_types)?;
                    self.assign(out, result, &format!("&frame->stable_v{}", id.0))
                } else {
                    let temporary = self.fresh();
                    let pointee = match self.value_type(id)? {
                        l::ValueType::Address(address) => &address.pointee,
                        _ => return Err(internal("AddressOfValue result is not an address")),
                    };
                    let _ = writeln!(
                        out,
                        "    {} {temporary} = {};",
                        self.emitter.ctype(pointee)?,
                        operands[0]
                    );
                    self.assign(out, result, &format!("&{temporary}"))
                }
            }
            l::InstructionKind::AddressOfField(field) => {
                self.emit_field_address(out, instruction, *field, &operands, &operand_types, result)
            }
            l::InstructionKind::AddressOfIndex { checked } => self.emit_index_address(
                out,
                instruction,
                *checked,
                &operands,
                &operand_types,
                result,
            ),
            l::InstructionKind::LoadAddress => {
                let expression = match instruction.operands.first() {
                    Some(l::Operand::Value(address)) if self.folded_addresses.contains(address) => {
                        let expression = self.folded_address_expression(*address)?;
                        if let Some(l::Instruction {
                            kind: l::InstructionKind::AddressOfLocal(local),
                            ..
                        }) = self.address_definitions.get(address)
                        {
                            self.convert_local(*local, &expression, false)?
                        } else {
                            expression
                        }
                    }
                    _ => format!("*({})", operands[0]),
                };
                self.assign(out, result, &expression)
            }
            l::InstructionKind::StoreAddress => {
                let destination = match instruction.operands.first() {
                    Some(l::Operand::Value(address)) if self.folded_addresses.contains(address) => {
                        self.folded_address_expression(*address)?
                    }
                    _ => format!("*({})", operands[0]),
                };
                let mut source = operands[1].clone();
                if let Some(l::Operand::Value(address)) = instruction.operands.first() {
                    if self.folded_addresses.contains(address) {
                        if let Some(l::Instruction {
                            kind: l::InstructionKind::AddressOfLocal(local),
                            ..
                        }) = self.address_definitions.get(address)
                        {
                            source = self.convert_local(*local, &source, true)?;
                        }
                    }
                }
                self.assign(out, Some(destination.clone()), &source)?;
                self.emit_store_barrier(out, instruction, &destination, &operand_types)
            }
            l::InstructionKind::LoadField(field) => {
                self.emit_load_field(out, instruction, *field, &operands, &operand_types, result)
            }
            l::InstructionKind::Length => {
                self.emit_length(out, &operands[0], &operand_types[0], result)
            }
            l::InstructionKind::ArrayLiteral => {
                self.emit_array_literal(out, instruction, &operands, result)
            }
            l::InstructionKind::ArrayWithCapacity => {
                self.emit_array_with_capacity(out, instruction, &operands, result)
            }
            l::InstructionKind::ArraySpreadLiteral(spreads) => {
                self.emit_spread_array(out, instruction, spreads, &operands, &operand_types, result)
            }
            l::InstructionKind::MapFromSource => {
                let source = operands
                    .first()
                    .ok_or_else(|| internal("Map copy source is missing"))?;
                let position = self.emitter.pos_id(&instruction.pos);
                let call = self.emitter.runtime_call(
                    "void*",
                    "subscript_rt_map_from_assoc",
                    &["void*".into(), "void*".into(), "uint32_t".into()],
                    &["ctx".into(), source.clone(), format!("{position}u")],
                );
                self.assign(out, result, &call)?;
                self.consume_runtime_traps(out, &instruction.traps, true, true)
            }
            l::InstructionKind::SetFromSource(spread) => self.emit_set_from_source(
                out,
                instruction,
                *spread,
                &operands,
                &operand_types,
                result,
            ),
            l::InstructionKind::Template(parts) => {
                self.emit_template(out, instruction, parts, &operands, result)
            }
            l::InstructionKind::MakeClosure(function) => {
                self.emit_closure(out, instruction, *function, &operands, result)
            }
            l::InstructionKind::Call(target) => {
                self.emit_call(out, instruction, target, &operands, &operand_types, result)?;
                if self.block_store(instruction)
                    == crate::lir::block_store::BlockStore::ThroughAddresses
                {
                    self.emit_address_operand_barriers(
                        out,
                        instruction,
                        &operands,
                        &operand_types,
                    )?;
                }
                Ok(())
            }
            l::InstructionKind::TaskGroup(operation) => {
                let position = self.emitter.pos_id(&instruction.pos);
                let args = vec![
                    "ctx".into(),
                    format!("{}u", *operation as u32),
                    operands.first().cloned().unwrap_or_else(|| "NULL".into()),
                    operands.get(1).cloned().unwrap_or_else(|| "NULL".into()),
                    format!("{position}u"),
                ];
                let call = self.emitter.runtime_call(
                    "void*",
                    "subscript_rt_task_group",
                    &[
                        "void*".into(),
                        "uint32_t".into(),
                        "void*".into(),
                        "void*".into(),
                        "uint32_t".into(),
                    ],
                    &args,
                );
                if result.is_some() {
                    self.assign(out, result, &call)?;
                } else {
                    let _ = writeln!(out, "    (void){call};");
                }
                self.consume_runtime_traps(out, &instruction.traps, true, true)
            }
            l::InstructionKind::AsyncAll => {
                let Some(l::ValueType::Data(Type::Array(input))) = operand_types.first() else {
                    return Err(internal("aggregate input type is missing"));
                };
                let Type::AsyncHandle(element) = &**input else {
                    return Err(internal("aggregate element type is missing"));
                };
                let size = if **element == Type::Void {
                    "0u".to_string()
                } else {
                    format!("sizeof({})", self.emitter.ctype(element)?)
                };
                let result_size = if **element == Type::Void {
                    "0u".to_string()
                } else {
                    format!("sizeof({})", self.emitter.completion_ctype(element)?)
                };
                let position = self.emitter.pos_id(&instruction.pos);
                // compiler.md §344 rule 4: the entry states the handle fact
                // of the result element type.
                let entry = if crate::layout::holds_no_handle(&self.emitter.layouts, element) {
                    "subscript_rt_async_all_no_handle"
                } else {
                    "subscript_rt_async_all"
                };
                let call = self.emitter.runtime_call(
                    "void*",
                    entry,
                    &[
                        "void*".into(),
                        "const void*".into(),
                        "uint64_t".into(),
                        "uint64_t".into(),
                        "uint32_t".into(),
                    ],
                    &[
                        "ctx".into(),
                        operands[0].clone(),
                        result_size,
                        size,
                        format!("{position}u"),
                    ],
                );
                self.assign(out, result, &call)?;
                self.consume_runtime_traps(out, &instruction.traps, true, true)
            }
            l::InstructionKind::AsyncRace => {
                // compiler.md §350: the completion size of `T`, as
                // `Promise.all` passes it for the same `T`.
                let Some(l::ValueType::Data(Type::Array(input))) = operand_types.first() else {
                    return Err(internal("race input type is missing"));
                };
                let Type::AsyncHandle(element) = &**input else {
                    return Err(internal("race element type is missing"));
                };
                let result_size = if **element == Type::Void {
                    "0u".to_string()
                } else {
                    format!("sizeof({})", self.emitter.completion_ctype(element)?)
                };
                let position = self.emitter.pos_id(&instruction.pos);
                let call = self.emitter.runtime_call(
                    "void*",
                    "subscript_rt_async_race",
                    &[
                        "void*".into(),
                        "const void*".into(),
                        "uint64_t".into(),
                        "uint32_t".into(),
                    ],
                    &[
                        "ctx".into(),
                        operands[0].clone(),
                        result_size,
                        format!("{position}u"),
                    ],
                );
                self.assign(out, result, &call)?;
                // Rule 7: an empty array traps at the call.
                self.consume_runtime_traps(out, &instruction.traps, true, true)
            }
            l::InstructionKind::HostCompletion {
                target,
                result_size,
                result_kind,
                error_metadata,
            } => {
                let endpoint = self.fresh();
                let metadata = self.fresh();
                let error = self
                    .emitter
                    .module
                    .classes
                    .iter()
                    .find(|c| c.source_name == "Error")
                    .ok_or_else(|| internal("host completion Error class is missing"))?;
                let error_type = self.emitter.class_name(error.id);
                let offset = |name: &str| -> Result<String, String> {
                    let field = error
                        .fields
                        .iter()
                        .find(|f| f.source_name == name)
                        .ok_or_else(|| internal("host completion Error field is missing"))?;
                    Ok(format!("offsetof({error_type}, d{})", field.id.0))
                };
                let words = format!(
                    "sizeof({error_type}), UINT64_C({}), {}, {}, {}, UINT64_C({})",
                    error_metadata[1],
                    offset(subscript_compiler::hir::ERROR_KIND_FIELD)?,
                    offset("name")?,
                    offset("message")?,
                    error_metadata[5]
                );
                let _ = writeln!(out, "    subscript_rt_completion {endpoint};\n    const uint64_t {metadata}[6] = {{ {words} }};");
                let position = self.emitter.pos_id(&instruction.pos);
                let call = self.emitter.runtime_call(
                    "void*",
                    "subscript_rt_async_host_operation",
                    &[
                        "void*".into(),
                        "uint64_t".into(),
                        "uint32_t".into(),
                        "uint32_t".into(),
                        "const uint64_t*".into(),
                        "subscript_rt_completion*".into(),
                    ],
                    &[
                        "ctx".into(),
                        format!("UINT64_C({result_size})"),
                        format!("{}u", *result_kind),
                        format!("{position}u"),
                        metadata,
                        format!("&{endpoint}"),
                    ],
                );
                self.assign(out, result, &call)?;
                self.emit_pending_check(out);
                match target {
                    l::HostCompletionTarget::Foreign(function) => self.emit_foreign_call(
                        out,
                        instruction,
                        *function,
                        &operands,
                        &operand_types,
                        (None, Some(endpoint)),
                    ),
                    l::HostCompletionTarget::Standard(operation) => {
                        let path = operands
                            .first()
                            .ok_or_else(|| internal("standard file operation has no path"))?;
                        let data = operands.get(1).cloned().unwrap_or_else(|| "NULL".into());
                        let call = self.emitter.runtime_call(
                            "void",
                            "subscript_rt_file_operation",
                            &[
                                "void*".into(),
                                "uint32_t".into(),
                                "const uint8_t*".into(),
                                "const uint8_t*".into(),
                                "const subscript_rt_completion*".into(),
                            ],
                            &[
                                "ctx".into(),
                                format!("{}u", *operation as u32),
                                format!("(const uint8_t*)({path})"),
                                format!("(const uint8_t*)({data})"),
                                format!("&{endpoint}"),
                            ],
                        );
                        let _ = writeln!(out, "    {call};");
                        self.consume_runtime_traps(out, &instruction.traps, true, true)
                    }
                    other => Err(internal(format!(
                        "host completion target {other:?} is invalid"
                    ))),
                }
            }
            l::InstructionKind::AsyncHandleCreate(target) => {
                let function = match target.kind {
                    l::CallTargetKind::Function(function) => function,
                    l::CallTargetKind::Method(method) => self.emitter.method_function(method)?,
                    ref other => {
                        return Err(internal(format!("held async target {other:?} is invalid")))
                    }
                };
                let separator = if operands.is_empty() { "" } else { ", " };
                let handle = result
                    .clone()
                    .ok_or_else(|| internal("async handle creation has no result"))?;
                self.assign(
                    out,
                    result,
                    &format!("sub_f{}(ctx{separator}{})", function.0, operands.join(", ")),
                )?;
                self.consume_runtime_traps(out, &instruction.traps, true, true)?;
                let (output, size) = if let Some(ty) = &target.return_type {
                    let value = self.fresh();
                    let _ = writeln!(
                        out,
                        "    {} {value} = {};",
                        self.emitter.completion_ctype(data_type(ty)?)?,
                        self.emitter.zero(ty)?
                    );
                    (format!("&{value}"), format!("sizeof({value})"))
                } else {
                    ("NULL".into(), "0u".into())
                };
                let done = self.fresh();
                let create_pos = self.emitter.pos_id(&instruction.pos);
                let start = self.emitter.runtime_call(
                    "uint8_t",
                    "subscript_rt_async_start",
                    &[
                        "void*".into(),
                        "void*".into(),
                        "void*".into(),
                        "uint32_t".into(),
                    ],
                    &[
                        "ctx".into(),
                        handle.clone(),
                        output.clone(),
                        format!("{create_pos}u"),
                    ],
                );
                let _ = writeln!(out, "    uint8_t {done} = {start};");
                self.emit_pending_check(out);
                let complete = self.emitter.runtime_call(
                    "void",
                    "subscript_rt_async_complete",
                    &[
                        "void*".into(),
                        "void*".into(),
                        "const void*".into(),
                        "uint64_t".into(),
                    ],
                    &["ctx".into(), handle, output, size],
                );
                let _ = writeln!(out, "    if ({done}) {complete};");
                Ok(())
            }
            l::InstructionKind::AsyncHandleRetain => {
                self.emit_frame_count(out, &operands[0], 4, None)?;
                self.assign(out, result, &operands[0])
            }
            l::InstructionKind::AsyncHandleRelease => {
                let pos = self.emitter.pos_id(&instruction.pos);
                self.emit_frame_count(out, &operands[0], 4, Some((pos, &instruction.traps)))
            }
            l::InstructionKind::AsyncHandleArrayRetain
            | l::InstructionKind::AsyncHandleArrayRelease => {
                if matches!(operand_types[0], l::ValueType::Iterator(_)) {
                    if instruction.kind == l::InstructionKind::AsyncHandleArrayRelease {
                        let call = self.emitter.runtime_call(
                            "void",
                            "subscript_rt_assoc_iter_end",
                            &["void*".into(), "void*".into()],
                            &["ctx".into(), format!("({}).subject", operands[0])],
                        );
                        let _ = writeln!(out, "    {call};");
                        self.consume_runtime_traps(out, &instruction.traps, true, false)?;
                    }
                    return self.assign(out, result, &operands[0]);
                }
                let ty = match &operand_types[0] {
                    l::ValueType::Data(ty) => ty,
                    _ => return Err(internal("counted owner has no data type")),
                };
                let release = matches!(
                    instruction.kind,
                    l::InstructionKind::AsyncHandleArrayRelease
                );
                if matches!(ty, Type::Generator(_)) {
                    let pos = self.emitter.pos_id(&instruction.pos);
                    self.emit_frame_count(
                        out,
                        &operands[0],
                        subscript_runtime::generator_layout::HOLDERS_OFFSET,
                        release.then_some((pos, instruction.traps.as_slice())),
                    )?;
                    return self.assign(out, result, &operands[0]);
                }
                if matches!(ty, Type::Array(_)) && !release
                    || matches!(ty, Type::Array(element) if matches!(&**element, Type::AsyncHandle(_)))
                {
                    let mut types = vec!["void*".into(), "const void*".into()];
                    let mut arguments = vec!["ctx".into(), operands[0].clone()];
                    let symbol = if release {
                        types.push("uint32_t".into());
                        arguments.push(format!("{}u", self.emitter.pos_id(&instruction.pos)));
                        "subscript_rt_async_release_array"
                    } else {
                        "subscript_rt_async_retain_array"
                    };
                    let call = self
                        .emitter
                        .runtime_call("void", symbol, &types, &arguments);
                    let _ = writeln!(out, "    {call};");
                    if release {
                        self.consume_runtime_traps(out, &instruction.traps, true, false)?;
                    }
                    return self.assign(out, result, &operands[0]);
                }
                let bytes = crate::counted::description(&self.emitter.layouts, ty)?;
                let description = bytes
                    .chunks_exact(8)
                    .map(|word| {
                        let mut bytes = [0u8; 8];
                        bytes.copy_from_slice(word);
                        format!("{}ULL", u64::from_ne_bytes(bytes))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let pos = self.emitter.pos_id(&instruction.pos);
                let call = self.emitter.runtime_call(
                    "void",
                    "subscript_rt_counted_value",
                    &[
                        "void*".into(),
                        "const void*".into(),
                        "const void*".into(),
                        "uint32_t".into(),
                        "uint32_t".into(),
                    ],
                    &[
                        "ctx".into(),
                        format!("&({})", operands[0]),
                        format!("(const uint64_t[]){{{description}}}"),
                        format!("{}u", u32::from(release)),
                        format!("{pos}u"),
                    ],
                );
                let _ = writeln!(out, "    {call};");
                if release {
                    self.consume_runtime_traps(out, &instruction.traps, true, false)?;
                }
                self.assign(out, result, &operands[0])
            }
            l::InstructionKind::IteratorCreate { kind, bound } => {
                let iterator_type = instruction
                    .result
                    .ok_or_else(|| internal("IteratorCreate has no result"))
                    .and_then(|result| self.value_type(result))?
                    .clone();
                let l::ValueType::Iterator(iterator_type) = iterator_type else {
                    return Err(internal("IteratorCreate result is not an iterator"));
                };
                self.emit_iterator_create(
                    out,
                    instruction,
                    *kind,
                    *bound,
                    &iterator_type,
                    &operands[0],
                    result,
                )
            }
            l::InstructionKind::IteratorBound => {
                self.emit_iterator_bound(out, instruction, &operands[0], &operand_types[0], result)
            }
            l::InstructionKind::IteratorHasNext => {
                self.emit_iterator_has_next(out, instruction, &operands, &operand_types, result)
            }
            l::InstructionKind::IteratorValue => {
                self.emit_iterator_value(out, instruction, &operands, &operand_types, result)
            }
            l::InstructionKind::IteratorAdvance => {
                self.emit_iterator_advance(out, instruction, &operands, &operand_types, result)
            }
        }
    }

    pub(super) fn assign(
        &mut self,
        out: &mut String,
        destination: Option<String>,
        value: &str,
    ) -> Result<(), String> {
        let Some(destination) = destination else {
            return Ok(());
        };
        if let Some(delayed) = self.delayed_declarations.remove(&destination) {
            let ctype = self.emitter.value_ctype(self.value_type(delayed)?)?;
            let _ = writeln!(out, "    {ctype} {destination} = {value};");
            return Ok(());
        }
        let _ = writeln!(out, "    {destination} = {value};");
        Ok(())
    }

    pub(super) fn operand(&mut self, operand: &l::Operand) -> Result<String, String> {
        match operand {
            l::Operand::Value(value) => Ok(self.value(*value)),
            l::Operand::Constant(constant) => self.constant(constant),
        }
    }

    pub(super) fn operand_type(&self, operand: &l::Operand) -> Result<l::ValueType, String> {
        operand_type(self.function, operand)
    }

    pub(super) fn constant(&mut self, constant: &l::Constant) -> Result<String, String> {
        Ok(match &constant.kind {
            l::ConstantKind::Integer(value) => int_literal(*value, &constant.ty),
            l::ConstantKind::FloatBits(bits) => match constant.ty {
                Type::F16 => self.emitter.runtime_call(
                    "uint16_t",
                    "subscript_rt_f16_from_f64",
                    &["double".into()],
                    &[float_literal(f64::from_bits(*bits), &Type::F64)],
                ),
                Type::F32 => float_literal(f64::from(f32::from_bits(*bits as u32)), &constant.ty),
                Type::F64 => float_literal(f64::from_bits(*bits), &constant.ty),
                ref other => return Err(internal(format!("float bits have type {other:?}"))),
            },
            l::ConstantKind::Boolean(value) => i32::from(*value).to_string(),
            l::ConstantKind::Null if constant.ty.function_type().is_some() => "(SubFn){0}".into(),
            l::ConstantKind::Null => "NULL".into(),
        })
    }

    pub(super) fn take_pending_trap(
        &mut self,
        traps: &[l::Trap],
        kind: l::TrapKind,
    ) -> Result<l::Trap, String> {
        let trap = traps
            .iter()
            .find(|trap| trap.kind == kind)
            .cloned()
            .ok_or_else(|| internal(format!("operation has no {kind:?} trap")))?;
        self.consumed_traps.push(trap.clone());
        Ok(trap)
    }

    pub(super) fn consume(&mut self, trap: &l::Trap) {
        self.consumed_traps.push(trap.clone());
    }

    /// Emits a collection poll (`compiler.md` §342 rule 9): one read of the
    /// pending flag and one branch. The unlikely path calls the runtime and
    /// tests the trap word, because a collection in a debug build can set an
    /// `Internal` trap. The path where the flag is clear has no trap test.
    fn emit_collection_poll(&mut self, out: &mut String) {
        let call = self.emitter.runtime_call(
            "void",
            "subscript_rt_collect_poll",
            &["void*".into()],
            &["ctx".into()],
        );
        let _ = writeln!(
            out,
            "    if (SUBSCRIPT_UNLIKELY(*((const uint8_t*)ctx + {}u) != 0u)) {{",
            subscript_runtime::Context::collection_pending_offset()
        );
        let _ = writeln!(out, "        {call};");
        self.emit_pending_check(out);
        out.push_str("    }\n");
    }

    /// Loads the word and leaves on a nonzero state. At a raise site with
    /// a handler, the cold path takes the handler edge for a pending
    /// exception; the success path is the same one load and compare
    /// (compiler.md §115.6 rule 4).
    pub(super) fn emit_pending_check(&self, out: &mut String) {
        self.pending_checks.set(self.pending_checks.get() + 1);
        match self.raise_target {
            None => out.push_str("    if (*(const uint32_t*)ctx != 0u) goto unwind;\n"),
            Some(handler) => {
                let _ = writeln!(
                    out,
                    "    if (*(const uint32_t*)ctx != 0u) {{ if (*(const uint32_t*)ctx == {}u) goto b{}; goto unwind; }}",
                    subscript_runtime::exception::STATE_EXCEPTION,
                    handler.0
                );
            }
        }
    }

    pub(super) fn emit_pop(&mut self, out: &mut String) {
        if self.shadow_frame {
            let call = self.emitter.runtime_call(
                "void",
                "subscript_rt_shadow_pop",
                &["void*".into()],
                &["ctx".into()],
            );
            let _ = writeln!(out, "    {call};");
        }
    }

    pub(super) fn emit_unwind(&mut self, out: &mut String) -> Result<(), String> {
        out.push_str("unwind:\n    ;\n");
        self.emit_pop(out);
        if self.coroutine {
            self.emit_finished_frame_clear(out);
            // compiler.md §116.2 rule 2: an exception that leaves an `async`
            // body completes its handle. A generator body is an exception
            // boundary (§115.4 item 3). The unwind exit is cold, so the
            // success path gains nothing.
            let settle = if self.function.is_async {
                self.emitter.runtime_call(
                    "void",
                    "subscript_rt_async_complete_exception",
                    &["void*".into(), "void*".into()],
                    &["ctx".into(), "frame".into()],
                )
            } else {
                self.emitter.runtime_call(
                    "void",
                    "subscript_rt_exception_settle",
                    &["void*".into()],
                    &["ctx".into()],
                )
            };
            let _ = writeln!(out, "    {settle};");
            out.push_str("    return 1;\ncoroutine_done:\n    ;\n    return 1;\n");
        } else if self.function.return_type == Type::Void {
            out.push_str("    return;\n");
        } else {
            let zero = self
                .emitter
                .zero(&l::ValueType::Data(self.function.return_type.clone()))?;
            let _ = writeln!(out, "    return {zero};");
        }
        Ok(())
    }
}
