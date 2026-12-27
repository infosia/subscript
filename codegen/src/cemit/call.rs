//! Script calls and foreign calls.

use super::*;
use subscript_boundary::PointerPass;
use subscript_compiler::crossing::ParameterPlan;

impl<'e, 'm, 'f> Body<'e, 'm, 'f> {
    pub(super) fn emit_call(
        &mut self,
        out: &mut String,
        instruction: &l::Instruction,
        target: &l::CallTarget,
        operands: &[String],
        operand_types: &[l::ValueType],
        result: Option<String>,
    ) -> Result<(), String> {
        let mut operands = operands.to_vec();
        match target.position {
            l::CallPosition::None => {}
            l::CallPosition::Instruction | l::CallPosition::Received => {
                operands.push(self.position_operand(&instruction.pos)?);
            }
        }
        let operands = operands.as_slice();
        match &target.kind {
            l::CallTargetKind::Function(function) => {
                self.emit_script_call(out, *function, operands, result)?;
                let check_pending =
                    script_call_requires_pending_check(self.emitter.function(*function)?);
                self.consume_runtime_traps(out, &instruction.traps, check_pending, false)
            }
            l::CallTargetKind::LambdaSelf(function) => {
                let target_function = self.emitter.function(*function)?.clone();
                let captures = target_function
                    .parameters
                    .iter()
                    .take_while(|parameter| parameter.kind != l::ParameterKind::Explicit)
                    .collect::<Vec<_>>();
                let environment_count = captures.len();
                let environment = if captures
                    .first()
                    .is_some_and(|parameter| parameter.kind == l::ParameterKind::OwnedEnvironment)
                {
                    operands
                        .first()
                        .cloned()
                        .ok_or_else(|| internal("self-call lacks its owned environment"))?
                } else if captures.is_empty() {
                    "NULL".to_string()
                } else {
                    let fields = captures
                        .iter()
                        .zip(operands)
                        .map(|(parameter, operand)| format!(".c{} = {operand}", parameter.value.0))
                        .collect::<Vec<_>>();
                    format!("&(SubEnv{}){{ {} }}", function.0, fields.join(", "))
                };
                let mut arguments = vec![environment];
                arguments.extend_from_slice(
                    operands
                        .get(environment_count..)
                        .ok_or_else(|| internal("self-call lacks its environment operands"))?,
                );
                if matches!(
                    target.return_type,
                    Some(l::ValueType::Data(Type::AsyncHandle(_)))
                ) {
                    arguments.push(self.position_operand(&instruction.pos)?);
                }
                let expression = format!(
                    "sub_{}{}(ctx, {})",
                    if target_function.is_async { "w" } else { "f" },
                    function.0,
                    arguments.join(", ")
                );
                if let Some(result) = result {
                    let _ = writeln!(out, "    {result} = {expression};");
                } else {
                    let _ = writeln!(out, "    {expression};");
                }
                let check_pending = script_call_requires_pending_check(&target_function);
                self.consume_runtime_traps(out, &instruction.traps, check_pending, false)
            }
            l::CallTargetKind::StaticClosure(function)
            | l::CallTargetKind::ClosureDefault {
                helper: function, ..
            } => {
                let callable = operands
                    .first()
                    .ok_or_else(|| internal("static closure call has no callable"))?;
                let mut arguments = operands.iter().skip(1).cloned().collect::<Vec<_>>();
                if matches!(
                    target.return_type,
                    Some(l::ValueType::Data(Type::AsyncHandle(_)))
                ) {
                    arguments.push(self.position_operand(&instruction.pos)?);
                }
                let separator = if arguments.is_empty() { "" } else { ", " };
                let expression = format!(
                    "sub_{}{}(ctx, {callable}.env{separator}{})",
                    if self.emitter.function(*function)?.is_async {
                        "w"
                    } else {
                        "f"
                    },
                    function.0,
                    arguments.join(", ")
                );
                if let Some(result) = result {
                    let _ = writeln!(out, "    {result} = {expression};");
                } else {
                    let _ = writeln!(out, "    {expression};");
                }
                let check_pending =
                    script_call_requires_pending_check(self.emitter.function(*function)?);
                self.consume_runtime_traps(out, &instruction.traps, check_pending, false)
            }
            l::CallTargetKind::Method(method) => {
                let function = self.emitter.method_function(*method)?;
                self.emit_script_call(out, function, operands, result)?;
                let check_pending =
                    script_call_requires_pending_check(self.emitter.function(function)?);
                self.consume_runtime_traps(out, &instruction.traps, check_pending, false)
            }
            l::CallTargetKind::Indirect => {
                let callable = operands
                    .first()
                    .ok_or_else(|| internal("indirect call has no callable"))?;
                let l::ValueType::Data(Type::Func(signature)) = &operand_types[0] else {
                    return Err(internal("indirect call operand is not a function"));
                };
                let mut parameter_types = vec!["void*".to_string(), "void*".to_string()];
                parameter_types.extend(
                    signature
                        .params
                        .iter()
                        .map(|ty| self.emitter.ctype(ty))
                        .collect::<Result<Vec<_>, _>>()?,
                );
                let mut args = operands.iter().skip(1).cloned().collect::<Vec<_>>();
                if matches!(&signature.ret, Type::AsyncHandle(_)) {
                    parameter_types.push("uint32_t".into());
                    args.push(self.position_operand(&instruction.pos)?);
                }
                let separator = if args.is_empty() { "" } else { ", " };
                let expression = format!(
                    "(({} (*)({}))({callable}.code))(ctx, {callable}.env{separator}{})",
                    self.emitter.ctype(&signature.ret)?,
                    parameter_types.join(", "),
                    args.join(", ")
                );
                if let Some(result) = result {
                    let _ = writeln!(out, "    {result} = {expression};");
                } else {
                    let _ = writeln!(out, "    {expression};");
                }
                self.consume_runtime_traps(out, &instruction.traps, true, false)
            }
            l::CallTargetKind::Foreign(function) => self.emit_foreign_call(
                out,
                instruction,
                *function,
                operands,
                operand_types,
                (result, None),
            ),
            l::CallTargetKind::Intrinsic(intrinsic) => self.emit_intrinsic(
                out,
                instruction,
                target,
                intrinsic,
                operands,
                operand_types,
                result,
            ),
            l::CallTargetKind::BuiltinMethod(method) => self.emit_builtin_method(
                out,
                instruction,
                target,
                *method,
                operands,
                operand_types,
                result,
            ),
        }
    }

    fn emit_script_call(
        &self,
        out: &mut String,
        function: l::FunctionId,
        operands: &[String],
        result: Option<String>,
    ) -> Result<(), String> {
        let separator = if operands.is_empty() { "" } else { ", " };
        let expression = format!("sub_f{}(ctx{separator}{})", function.0, operands.join(", "));
        if let Some(result) = result {
            let _ = writeln!(out, "    {result} = {expression};");
        } else {
            let _ = writeln!(out, "    {expression};");
        }
        Ok(())
    }

    pub(super) fn emit_foreign_call(
        &mut self,
        out: &mut String,
        instruction: &l::Instruction,
        function: l::ForeignFunctionId,
        operands: &[String],
        operand_types: &[l::ValueType],
        output: (Option<String>, Option<String>),
    ) -> Result<(), String> {
        let (result, endpoint) = output;
        let declaration = self
            .emitter
            .module
            .foreign_functions
            .get(function.0 as usize)
            .filter(|declaration| declaration.id == function)
            .cloned()
            .ok_or_else(|| internal(format!("foreign function {} is missing", function.0)))?;
        if !self
            .emitter
            .foreign_symbols
            .contains(&declaration.source_name)
        {
            self.emitter
                .foreign_symbols
                .push(declaration.source_name.clone());
        }
        // §189 rule 2: the call builds its marshaling from the plan of its
        // callee.
        let plan = self.crossing_plan(function)?;
        if plan.parameters.len() != declaration.parameters.len() {
            return Err(internal(format!(
                "foreign call `{}` has no plan for each parameter",
                declaration.source_name
            )));
        }
        // §187 rule 12: no result with a member that has no read lowering
        // reaches code generation.
        if let subscript_compiler::crossing::ResultPlan::Struct(read) = &plan.result {
            if let Some(unreadable) = &read.unreadable {
                return Err(internal(format!(
                    "foreign result of `{}` has a member with no read lowering: `{}.{}`",
                    declaration.source_name, unreadable.owner, unreadable.member
                )));
            }
        }
        // §187 rule 7: the scratch scope opens only for a call whose build
        // can allocate.
        let scratch_mark = if plan.scratch_scope
            || plan.parameters.iter().any(|parameter| {
                !matches!(
                    parameter,
                    ParameterPlan::Value | ParameterPlan::CompletionEndpoint
                )
            }) {
            let mark = self.fresh();
            let call = self.emitter.runtime_call(
                "uint64_t",
                "subscript_rt_boundary_scope_mark",
                &["void*".into()],
                &["ctx".into()],
            );
            let _ = writeln!(out, "    uint64_t {mark} = {call};");
            Some(mark)
        } else {
            None
        };
        let boundary_position = self.position_operand(&instruction.pos)?;
        self.boundary_targets = Some(BoundaryTargets {
            callee: declaration.source_name.clone(),
            scratch_mark: scratch_mark.clone(),
            ..BoundaryTargets::default()
        });
        // The marshaling goes to its own buffer, so the variables of each
        // written-back target are declared before the first of them.
        let outer = out;
        let mut marshalled = String::new();
        let out = &mut marshalled;
        let mut arguments = Vec::new();
        let mut boundary_writebacks = Vec::new();
        let mut cursor = 0usize;
        for (parameter, parameter_plan) in declaration.parameters.iter().zip(&plan.parameters) {
            if *parameter_plan == ParameterPlan::CompletionEndpoint {
                arguments.push(
                    endpoint
                        .clone()
                        .ok_or_else(|| internal("completion endpoint is missing"))?,
                );
                continue;
            }
            if let ParameterPlan::Pair(pair) = parameter_plan {
                let value = operands
                    .get(cursor)
                    .ok_or_else(|| internal("foreign array operand is missing"))?;
                if operand_types.get(cursor) != Some(&l::ValueType::Data(parameter.ty.clone())) {
                    return Err(internal(
                        "foreign array operand does not name its managed storage",
                    ));
                }
                self.keep_foreign_storage(out, value, pair.elements.is_none())?;
                let data = self.emitter.runtime_call(
                    "const void*",
                    "subscript_rt_array_data",
                    &["void*".into(), "const void*".into()],
                    &["ctx".into(), value.clone()],
                );
                let count = self.emitter.runtime_call(
                    "int32_t",
                    "subscript_rt_array_len",
                    &["void*".into(), "const void*".into()],
                    &["ctx".into(), value.clone()],
                );
                let saved_data = self.fresh();
                let saved_count = self.fresh();
                let _ = writeln!(
                    out,
                    "    const void* {saved_data} = {data};\n    int32_t {saved_count} = {count};"
                );
                let data = saved_data;
                let count = saved_count;
                if let Some(watch) = &pair.watch {
                    self.watch_memory(
                        out,
                        watch,
                        &parameter.source_name,
                        &data,
                        (&count, true),
                        &boundary_position,
                    )?;
                }
                let (data, count) = match &pair.elements {
                    Some(elements) => self.marshal_boundary_array(
                        out,
                        elements,
                        &data,
                        &count,
                        &boundary_position,
                    )?,
                    None => (data.clone(), count.clone()),
                };
                match parameter.foreign_provenance.as_ref() {
                    Some(l::ForeignTypeProvenance::Descriptor {
                        aggregate,
                        element,
                        element_const,
                    }) => {
                        let pointer = if *element_const {
                            format!("(const {element}*)({data})")
                        } else {
                            format!("({element}*)({data})")
                        };
                        arguments
                            .push(format!("(({aggregate}){{ {pointer}, (size_t)({count}) }})"));
                    }
                    Some(l::ForeignTypeProvenance::ScalarPair {
                        element,
                        element_const,
                    }) => {
                        arguments.push(format!("(size_t)({count})"));
                        arguments.push(if *element_const {
                            format!("(const {element}*)({data})")
                        } else {
                            format!("({element}*)({data})")
                        });
                    }
                    other => {
                        return Err(internal(format!(
                            "foreign call `{}` array parameter `{}` has provenance {other:?}",
                            declaration.source_name, parameter.source_name
                        )))
                    }
                }
                cursor += 1;
                continue;
            }
            // compiler.md §323 rule 2: a native pointer can borrow an array element.
            if matches!(parameter_plan, ParameterPlan::FixedArray(_))
                || matches!(parameter_plan, ParameterPlan::Pointer(pointer)
                if matches!(pointer.pass, PointerPass::ScriptMemory | PointerPass::ScratchWrittenBack))
            {
                if let Some(l::ValueType::Address(l::AddressType {
                    array_base: Some(base),
                    ..
                })) = operand_types.get(cursor)
                {
                    self.keep_foreign_storage(out, &self.value(*base), true)?;
                }
            }
            let value = operands.get(cursor).ok_or_else(|| {
                internal(format!(
                    "foreign parameter `{}` has no operand",
                    parameter.source_name
                ))
            })?;
            if operand_types.get(cursor).is_none_or(|ty| {
                !foreign_parameter_type_matches(self.emitter.module, ty, &parameter.ty)
            }) {
                return Err(internal(format!(
                    "foreign parameter `{}` operand type disagrees with its declaration",
                    parameter.source_name
                )));
            }
            arguments.push(
                self.marshal_foreign_value(
                    out,
                    parameter_plan,
                    parameter,
                    value,
                    &boundary_position,
                    &mut boundary_writebacks,
                )
                .map_err(|error| {
                    format!(
                        "{error}; foreign emission site `{}.{}`",
                        declaration.source_name, parameter.source_name
                    )
                })?,
            );
            cursor += 1;
        }
        if cursor != operands.len() {
            return Err(internal(format!(
                "foreign call `{}` has inconsistent arity",
                declaration.source_name
            )));
        }
        let targets = self.boundary_targets.take().unwrap_or_default();
        let out = outer;
        out.push_str(&targets.declarations);
        out.push_str(&marshalled);
        let call = format!("{}({})", declaration.source_name, arguments.join(", "));
        match &declaration.return_type {
            ty if subscript_compiler::types::boundary_kind(ty)
                .is_some_and(|kind| kind.leaf == subscript_boundary::Leaf::Half) =>
            {
                self.assign(out, result.clone(), &format!("subscript_half_bits({call})"))?
            }
            Type::Void => {
                let _ = writeln!(out, "    {call};");
            }
            Type::Class(class) if self.emitter.is_value_class(*class)? => {
                let destination = result
                    .clone()
                    .ok_or_else(|| internal("foreign struct return has no result"))?;
                let header = self.fresh();
                let _ = writeln!(out, "    {} {header} = {call};\n    memcpy(&{destination}, &{header}, sizeof {destination});", self.emitter.class(*class)?.source_name);
            }
            _ => self.assign(out, result.clone(), &call)?,
        }
        for snapshot in &targets.watches {
            let call = self.emitter.runtime_call(
                "void",
                "subscript_rt_boundary_watch_finish",
                &["void*".into(), "void*".into()],
                &["ctx".into(), snapshot.clone()],
            );
            let _ = writeln!(out, "    {call};");
        }
        self.finish_inline_watches(out, &targets.inline_watches)?;
        if !boundary_writebacks.is_empty() || !targets.targets.is_empty() {
            out.push_str("    if (*(const uint32_t*)ctx == 0u) {\n");
            // The parameters first, then each nested target, the last one
            // built first.
            for writeback in boundary_writebacks
                .into_iter()
                .chain(targets.targets.into_iter().rev())
            {
                self.emit_boundary_writeback(
                    out,
                    writeback,
                    &boundary_position,
                    &declaration.source_name,
                )?;
            }
            out.push_str("    }\n");
        }
        if let Some(mark) = scratch_mark {
            let release = self.emitter.runtime_call(
                "void",
                "subscript_rt_boundary_scope_release",
                &["void*".into(), "uint64_t".into()],
                &["ctx".into(), mark],
            );
            let _ = writeln!(out, "    {release};");
        }
        let mut checked = false;
        for trap in &instruction.traps {
            match &trap.kind {
                l::TrapKind::Call | l::TrapKind::Allocation => {
                    self.consume(trap);
                    checked = true;
                }
                l::TrapKind::WireEnumValue(alias) => {
                    self.consume(trap);
                    let destination = result
                        .as_ref()
                        .ok_or_else(|| internal("wire-enum foreign return has no result"))?;
                    self.emit_wire_validation(out, destination, *alias, trap)?;
                }
                other => return Err(internal(format!("foreign call carries trap {other:?}"))),
            }
        }
        if checked {
            self.emit_pending_check(out);
        }
        Ok(())
    }
}
