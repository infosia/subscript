//! Builtin methods and the runtime, date, and simple intrinsics.

use super::*;

impl<'e, 'm, 'f> Body<'e, 'm, 'f> {
    pub(super) fn emit_builtin_method(
        &mut self,
        out: &mut String,
        instruction: &l::Instruction,
        target: &l::CallTarget,
        method: l::BuiltinMethod,
        operands: &[String],
        operand_types: &[l::ValueType],
        result: Option<String>,
    ) -> Result<(), String> {
        match method {
            l::BuiltinMethod::ArrayAppend => {
                if matches!(
                    &operand_types[1],
                    l::ValueType::Data(Type::Set(_) | Type::Str)
                ) {
                    let walker = if matches!(&operand_types[1], l::ValueType::Data(Type::Str)) {
                        "subscript_rt_array_spread_string"
                    } else {
                        "subscript_rt_array_spread_assoc"
                    };
                    let pos = self.position_operand(&instruction.pos)?;
                    let call = self.emitter.runtime_call(
                        "void",
                        walker,
                        &[
                            "void*".into(),
                            "void*".into(),
                            "void*".into(),
                            "uint32_t".into(),
                        ],
                        &["ctx".into(), operands[0].clone(), operands[1].clone(), pos],
                    );
                    writeln!(out, "    {call};").map_err(|error| error.to_string())?;
                    let length = self.emitter.runtime_call(
                        "int32_t",
                        "subscript_rt_array_len",
                        &["void*".into(), "void*".into()],
                        &["ctx".into(), operands[0].clone()],
                    );
                    self.assign(out, result, &length)?;
                    return self.consume_runtime_traps(out, &instruction.traps, true, true);
                }
                if instruction
                    .count_action
                    .as_ref()
                    .and_then(l::CountAction::release_type)
                    .is_some()
                {
                    self.emit_counted_array_operation(
                        out,
                        &operands[1],
                        0,
                        "NULL",
                        "0",
                        "0",
                        "0",
                        instruction,
                    )?;
                }
                if let l::ValueType::Data(Type::FixedArray(_, count)) = &operand_types[1] {
                    let pos = self.position_operand(&instruction.pos)?;
                    let call = self.emitter.runtime_call(
                        "int32_t",
                        "subscript_rt_array_append_fixed",
                        &[
                            "void*".into(),
                            "void*".into(),
                            "const void*".into(),
                            "uint64_t".into(),
                            "uint32_t".into(),
                            "uint32_t".into(),
                        ],
                        &[
                            "ctx".into(),
                            operands[0].clone(),
                            format!("&({})", operands[1]),
                            format!("{count}ull"),
                            operands[2].clone(),
                            pos,
                        ],
                    );
                    self.assign(out, result, &call)?;
                    return self.consume_runtime_traps(out, &instruction.traps, true, true);
                }
                let pos = self.position_operand(&instruction.pos)?;
                let call = self.emitter.runtime_call(
                    "int32_t",
                    "subscript_rt_array_append",
                    &[
                        "void*".into(),
                        "void*".into(),
                        "void*".into(),
                        "uint32_t".into(),
                        "uint32_t".into(),
                    ],
                    &[
                        "ctx".into(),
                        operands[0].clone(),
                        operands[1].clone(),
                        operands[2].clone(),
                        pos,
                    ],
                );
                self.assign(out, result, &call)?;
                self.consume_runtime_traps(out, &instruction.traps, true, true)
            }
            l::BuiltinMethod::ArrayPush | l::BuiltinMethod::ArrayPushReserved => {
                let l::ValueType::Data(Type::Array(element)) = &operand_types[0] else {
                    return Err(internal("array push receiver is not an array"));
                };
                let header = self.fresh();
                let element_type = self.emitter.ctype(element)?;
                let _ = writeln!(
                    out,
                    "    SsArrayHeader* {header} = (SsArrayHeader*)({});",
                    operands[0]
                );
                if method == l::BuiltinMethod::ArrayPushReserved {
                    // The capacity exists before the loop, and the loop
                    // cannot exceed it (compiler.md §342 rule 10b).
                    let _ = writeln!(
                        out,
                        "    (({element_type}*){header}->data)[{header}->len] = {};",
                        operands[1]
                    );
                    let slot = format!("(({element_type}*){header}->data)[{header}->len]");
                    self.emit_store_barrier(out, instruction, &slot, operand_types)?;
                    let _ = writeln!(out, "    {header}->len += 1u;");
                    return self.assign(out, result, &format!("(int32_t)({header}->len)"));
                }
                let _ = writeln!(out, "    if ({header}->len < {header}->cap) {{");
                let _ = writeln!(
                    out,
                    "        (({element_type}*){header}->data)[{header}->len] = {};",
                    operands[1]
                );
                let slot = format!("(({element_type}*){header}->data)[{header}->len]");
                self.emit_store_barrier(out, instruction, &slot, operand_types)?;
                let _ = writeln!(out, "        {header}->len += 1u;\n    }} else {{");
                let pointer = self.materialize(out, &operands[1], element)?;
                let pos = self.position_operand(&instruction.pos)?;
                let call = self.emitter.runtime_call(
                    "int32_t",
                    "subscript_rt_array_push",
                    &[
                        "void*".into(),
                        "void*".into(),
                        "const void*".into(),
                        "uint32_t".into(),
                    ],
                    &["ctx".into(), operands[0].clone(), pointer, pos.clone()],
                );
                let _ = writeln!(out, "        (void){call};");
                self.consume_runtime_traps(out, &instruction.traps, true, true)?;
                out.push_str("    }\n");
                self.assign(out, result, &format!("(int32_t)({header}->len)"))
            }
            l::BuiltinMethod::ArrayStoreKept => {
                // compiler.md §359 rule 7: the store goes to the count of
                // the loop, with no growth and no write of the length.
                let l::ValueType::Data(Type::Array(element)) = &operand_types[0] else {
                    return Err(internal("kept store receiver is not an array"));
                };
                let header = self.fresh();
                let element_type = self.emitter.ctype(element)?;
                let _ = writeln!(
                    out,
                    "    SsArrayHeader* {header} = (SsArrayHeader*)({});",
                    operands[0]
                );
                let slot = format!("(({element_type}*){header}->data)[{}]", operands[1]);
                let _ = writeln!(out, "    {slot} = {};", operands[2]);
                self.emit_store_barrier(out, instruction, &slot, operand_types)
            }
            l::BuiltinMethod::ArrayTruncateKept => {
                // compiler.md §359 rule 8: the count becomes the length, and
                // the bytes from it to the former length are zero. The zero
                // step runs only if the filter removed an element: an array
                // with no buffer has length 0, so `memset` never reads a
                // null `data`.
                let header = self.fresh();
                let length = self.fresh();
                let _ = writeln!(
                    out,
                    "    SsArrayHeader* {header} = (SsArrayHeader*)({});",
                    operands[0]
                );
                let _ = writeln!(out, "    uint64_t {length} = (uint64_t)({});", operands[1]);
                let _ = writeln!(
                    out,
                    "    if ({length} != {header}->len) memset({header}->data + {length} * {header}->elem_size, 0, (size_t)(({header}->len - {length}) * {header}->elem_size));"
                );
                let _ = writeln!(out, "    {header}->len = {length};");
                Ok(())
            }
            l::BuiltinMethod::ArrayClear => {
                self.emit_counted_array_operation(
                    out,
                    &operands[0],
                    3,
                    "NULL",
                    "0",
                    "0",
                    "0",
                    instruction,
                )?;
                self.consume_runtime_traps(out, &instruction.traps, true, true)
            }
            l::BuiltinMethod::ArrayPop => {
                let l::ValueType::Data(Type::Array(_)) = &operand_types[0] else {
                    return Err(internal("array pop receiver is not an array"));
                };
                let destination = result.ok_or_else(|| internal("array pop has no result"))?;
                let pos = self.position_operand(&instruction.pos)?;
                // compiler.md §196.1: the zeroed destination is the absent value.
                let symbol = if target.empty_removal
                    == subscript_compiler::hir::EmptyRemoval::Absent
                {
                    let _ = writeln!(out, "    memset(&{destination}, 0, sizeof {destination});");
                    "subscript_rt_array_pop_or_absent"
                } else {
                    "subscript_rt_array_pop"
                };
                let call = self.emitter.runtime_call(
                    "void",
                    symbol,
                    &[
                        "void*".into(),
                        "void*".into(),
                        "void*".into(),
                        "uint32_t".into(),
                    ],
                    &[
                        "ctx".into(),
                        operands[0].clone(),
                        format!("&{destination}"),
                        pos.clone(),
                    ],
                );
                let _ = writeln!(out, "    {call};");
                self.consume_runtime_traps(out, &instruction.traps, true, true)
            }
            l::BuiltinMethod::StringSlice => self.emit_simple_runtime_intrinsic(
                out,
                instruction,
                target,
                "subscript_rt_str_slice",
                operands,
                operand_types,
                true,
                result,
            ),
            l::BuiltinMethod::GeneratorNext => {
                let destination = result.ok_or_else(|| internal("Generator.next has no result"))?;
                let l::ValueType::Data(Type::IterResult(value)) = target
                    .return_type
                    .as_ref()
                    .ok_or_else(|| internal("Generator.next has no result type"))?
                else {
                    return Err(internal("Generator.next result is not IterResult"));
                };
                let _ = writeln!(
                    out,
                    "    {destination} = ({}){{0}};",
                    self.emitter
                        .value_ctype(target.return_type.as_ref().unwrap())?
                );
                let output = if **value == Type::Void {
                    format!("&{destination}.done")
                } else {
                    format!("&{destination}.value")
                };
                let _ = writeln!(out, "    {destination}.done = ((SubCoroutinePrefix*)({}))->resume(ctx, {}, {output});", operands[0], operands[0]);
                self.consume_runtime_traps(out, &instruction.traps, true, true)
            }
        }
    }

    pub(super) fn consume_runtime_traps(
        &mut self,
        out: &mut String,
        traps: &[l::Trap],
        pending: bool,
        accepts_dev_traps: bool,
    ) -> Result<(), String> {
        let mut check = false;
        for trap in traps {
            match trap.kind {
                l::TrapKind::DevReloadOnlyStaleCoroutine if accepts_dev_traps => {
                    self.consume(trap);
                }
                l::TrapKind::Allocation | l::TrapKind::Call => {
                    self.consume(trap);
                    check = true;
                }
                ref other => return Err(internal(format!("runtime call carries trap {other:?}"))),
            }
        }
        if pending && check {
            self.emit_pending_check(out);
        }
        Ok(())
    }

    pub(super) fn emit_intrinsic(
        &mut self,
        out: &mut String,
        instruction: &l::Instruction,
        target: &l::CallTarget,
        intrinsic: &l::Intrinsic,
        operands: &[String],
        operand_types: &[l::ValueType],
        result: Option<String>,
    ) -> Result<(), String> {
        let operation = self.emitter.operation(intrinsic)?;
        let name = operation.semantic_name.clone();
        let runtime_symbol = operation.runtime_symbol().map(str::to_owned);
        match intrinsic.family {
            l::IntrinsicFamily::Ambient => {
                match name.as_str() {
                    "Print" => self.emit_simple_runtime_intrinsic(
                        out,
                        instruction,
                        target,
                        "subscript_rt_print",
                        operands,
                        operand_types,
                        false,
                        result,
                    ),
                    "Collect" => self.emit_simple_runtime_intrinsic(
                        out,
                        instruction,
                        target,
                        "subscript_rt_collect_at",
                        operands,
                        operand_types,
                        true,
                        result,
                    ),
                    "UnsafeDelete"
                        if matches!(
                            operand_types.first(),
                            Some(l::ValueType::Data(Type::Func(_)))
                        ) =>
                    {
                        let value = &operands[0];
                        let _ = writeln!(out, "    if (({value}).env != NULL && !sub_borrowed_environment({value})) {{");
                        self.emit_simple_runtime_intrinsic(
                            out,
                            instruction,
                            target,
                            "subscript_rt_delete",
                            &[format!("({value}).env")],
                            &[l::ValueType::Data(Type::Object)],
                            true,
                            result,
                        )?;
                        out.push_str("    }\n");
                        Ok(())
                    }
                    "UnsafeDelete" => self.emit_simple_runtime_intrinsic(
                        out,
                        instruction,
                        target,
                        "subscript_rt_delete",
                        operands,
                        operand_types,
                        true,
                        result,
                    ),
                    "Unreachable" => {
                        let trap = instruction
                            .traps
                            .iter()
                            .find(|trap| trap.kind == l::TrapKind::Unreachable)
                            .ok_or_else(|| internal("Unreachable has no trap"))?
                            .clone();
                        self.consume(&trap);
                        let pos = self.position_operand(&trap.pos)?;
                        let call = self.emitter.runtime_call(
                            "void",
                            "subscript_rt_trap",
                            &["void*".into(), "uint32_t".into(), "uint32_t".into()],
                            &[
                                "ctx".into(),
                                format!("{}u", TrapKind::UnreachableReached as u32),
                                pos.clone(),
                            ],
                        );
                        let _ = writeln!(out, "    {call};\n    goto unwind;");
                        Ok(())
                    }
                    other => Err(internal(format!("unknown Ambient intrinsic {other}"))),
                }
            }
            l::IntrinsicFamily::Math => {
                let symbol = runtime_symbol
                    .as_deref()
                    .ok_or_else(|| internal(format!("Math.{name} has no runtime symbol")))?;
                self.emit_simple_runtime_intrinsic(
                    out,
                    instruction,
                    target,
                    symbol,
                    operands,
                    operand_types,
                    false,
                    result,
                )
            }
            l::IntrinsicFamily::Number => {
                let symbol = runtime_symbol
                    .as_deref()
                    .ok_or_else(|| internal(format!("Number.{name} has no runtime symbol")))?;
                let position = !matches!(
                    name.as_str(),
                    "IsNaN" | "IsFinite" | "IsInteger" | "IsSafeInteger"
                );
                self.emit_simple_runtime_intrinsic(
                    out,
                    instruction,
                    target,
                    symbol,
                    operands,
                    operand_types,
                    position,
                    result,
                )
            }
            l::IntrinsicFamily::Date => self.emit_date_intrinsic(
                out,
                instruction,
                target,
                &name,
                operands,
                operand_types,
                result,
            ),
            l::IntrinsicFamily::Json | l::IntrinsicFamily::Text => {
                let symbol = runtime_symbol
                    .as_deref()
                    .ok_or_else(|| internal(format!("JSON.{name} has no runtime symbol")))?;
                self.emit_simple_runtime_intrinsic(
                    out,
                    instruction,
                    target,
                    symbol,
                    operands,
                    operand_types,
                    true,
                    result,
                )
            }
            l::IntrinsicFamily::String => {
                let symbol = runtime_symbol
                    .as_deref()
                    .ok_or_else(|| internal(format!("String.{name} has no runtime symbol")))?;
                // The runtime signature carries a position exactly when
                // the operation can trap (`StrFn::takes_pos_id`).
                let position = subscript_compiler::hir::StrFn::ALL
                    .get(usize::from(intrinsic.operation))
                    .is_some_and(|operation| operation.takes_pos_id());
                self.emit_simple_runtime_intrinsic(
                    out,
                    instruction,
                    target,
                    symbol,
                    operands,
                    operand_types,
                    position,
                    result,
                )
            }
            l::IntrinsicFamily::Regex => {
                let symbol = runtime_symbol
                    .as_deref()
                    .ok_or_else(|| internal(format!("Regex.{name} has no runtime symbol")))?;
                self.emit_simple_runtime_intrinsic(
                    out,
                    instruction,
                    target,
                    symbol,
                    operands,
                    operand_types,
                    true,
                    result,
                )
            }
            l::IntrinsicFamily::Array => self.emit_array_intrinsic(
                out,
                instruction,
                target,
                &name,
                operands,
                operand_types,
                result,
            ),
            l::IntrinsicFamily::Map => self.emit_map_intrinsic(
                out,
                instruction,
                target,
                &name,
                operands,
                operand_types,
                result,
            ),
            l::IntrinsicFamily::Set => self.emit_set_intrinsic(
                out,
                instruction,
                target,
                &name,
                runtime_symbol.as_deref(),
                operands,
                operand_types,
                result,
            ),
            l::IntrinsicFamily::ContextBytes => self.emit_context_bytes(
                out,
                instruction,
                target,
                intrinsic,
                &name,
                operands,
                operand_types,
                result,
            ),
            l::IntrinsicFamily::Worker => self.emit_worker_intrinsic(
                out,
                instruction,
                target,
                intrinsic,
                &name,
                runtime_symbol.as_deref(),
                operands,
                operand_types,
                result,
            ),
        }
    }

    pub(super) fn emit_simple_runtime_intrinsic(
        &mut self,
        out: &mut String,
        instruction: &l::Instruction,
        target: &l::CallTarget,
        symbol: &str,
        operands: &[String],
        operand_types: &[l::ValueType],
        position: bool,
        result: Option<String>,
    ) -> Result<(), String> {
        let return_type = target
            .return_type
            .as_ref()
            .map(|ty| self.emitter.value_ctype(ty))
            .transpose()?
            .unwrap_or_else(|| "void".into());
        let mut argument_types = vec!["void*".to_string()];
        argument_types.extend(
            operand_types
                .iter()
                .map(|ty| self.emitter.value_ctype(ty))
                .collect::<Result<Vec<_>, _>>()?,
        );
        let mut arguments = vec!["ctx".to_string()];
        arguments.extend_from_slice(operands);
        if position {
            argument_types.push("uint32_t".into());
            arguments.push(self.position_operand(&instruction.pos)?);
        }
        let call = self
            .emitter
            .runtime_call(&return_type, symbol, &argument_types, &arguments);
        if let Some(result) = result {
            let _ = writeln!(out, "    {result} = {call};");
        } else {
            let _ = writeln!(out, "    {call};");
        }
        self.consume_runtime_traps(out, &instruction.traps, true, true)
    }

    fn emit_date_intrinsic(
        &mut self,
        out: &mut String,
        instruction: &l::Instruction,
        target: &l::CallTarget,
        name: &str,
        operands: &[String],
        operand_types: &[l::ValueType],
        result: Option<String>,
    ) -> Result<(), String> {
        if let Some(field) = match name {
            "GetUtcFullYear" => Some(0),
            "GetUtcMonth" => Some(1),
            "GetUtcDate" => Some(2),
            "GetUtcDay" => Some(3),
            "GetUtcHours" => Some(4),
            "GetUtcMinutes" => Some(5),
            "GetUtcSeconds" => Some(6),
            "GetUtcMilliseconds" => Some(7),
            _ => None,
        } {
            let destination = result.ok_or_else(|| internal("Date getter has no result"))?;
            let call = self.emitter.runtime_call(
                "int32_t",
                "subscript_rt_date_get",
                &["void*".into(), "int64_t".into(), "uint32_t".into()],
                &["ctx".into(), operands[0].clone(), format!("{field}u")],
            );
            let _ = writeln!(out, "    {destination} = {call};");
            return self.consume_runtime_traps(out, &instruction.traps, true, true);
        }
        let (symbol, position) = match name {
            "New" => ("subscript_rt_date_new", true),
            "Utc" => ("subscript_rt_date_utc", true),
            "Now" => ("subscript_rt_date_now", false),
            "ToIso" => ("subscript_rt_date_to_iso", true),
            "ToUtcString" => ("subscript_rt_date_to_utc_string", true),
            other => return Err(internal(format!("unknown Date intrinsic {other}"))),
        };
        self.emit_simple_runtime_intrinsic(
            out,
            instruction,
            target,
            symbol,
            operands,
            operand_types,
            position,
            result,
        )
    }
}
