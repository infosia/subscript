//! Template ranges in stack storage.
use super::*;

impl<'f, 'm, 'a, 'l, M: Module> Body<'f, 'm, 'a, 'l, M> {
    fn template_entry(
        &mut self,
        name: &str,
        params: &[cranelift_codegen::ir::Type],
    ) -> Result<cranelift_module::FuncId, String> {
        let mut signature = Signature::new(self.ml.call_conv);
        for ty in params {
            signature.params.push(AbiParam::new(*ty));
        }
        signature.returns.push(AbiParam::new(types::I64));
        self.ml
            .module
            .declare_function(name, Linkage::Import, &signature)
            .map_err(|e| internal(e.to_string()))
    }

    pub(super) fn join_template(
        &mut self,
        parts: &[l::TemplatePart],
        operands: &[RV],
        traps: &[l::Trap],
        pos: &Pos,
    ) -> Result<RV, String> {
        let formatter = self.template_entry(
            "subscript_rt_fmt_into",
            &[types::I32, types::I64, types::I64],
        )?;
        let join = self.template_entry(
            "subscript_rt_str_join",
            &[types::I64, types::I64, types::I64, types::I64, types::I32],
        )?;
        let size =
            u32::try_from(parts.len() * 8).map_err(|_| internal("template size overflow"))?;
        let pointers = self.stack_slot(size, 8);
        let lengths = self.stack_slot(size, 8);
        for (i, part) in parts.iter().enumerate() {
            let (pointer, length) = match part {
                l::TemplatePart::Text(text) => {
                    let data = self.ml.literal_data(text.as_bytes())?;
                    let global = self.ml.module.declare_data_in_func(data, self.builder.func);
                    (
                        self.builder.ins().symbol_value(types::I64, global),
                        self.iconst(types::I64, text.len() as i64),
                    )
                }
                l::TemplatePart::Operand { index, format } => {
                    let value = self.expect_scalar(operands[*index as usize])?;
                    match format {
                        l::FormatKind::Str => (value, self.iconst(types::I64, -1)),
                        l::FormatKind::StringAlias(alias) => {
                            self.string_alias_view(*alias, value)?
                        }
                        _ => {
                            let (kind, bits) = match format {
                                l::FormatKind::I32 => (
                                    0,
                                    if self.builder.func.dfg.value_type(value) == types::I64 {
                                        value
                                    } else {
                                        self.builder.ins().sextend(types::I64, value)
                                    },
                                ),
                                l::FormatKind::U32 | l::FormatKind::Bool => (
                                    if *format == l::FormatKind::Bool { 6 } else { 1 },
                                    self.builder.ins().uextend(types::I64, value),
                                ),
                                l::FormatKind::I64 => (2, value),
                                l::FormatKind::U64 => (3, value),
                                _ => {
                                    let wide = match format {
                                        l::FormatKind::F16 => self
                                            .call_runtime(self.ml.rt.f16_to_f64, &[value], false)?
                                            .ok_or_else(|| {
                                                internal("f16 conversion has no result")
                                            })?,
                                        l::FormatKind::F32 => {
                                            self.builder.ins().fpromote(types::F64, value)
                                        }
                                        _ => value,
                                    };
                                    (
                                        if *format == l::FormatKind::F32 { 4 } else { 5 },
                                        self.builder.ins().bitcast(
                                            types::I64,
                                            cranelift_codegen::ir::MemFlags::new(),
                                            wide,
                                        ),
                                    )
                                }
                            };
                            let buffer = self.stack_slot(32, 8);
                            let kind = self.iconst(types::I32, kind);
                            let length = self
                                .call_runtime(formatter, &[kind, bits, buffer], false)?
                                .ok_or_else(|| internal("formatter has no result"))?;
                            (buffer, length)
                        }
                    }
                }
            };
            self.builder
                .ins()
                .store(flags(), pointer, pointers, (i * 8) as i32);
            self.builder
                .ins()
                .store(flags(), length, lengths, (i * 8) as i32);
        }
        let count = self.iconst(types::I64, parts.len() as i64);
        let position = self.position_id(pos);
        let position = self.iconst(types::I32, position);
        let result = self
            .call_runtime(join, &[self.ctx, pointers, lengths, count, position], false)?
            .ok_or_else(|| internal("join has no result"))?;
        for trap in traps {
            self.emit_trap(trap, TrapOperand::Pending)?;
        }
        Ok(RV::Scalar(result))
    }
}
