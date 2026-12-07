//! Foreign calls and the boundary-struct marshaling.

use super::abi::{
    ensure_sysv_argument_register_capacity, is_pure_hfa_leaves, plan_aggregate_arg_for_signature,
    plan_sysv_struct_return,
};
use super::*;
use std::sync::Arc;

use subscript_boundary::{PointerPass, StructPass};
use subscript_compiler::crossing::{
    CallPlan, ElementsPlan, MemberCrossing, NotLowered, ParameterPlan, PointerPlan, ResultPlan,
    StructPlan, WriteBack,
};

/// The layout question that a boundary C layout answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CLayout {
    /// A struct that the call builds or copies (the write direction).
    Write,
    /// A result that C produces (§187 rule 12).
    Read,
}

/// The error of a pair whose elements the call writes back. The binder and
/// the checker reject each position that passes one (§187 rule 11), so
/// this is an internal error in both tiers.
pub(crate) fn written_back_elements(owner: &str) -> String {
    internal(format!(
        "boundary elements of `{owner}` are written back one by one; no call builds them"
    ))
}

/// The error of a written-back target that the build of a pair element
/// reaches. The binder and the checker reject such a pair (§187 rule 11),
/// so this is an internal error in both tiers.
pub(crate) fn written_back_in_elements(target: &str) -> String {
    internal(format!(
        "boundary target `{target}` is written back inside a pair element; no call builds it"
    ))
}

/// The error of a struct cycle that reached code generation. The binder and
/// the checker reject each position that passes one (§187 rule 9), so this
/// is an internal error in both tiers.
pub(crate) fn struct_cycle(owner: &str) -> String {
    internal(format!(
        "boundary struct `{owner}` reaches itself through scratch copies; no call can build it"
    ))
}

impl<'f, 'm, 'a, 'l, M: Module> Body<'f, 'm, 'a, 'l, M> {
    /// Records a storage derivation in its call scope (compiler.md §323 rule 3).
    fn keep_foreign_storage(&mut self, value: Value, array: bool) -> Result<(), String> {
        if self
            .boundary_targets
            .as_ref()
            .and_then(|targets| targets.scratch_mark)
            .is_none()
        {
            return Err(internal("a foreign storage derivation has no call scope"));
        }
        let kind = self.iconst(types::I32, i64::from(array));
        self.call_runtime(self.ml.rt.boundary_borrow, &[self.ctx, value, kind], false)?;
        Ok(())
    }

    // §296 rules 1–2: a failed build releases before propagating its trap.
    pub(super) fn scratch_allocation_check(&mut self) -> Result<(), String> {
        let mark = self
            .boundary_targets
            .as_ref()
            .and_then(|targets| targets.scratch_mark)
            .ok_or_else(|| internal("a scratch allocation has no mark"))?;
        let pending = self.pending_trap_state();
        let failed = self.builder.ins().icmp_imm(IntCC::NotEqual, pending, 0);
        let release = self.builder.create_block();
        let done = self.builder.create_block();
        self.builder.ins().brif(failed, release, &[], done, &[]);
        self.builder.switch_to_block(release);
        self.call_runtime(self.ml.rt.boundary_scope_release, &[self.ctx, mark], false)?;
        self.builder.ins().jump(done, &[]);
        self.builder.switch_to_block(done);
        self.trap_check();
        Ok(())
    }

    pub(super) fn foreign_call(
        &mut self,
        id: l::ForeignFunctionId,
        operands: &[RV],
        parameter_types: &[l::ValueType],
        return_info: (Option<&l::ValueType>, Option<Value>),
        traps: &[l::Trap],
        pos: &Pos,
    ) -> Result<RV, String> {
        let (return_type, endpoint) = return_info;
        let declaration = self
            .ml
            .lir
            .foreign_functions
            .get(id.0 as usize)
            .ok_or_else(|| internal(format!("foreign function {} is missing", id.0)))?
            .clone();
        // §189 rule 2: the call builds its marshaling from the plan of its
        // callee.
        let plan = self.crossing_plan(id)?;
        if plan.parameters.len() != declaration.parameters.len() {
            return Err(internal(format!(
                "foreign call `{}` has no plan for each parameter",
                declaration.source_name
            )));
        }
        // §187 rule 12: no result with a member that has no read lowering
        // reaches code generation.
        if let ResultPlan::Struct(read) = &plan.result {
            if let Some(unreadable) = &read.unreadable {
                return Err(internal(format!(
                    "foreign result of `{}` has a member with no read lowering: `{}.{}`",
                    declaration.source_name, unreadable.owner, unreadable.member
                )));
            }
        }
        let operand_count = declaration
            .parameters
            .iter()
            .filter(|parameter| {
                parameter.foreign_provenance != Some(l::ForeignTypeProvenance::CompletionEndpoint)
            })
            .count();
        if operands.len() != operand_count || parameter_types.len() != operand_count {
            return Err(internal(format!(
                "foreign call `{}` has inconsistent arity",
                declaration.source_name
            )));
        }
        let mut signature = Signature::new(self.ml.call_conv);
        let return_ty = return_type.map(data_type).transpose()?;
        let return_repr = return_ty
            .map(|ty| self.ml.layouts.repr(ty))
            .transpose()?
            .unwrap_or(Repr::None);
        let struct_return = match (return_ty, return_repr) {
            (Some(ty), Repr::Agg { size, align }) => {
                Some(self.plan_foreign_struct_return(ty, size, align, &mut signature, pos)?)
            }
            _ => None,
        };
        let mut arguments = Vec::new();
        if let Some(StructRet::Sret(slot)) = &struct_return {
            arguments.push(*slot);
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
            Some(
                self.call_runtime(self.ml.rt.boundary_scope_mark, &[self.ctx], false)?
                    .ok_or_else(|| internal("boundary scratch mark has no result"))?,
            )
        } else {
            None
        };
        self.boundary_targets = Some(BoundaryTargets {
            callee: declaration.source_name.clone(),
            watches: Vec::new(),
            inline_watches: Vec::new(),
            scratch_mark,
            start: self
                .builder
                .current_block()
                .ok_or_else(|| internal("a foreign call has no block"))?,
            slots: Vec::new(),
            elements: 0,
        });
        let mut writebacks = Vec::new();
        let mut cursor = 0usize;
        for (parameter, parameter_plan) in declaration.parameters.iter().zip(&plan.parameters) {
            if *parameter_plan == ParameterPlan::CompletionEndpoint {
                let address = endpoint.ok_or_else(|| internal("completion endpoint is missing"))?;
                self.push_boundary_aggregate(
                    &mut signature,
                    &mut arguments,
                    address,
                    16,
                    8,
                    &BoundaryLeaves {
                        leaves: vec![(0, types::I64), (8, types::I64)],
                    },
                )?;
                continue;
            }
            let (value, array_snapshot) = if let ParameterPlan::Pair(pair) = parameter_plan {
                let ty = parameter_types
                    .get(cursor)
                    .ok_or_else(|| internal("foreign array type is missing"))?;
                if *ty != l::ValueType::Data(parameter.ty.clone()) {
                    return Err(internal(
                        "foreign array operand does not name its managed storage",
                    ));
                }
                let handle = self.expect_scalar(operands[cursor])?;
                self.keep_foreign_storage(handle, pair.elements.is_none())?;
                let data = self
                    .call_runtime(self.ml.rt.array_data, &[self.ctx, handle], false)?
                    .ok_or_else(|| internal("foreign array data is missing"))?;
                let count = self
                    .call_runtime(self.ml.rt.array_len, &[self.ctx, handle], false)?
                    .ok_or_else(|| internal("foreign array count is missing"))?;
                cursor += 1;
                (RV::None, Some((data, count)))
            } else {
                // compiler.md §323 rule 2: a native pointer can borrow an array element.
                if matches!(parameter_plan, ParameterPlan::FixedArray(_))
                    || matches!(parameter_plan, ParameterPlan::Pointer(pointer)
                    if matches!(pointer.pass, PointerPass::ScriptMemory | PointerPass::ScratchWrittenBack))
                {
                    if let Some(l::ValueType::Address(l::AddressType {
                        array_base: Some(base),
                        ..
                    })) = parameter_types.get(cursor)
                    {
                        let value = self.value(*base)?;
                        let value = self.expect_scalar(value)?;
                        self.keep_foreign_storage(value, true)?;
                    }
                }
                let ty = parameter_types
                    .get(cursor)
                    .ok_or_else(|| internal("foreign parameter type is missing"))?;
                if !foreign_parameter_type_matches(self.ml.lir, ty, &parameter.ty) {
                    return Err(internal(format!(
                        "foreign parameter `{}` type disagrees with LIR call target",
                        parameter.source_name
                    )));
                }
                let value = *operands
                    .get(cursor)
                    .ok_or_else(|| internal("foreign parameter value is missing"))?;
                cursor += 1;
                (value, None)
            };
            self.marshal_foreign_argument(
                parameter,
                parameter_plan,
                value,
                array_snapshot,
                &mut signature,
                &mut arguments,
                &mut writebacks,
                pos,
            )?;
        }
        match return_repr {
            Repr::None | Repr::Agg { .. } => {}
            Repr::Scalar(repr) => signature.returns.push(AbiParam::new(
                return_ty
                    .and_then(crate::layout::native_boundary_type)
                    .unwrap_or(repr),
            )),
            Repr::Pair => return Err(internal("foreign function returns a function pair")),
        }
        let function =
            if let Some(function) = self.ml.foreign_ids.get(&declaration.source_name).copied() {
                function
            } else {
                let function = self
                    .ml
                    .module
                    .declare_function(&declaration.source_name, Linkage::Import, &signature)
                    .map_err(|error| {
                        internal(format!(
                            "declare foreign `{}`: {error}",
                            declaration.source_name
                        ))
                    })?;
                self.ml
                    .foreign_ids
                    .insert(declaration.source_name.clone(), function);
                self.ml
                    .foreign_symbols
                    .push(declaration.source_name.clone());
                function
            };
        let reference = self
            .ml
            .module
            .declare_func_in_func(function, self.builder.func);
        let call = self.builder.ins().call(reference, &arguments);
        let results = self.builder.inst_results(call).to_vec();
        let targets = self
            .boundary_targets
            .take()
            .ok_or_else(|| internal("a foreign call lost its targets"))?;
        self.finish_boundary_watches(&targets)?;
        // compiler.md §264 rule 2: release scratch before the Call trap check.
        if !writebacks.is_empty() || !targets.slots.is_empty() {
            let pending = self.pending_trap_state();
            let clear = self.builder.ins().icmp_imm(IntCC::Equal, pending, 0);
            let write_back = self.builder.create_block();
            let release = self.builder.create_block();
            self.builder
                .ins()
                .brif(clear, write_back, &[], release, &[]);
            self.builder.switch_to_block(write_back);
            for writeback in writebacks {
                self.write_back_boundary_pointer(writeback, pos, &declaration.source_name)?;
            }
            self.write_back_boundary_targets(&targets, pos, &declaration.source_name)?;
            self.builder.ins().jump(release, &[]);
            self.builder.switch_to_block(release);
        }
        if let Some(mark) = scratch_mark {
            self.call_runtime(self.ml.rt.boundary_scope_release, &[self.ctx, mark], false)?;
        }
        for trap in traps {
            if trap.kind == l::TrapKind::Call {
                self.emit_trap(trap, TrapOperand::Pending)?;
            }
        }
        Ok(match return_repr {
            Repr::None => RV::None,
            Repr::Scalar(_) => {
                let mut result = *results
                    .first()
                    .ok_or_else(|| internal("foreign scalar call has no result"))?;
                if return_ty.is_some_and(|ty| {
                    subscript_compiler::types::boundary_kind(ty)
                        .is_some_and(|kind| kind.leaf == subscript_boundary::Leaf::Half)
                }) {
                    result = self.builder.ins().bitcast(
                        types::I16,
                        cranelift_codegen::ir::MemFlags::new(),
                        result,
                    );
                }
                if let Some(Type::StringAlias(alias)) = return_ty {
                    let trap = traps
                        .iter()
                        .find(|trap| trap.kind == l::TrapKind::WireEnumValue(*alias))
                        .ok_or_else(|| internal("wire-enum foreign return has no trap"))?;
                    self.validate_wire_alias(*alias, result, trap)?;
                }
                RV::Scalar(result)
            }
            Repr::Agg { .. } => RV::Aggregate(self.finish_foreign_struct_return(
                struct_return.ok_or_else(|| internal("foreign struct-return plan is missing"))?,
                &results,
            )?),
            Repr::Pair => unreachable!("rejected above"),
        })
    }

    fn push_foreign_argument(
        &self,
        signature: &mut Signature,
        arguments: &mut Vec<Value>,
        ty: types::Type,
        value: Value,
    ) {
        signature.params.push(AbiParam::new(ty));
        arguments.push(value);
    }

    fn validate_wire_alias(
        &mut self,
        alias: subscript_compiler::StringAliasId,
        wire: Value,
        trap: &l::Trap,
    ) -> Result<(), String> {
        let values = self
            .ml
            .lir
            .string_aliases
            .get(alias.0)
            .and_then(|definition| definition.wire_values.clone())
            .ok_or_else(|| internal("foreign string alias return has no wire mapping"))?;
        let mut valid = self.iconst(types::I8, 0);
        for value in values {
            let matches = self
                .builder
                .ins()
                .icmp_imm(IntCC::Equal, wire, i64::from(value));
            valid = self.builder.ins().bor(valid, matches);
        }
        self.emit_trap(trap, TrapOperand::WireValue { wire, valid })
    }

    pub(super) fn validate_wire_alias_traps(
        &mut self,
        ty: &Type,
        value: RV,
        traps: &[l::Trap],
    ) -> Result<(), String> {
        for trap in traps {
            let l::TrapKind::WireEnumValue(alias) = trap.kind else {
                continue;
            };
            if ty != &Type::StringAlias(alias) {
                return Err(internal("wire-enum trap disagrees with its value type"));
            }
            self.validate_wire_alias(alias, self.expect_scalar(value)?, trap)?;
        }
        Ok(())
    }

    pub(super) fn is_value_class(&self, ty: &Type) -> bool {
        matches!(ty, Type::Class(id) if self.ml.layouts.class(id.0).is_ok_and(|layout| layout.is_value))
    }

    /// The plan of `callee`, built on its first call.
    fn crossing_plan(&mut self, callee: l::ForeignFunctionId) -> Result<Arc<CallPlan>, String> {
        let lir = self.ml.lir;
        self.ml.crossing_plans.get(lir, callee)
    }

    fn boundary_pointer_class(&self, ty: &Type) -> Option<usize> {
        value_box_class(self.ml.lir, ty)
            .filter(|class| self.ml.lir.classes[class.0].is_boundary)
            .map(|class| class.0)
    }

    fn boundary_pointer_value(&self, value: RV) -> Result<Value, String> {
        match value {
            RV::Aggregate(address) | RV::Scalar(address) => Ok(address),
            other => Err(internal(format!("boundary pointer from {other:?}"))),
        }
    }

    fn boundary_c_field(&self, ty: &Type) -> Result<(u32, u32), String> {
        self.boundary_c_field_in(ty, CLayout::Write)
    }

    /// The C size and alignment of a boundary member type, for a struct
    /// that the call builds or copies (`Write`) or a result that C
    /// produces (`Read`).
    fn boundary_c_field_in(&self, ty: &Type, mode: CLayout) -> Result<(u32, u32), String> {
        if let Type::Class(id) = ty {
            if self.is_value_class(ty) {
                let (_, size, align) = self.boundary_c_layout_in(id.0, mode)?;
                return Ok((size, align));
            }
        }
        crate::lower::receive::c_type(self.ml.lir, ty)
    }

    fn boundary_c_layout(&self, class: usize) -> Result<(Vec<u32>, u32, u32), String> {
        self.boundary_c_layout_in(class, CLayout::Write)
    }

    /// The C offsets, size, and alignment of a boundary class (§187 rule 12).
    fn boundary_c_layout_in(
        &self,
        class: usize,
        mode: CLayout,
    ) -> Result<(Vec<u32>, u32, u32), String> {
        let definition = self
            .ml
            .lir
            .classes
            .get(class)
            .ok_or_else(|| internal(format!("boundary class {class} is missing")))?;
        for field in &definition.fields {
            self.boundary_c_field_in(&field.ty, mode)?;
        }
        crate::lower::receive::c_class(self.ml.lir, ClassId(class))
    }

    /// The native C-layout leaves of a boundary class.
    /// The walk is total over every field type
    /// `boundary_c_field` sizes, so a leaf list is never partial: an
    /// absorbed callback is one pointer leaf, and a string or array
    /// descriptor is two.
    fn boundary_leaf_components(&self, class: usize) -> Result<BoundaryLeaves, String> {
        self.boundary_leaf_components_in(class, CLayout::Write)
    }

    /// The leaves of [`Self::boundary_leaf_components`] in layout `mode`.
    fn boundary_leaf_components_in(
        &self,
        class: usize,
        mode: CLayout,
    ) -> Result<BoundaryLeaves, String> {
        fn collect<M: Module>(
            body: &Body<'_, '_, '_, '_, M>,
            class: usize,
            base: u32,
            mode: CLayout,
            leaves: &mut Vec<(u32, types::Type)>,
        ) -> Result<(), String> {
            let definition = body
                .ml
                .lir
                .classes
                .get(class)
                .ok_or_else(|| internal(format!("boundary class {class} is missing")))?;
            let (offsets, _, _) = body.boundary_c_layout_in(class, mode)?;
            for (field, offset) in definition.fields.iter().zip(offsets) {
                let offset = checked_layout_add(base, offset, "boundary leaf offset")?;
                collect_field(body, &field.ty, offset, mode, leaves)?;
            }
            Ok(())
        }

        fn collect_field<M: Module>(
            body: &Body<'_, '_, '_, '_, M>,
            ty: &Type,
            offset: u32,
            mode: CLayout,
            leaves: &mut Vec<(u32, types::Type)>,
        ) -> Result<(), String> {
            match ty {
                // §187 rule 10: each element of a fixed array in a
                // struct that copies its bytes is a leaf.
                Type::FixedArray(element, length) => {
                    let (stride, _) = body.boundary_c_field_in(element, mode)?;
                    for item in 0..*length {
                        let at = checked_layout_add(
                            offset,
                            stride.checked_mul(item).ok_or_else(|| {
                                internal("boundary fixed array leaf offset overflow")
                            })?,
                            "boundary leaf offset",
                        )?;
                        collect_field(body, element, at, mode, leaves)?;
                    }
                }
                Type::Class(inner) if body.is_value_class(ty) => {
                    collect(body, inner.0, offset, mode, leaves)?;
                }
                Type::Str | Type::Array(_) => {
                    leaves.push((offset, types::I64));
                    let second = checked_layout_add(offset, 8, "boundary leaf offset")?;
                    leaves.push((second, types::I64));
                }
                ty if crate::layout::native_boundary_type(ty).is_some() => {
                    let native = crate::layout::native_boundary_type(ty)
                        .ok_or_else(|| internal("boundary leaf kind is missing"))?;
                    leaves.push((offset, native));
                }
                Type::Func(_)
                | Type::Object
                | Type::Nullable(_, _)
                | Type::Class(_)
                | Type::Map(..)
                | Type::Set(_) => leaves.push((offset, types::I64)),
                other => {
                    return Err(internal(format!("boundary C field type {other:?}")));
                }
            }
            Ok(())
        }

        let mut leaves = Vec::new();
        collect(self, class, 0, mode, &mut leaves)?;
        Ok(BoundaryLeaves { leaves })
    }

    /// Passes a by-value boundary aggregate the way the platform C ABI
    /// passes it (`specs/blocks/compiler.md` §12.3a). AAPCS64, Win64, and
    /// x86-64 SysV are implemented; any other dev host fails loud, because
    /// dev-JIT ≡ ship-C is otherwise unverifiable there.
    fn push_boundary_aggregate(
        &mut self,
        signature: &mut Signature,
        arguments: &mut Vec<Value>,
        address: Value,
        size: u32,
        align: u32,
        components: &BoundaryLeaves,
    ) -> Result<(), String> {
        let triple = self.ml.module.isa().triple().clone();
        let abi = AggregateAbi::of(&triple).ok_or_else(|| {
            internal(format!(
                "foreign call passing a boundary struct by value is supported on aarch64 \
                 (AAPCS64) and on x86-64 (Win64 or SysV) in the dev JIT (compiler.md \
                 §12.3a); target {triple} is unsupported"
            ))
        })?;
        match plan_aggregate_arg_for_signature(abi, &components.leaves, size, signature)? {
            AggregateArgPlan::Hfa(hfa) => {
                for (offset, ty) in hfa {
                    let value = self.builder.ins().load(ty, flags(), address, offset as i32);
                    self.push_foreign_argument(signature, arguments, ty, value);
                }
            }
            AggregateArgPlan::StackImages {
                padding,
                padding_type,
                images,
            } => {
                for _ in 0..padding {
                    let zero = if padding_type.is_float() {
                        self.builder.ins().f64const(0.0)
                    } else {
                        self.builder.ins().iconst(padding_type, 0)
                    };
                    self.push_foreign_argument(signature, arguments, padding_type, zero);
                }
                let image_size = round_up_layout(size.max(1), 8, "boundary aggregate image")?;
                let copy = self.stack_slot(image_size, align.max(8));
                self.zero_bytes(copy, image_size, align.max(8));
                self.copy_bytes(copy, address, size, align.max(1));
                for image in images {
                    let value =
                        self.builder
                            .ins()
                            .load(image.ty, flags(), copy, image.offset as i32);
                    self.push_foreign_argument(signature, arguments, image.ty, value);
                }
            }
            AggregateArgPlan::Images(images) => {
                if abi == AggregateAbi::SysV {
                    ensure_sysv_argument_register_capacity(signature, &images)?;
                }
                // Every image is read from a zero-filled copy, so a trailing
                // partial eightbyte carries defined bytes.
                let image_size = round_up_layout(size.max(1), 8, "boundary aggregate image")?;
                let copy = self.stack_slot(image_size, align.max(8));
                self.zero_bytes(copy, image_size, align.max(8));
                self.copy_bytes(copy, address, size, align.max(1));
                for image in images {
                    let value =
                        self.builder
                            .ins()
                            .load(image.ty, flags(), copy, image.offset as i32);
                    self.push_foreign_argument(signature, arguments, image.ty, value);
                }
            }
            AggregateArgPlan::Indirect => {
                let copy = self.stack_slot(size, align);
                self.copy_bytes(copy, address, size, align);
                self.push_foreign_argument(signature, arguments, types::I64, copy);
            }
            AggregateArgPlan::Memory { stack_size } => {
                let copy = self.stack_slot(stack_size, align.max(8));
                self.zero_bytes(copy, stack_size, align.max(8));
                self.copy_bytes(copy, address, size, align.max(1));
                signature.params.push(AbiParam::special(
                    types::I64,
                    ArgumentPurpose::StructArgument(stack_size),
                ));
                arguments.push(copy);
            }
        }
        Ok(())
    }

    fn plan_foreign_struct_return(
        &mut self,
        ty: &Type,
        size: u32,
        align: u32,
        signature: &mut Signature,
        pos: &Pos,
    ) -> Result<StructRet, String> {
        let Type::Class(class) = ty else {
            return Err(internal("foreign aggregate return is not a class"));
        };
        let triple = self.ml.module.isa().triple().clone();
        let abi = AggregateAbi::of(&triple).ok_or_else(|| {
            internal(format!(
                "foreign call returning a boundary struct by value is supported on aarch64 \
                 (AAPCS64) and on x86-64 (Win64 or SysV) in the dev JIT (compiler.md \
                 §12.3a); target {triple} is unsupported at {pos}"
            ))
        })?;
        // §187 rule 12: a result lowers by its read facts. No call rebuilds
        // it, so its C layout is the layout of its members as C wrote them.
        let components = self.boundary_leaf_components_in(class.0, CLayout::Read)?;
        let registers = match abi {
            AggregateAbi::Aapcs64 if is_pure_hfa_leaves(&components.leaves) => {
                Some(components.leaves.clone())
            }
            AggregateAbi::Aapcs64 => {
                (size <= 16).then(|| (0..size.div_ceil(8)).map(|i| (i * 8, types::I64)).collect())
            }
            AggregateAbi::Win64 => match size {
                1 => Some(vec![(0, types::I8)]),
                2 => Some(vec![(0, types::I16)]),
                4 => Some(vec![(0, types::I32)]),
                8 => Some(vec![(0, types::I64)]),
                _ => None,
            },
            AggregateAbi::SysV => {
                plan_sysv_struct_return(&components.leaves, size)?.map(|images| {
                    images
                        .into_iter()
                        .map(|image| (image.offset, image.ty))
                        .collect()
                })
            }
        };
        if let Some(images) = registers {
            for (_, ty) in &images {
                signature.returns.push(AbiParam::new(*ty));
            }
            let slot_size = round_up_layout(size, 8, "struct-return slot")?;
            let slot = self.stack_slot(slot_size, align.max(8));
            self.zero_bytes(slot, slot_size, align.max(8));
            Ok(StructRet::Registers { slot, images })
        } else {
            let slot = self.stack_slot(size, align);
            signature
                .params
                .push(AbiParam::special(types::I64, ArgumentPurpose::StructReturn));
            Ok(StructRet::Sret(slot))
        }
    }

    fn finish_foreign_struct_return(
        &mut self,
        plan: StructRet,
        results: &[Value],
    ) -> Result<Value, String> {
        match plan {
            StructRet::Sret(slot) => Ok(slot),
            StructRet::Registers { slot, images } => {
                if results.len() != images.len() {
                    return Err(internal("foreign struct-return register count mismatch"));
                }
                for ((offset, _), value) in images.iter().zip(results) {
                    self.builder
                        .ins()
                        .store(flags(), *value, slot, *offset as i32);
                }
                Ok(slot)
            }
        }
    }

    #[allow(clippy::too_many_arguments)] // the argument, its plan, and the call state
    fn marshal_foreign_argument(
        &mut self,
        parameter: &l::ForeignParameter,
        plan: &ParameterPlan,
        value: RV,
        array_snapshot: Option<(Value, Value)>,
        signature: &mut Signature,
        arguments: &mut Vec<Value>,
        writebacks: &mut Vec<BoundaryPtrWriteback>,
        pos: &Pos,
    ) -> Result<(), String> {
        match plan {
            ParameterPlan::FixedArray(array) => {
                // compiler.md §324 rule 5: LIR gives the storage address.
                let source = self.expect_scalar(value)?;
                let address = if let Some(pointer) = &array.element {
                    match pointer.pass {
                        PointerPass::ScriptMemory => {
                            let stride = self.ml.layouts.class(pointer.class.0)?.size;
                            for index in 0..array.kind.length {
                                let element = self
                                    .address_offset(source, i64::from(index) * i64::from(stride));
                                self.snapshot_script_pointer(pointer, element, pos)?;
                            }
                            source
                        }
                        PointerPass::Cycle => {
                            return Err(struct_cycle(
                                &self.ml.lir.classes[pointer.class.0].source_name,
                            ))
                        }
                        PointerPass::ScratchWrittenBack | PointerPass::ScratchReadOnly => {
                            let (_, size, align) = self.boundary_c_layout(pointer.class.0)?;
                            let stride = self.ml.layouts.class(pointer.class.0)?.size;
                            let bytes = size
                                .checked_mul(array.kind.length)
                                .ok_or_else(|| internal("fixed array scratch size overflow"))?;
                            let scratch = self.stack_slot(bytes.max(1), align);
                            self.zero_bytes(scratch, bytes, align);
                            let target = pointer
                                .target
                                .as_ref()
                                .ok_or_else(|| internal("fixed array element has no build plan"))?;
                            for index in 0..array.kind.length {
                                let from = self
                                    .address_offset(source, i64::from(index) * i64::from(stride));
                                let to = self
                                    .address_offset(scratch, i64::from(index) * i64::from(size));
                                self.populate_boundary_value(target, from, to, pos)?;
                                if let Some(plan) = &pointer.write_back {
                                    let snapshot = self.stack_slot(size, align);
                                    self.copy_bytes(snapshot, to, size, align);
                                    let original = self.capture_input_arrays(plan, from)?;
                                    writebacks.push(BoundaryPtrWriteback {
                                        plan: plan.clone(),
                                        source: from,
                                        scratch: to,
                                        snapshot,
                                        original,
                                    });
                                }
                            }
                            scratch
                        }
                    }
                } else {
                    source
                };
                self.push_foreign_argument(signature, arguments, types::I64, address);
                Ok(())
            }
            ParameterPlan::Value => {
                self.marshal_foreign_value(parameter, value, signature, arguments)
            }
            ParameterPlan::StringView => {
                let handle = self.expect_scalar(value)?;
                self.keep_foreign_storage(handle, false)?;
                let data = self
                    .call_runtime(self.ml.rt.str_data, &[self.ctx, handle], false)?
                    .ok_or_else(|| internal("foreign string data is missing"))?;
                let length = self
                    .call_runtime(self.ml.rt.str_len, &[self.ctx, handle], false)?
                    .ok_or_else(|| internal("foreign string length is missing"))?;
                let length = self.builder.ins().uextend(types::I64, length);
                let slot = self.stack_slot(16, 8);
                self.builder.ins().store(flags(), data, slot, 0);
                self.builder.ins().store(flags(), length, slot, 8);
                self.push_boundary_aggregate(
                    signature,
                    arguments,
                    slot,
                    16,
                    8,
                    &BoundaryLeaves::descriptor(),
                )
            }
            ParameterPlan::Pair(pair) => {
                let (data, length) =
                    array_snapshot.ok_or_else(|| internal("foreign array snapshot is missing"))?;
                let count = self.builder.ins().uextend(types::I64, length);
                if let Some(watch) = &pair.watch {
                    self.watch_memory(watch, &parameter.source_name, data, count, true, pos)?;
                }
                let data = match &pair.elements {
                    Some(elements) => self.marshal_boundary_array(elements, data, length, pos)?,
                    None => data,
                };
                match &parameter.foreign_provenance {
                    Some(l::ForeignTypeProvenance::Descriptor { .. }) => {
                        let slot = self.stack_slot(16, 8);
                        self.builder.ins().store(flags(), data, slot, 0);
                        self.builder.ins().store(flags(), count, slot, 8);
                        self.push_boundary_aggregate(
                            signature,
                            arguments,
                            slot,
                            16,
                            8,
                            &BoundaryLeaves::descriptor(),
                        )
                    }
                    Some(l::ForeignTypeProvenance::ScalarPair { .. }) => {
                        self.push_foreign_argument(signature, arguments, types::I64, count);
                        self.push_foreign_argument(signature, arguments, types::I64, data);
                        Ok(())
                    }
                    provenance => Err(internal(format!(
                        "foreign array parameter `{}` has incompatible provenance {provenance:?}",
                        parameter.source_name
                    ))),
                }
            }
            ParameterPlan::ByValue(structure) => {
                let address = self.expect_aggregate(value)?;
                self.marshal_boundary_struct(structure, address, signature, arguments, pos)
            }
            ParameterPlan::Pointer(pointer) => {
                let source = self.boundary_pointer_value(value)?;
                self.keep_foreign_storage(source, false)?;
                match pointer.pass {
                    PointerPass::ScriptMemory => {
                        self.snapshot_script_pointer(pointer, source, pos)?;
                        self.push_foreign_argument(signature, arguments, types::I64, source);
                    }
                    PointerPass::ScratchWrittenBack | PointerPass::ScratchReadOnly => {
                        let (address, writeback) =
                            self.marshal_boundary_pointer(pointer, source, pos)?;
                        self.push_foreign_argument(signature, arguments, types::I64, address);
                        writebacks.extend(writeback);
                    }
                    PointerPass::Cycle => {
                        return Err(struct_cycle(
                            &self.ml.lir.classes[pointer.class.0].source_name,
                        ));
                    }
                }
                Ok(())
            }
            other => Err(internal(format!(
                "foreign parameter `{}` has the plan {other:?}",
                parameter.source_name
            ))),
        }
    }

    /// Passes a scalar, an enum, a wire alias, or a handle.
    fn marshal_foreign_value(
        &mut self,
        parameter: &l::ForeignParameter,
        value: RV,
        signature: &mut Signature,
        arguments: &mut Vec<Value>,
    ) -> Result<(), String> {
        match &parameter.ty {
            Type::StringAlias(alias) => {
                let definition = self
                    .ml
                    .lir
                    .string_aliases
                    .get(alias.0)
                    .ok_or_else(|| internal("wire alias is missing"))?;
                if definition.wire_values.is_none() {
                    return Err(internal("plain string alias reached a foreign parameter"));
                }
                let value = self.expect_scalar(value)?;
                self.push_foreign_argument(signature, arguments, types::I32, value);
                Ok(())
            }
            ty => match self.ml.layouts.repr(ty)? {
                Repr::None => Ok(()),
                Repr::Scalar(repr) => {
                    let mut value = self.expect_scalar(value)?;
                    let native = crate::layout::native_boundary_type(ty).unwrap_or(repr);
                    if subscript_compiler::types::boundary_kind(ty)
                        .is_some_and(|kind| kind.leaf == subscript_boundary::Leaf::Half)
                    {
                        value = self.builder.ins().bitcast(
                            native,
                            cranelift_codegen::ir::MemFlags::new(),
                            value,
                        );
                    }
                    let parameter = AbiParam::new(native);
                    let parameter = match subscript_compiler::types::boundary_kind(ty)
                        .map(|kind| kind.extension)
                    {
                        Some(subscript_boundary::Extension::Signed) => parameter.sext(),
                        Some(subscript_boundary::Extension::Unsigned) => parameter.uext(),
                        _ => parameter,
                    };
                    signature.params.push(parameter);
                    arguments.push(value);
                    Ok(())
                }
                other => Err(internal(format!(
                    "foreign parameter `{}` has representation {other:?}",
                    parameter.source_name
                ))),
            },
        }
    }

    pub(super) fn stabilize_boundary_return_value(
        &mut self,
        class: usize,
        source: Value,
    ) -> Result<(), String> {
        self.stabilize_boundary_return_value_inner(class, source, &mut HashSet::new())
    }

    fn stabilize_boundary_return_value_inner(
        &mut self,
        class: usize,
        source: Value,
        visiting: &mut HashSet<usize>,
    ) -> Result<(), String> {
        if !visiting.insert(class) {
            return Ok(());
        }
        let definition = self
            .ml
            .lir
            .classes
            .get(class)
            .cloned()
            .ok_or_else(|| internal(format!("boundary return class {class} is missing")))?;
        let layout = self.ml.layouts.class(class)?.clone();
        for (index, field) in definition.fields.iter().enumerate() {
            let offset = *layout
                .field_offsets
                .get(index)
                .ok_or_else(|| internal("boundary return field offset is missing"))?
                as i32;
            if self.boundary_pointer_class(&field.ty).is_some() {
                // The field already owns a Context-managed box. Its payload
                // does not depend on the returning activation.
                continue;
            }
            if let Type::Class(inner) = &field.ty {
                if self.is_value_class(&field.ty) {
                    let nested = self.address_offset(source, i64::from(offset));
                    self.stabilize_boundary_return_value_inner(inner.0, nested, visiting)?;
                    continue;
                }
            }
            if let Type::Array(element) = &field.ty {
                let Type::Class(element_class) = &**element else {
                    continue;
                };
                if !self.is_value_class(element) {
                    continue;
                }
                let handle = self.builder.ins().load(types::I64, flags(), source, offset);
                let length = self
                    .call_runtime(self.ml.rt.array_len, &[self.ctx, handle], false)?
                    .ok_or_else(|| internal("boundary return array length has no result"))?;
                let data = self
                    .call_runtime(self.ml.rt.array_data, &[self.ctx, handle], false)?
                    .ok_or_else(|| internal("boundary return array data has no result"))?;
                let stride = self.ml.layouts.stride(element)?;
                let condition = self.builder.create_block();
                let body = self.builder.create_block();
                let done = self.builder.create_block();
                self.builder.append_block_param(condition, types::I32);
                let zero = self.iconst(types::I32, 0);
                self.builder.ins().jump(condition, &[BlockArg::Value(zero)]);
                self.builder.switch_to_block(condition);
                let item = self.builder.block_params(condition)[0];
                let more = self.builder.ins().icmp(IntCC::SignedLessThan, item, length);
                self.builder.ins().brif(more, body, &[], done, &[]);
                self.builder.switch_to_block(body);
                let item64 = self.builder.ins().uextend(types::I64, item);
                let byte_offset = self.builder.ins().imul_imm(item64, i64::from(stride));
                let element_address = self.builder.ins().iadd(data, byte_offset);
                self.stabilize_boundary_return_value_inner(
                    element_class.0,
                    element_address,
                    visiting,
                )?;
                let next = self.builder.ins().iadd_imm(item, 1);
                self.builder.ins().jump(condition, &[BlockArg::Value(next)]);
                self.builder.switch_to_block(done);
            }
        }
        visiting.remove(&class);
        Ok(())
    }

    /// Passes the target of a struct-pointer parameter as a scratch copy,
    /// as `plan` says. A written-back copy carries a snapshot of the bytes
    /// that the call put in the scratch struct (§187 rule 7).
    fn marshal_boundary_pointer(
        &mut self,
        plan: &PointerPlan,
        source: Value,
        pos: &Pos,
    ) -> Result<(Value, Option<BoundaryPtrWriteback>), String> {
        let class = plan.class.0;
        let written_back = plan.pass == PointerPass::ScratchWrittenBack;
        let target = plan
            .target
            .as_ref()
            .ok_or_else(|| internal("a scratch pointer has no target plan"))?;
        let (_, size, align) = self.boundary_c_layout(class)?;
        let scratch = self.stack_slot(size, align);
        self.zero_bytes(scratch, size, align);
        let snapshot = if written_back {
            Some(self.stack_slot(size, align))
        } else {
            None
        };
        let nonnull = self.builder.ins().icmp_imm(IntCC::NotEqual, source, 0);
        let populate = self.builder.create_block();
        let ready = self.builder.create_block();
        self.builder.append_block_param(ready, types::I64);
        let no_original = self.iconst(types::I64, 0);
        self.builder.ins().brif(
            nonnull,
            populate,
            &[],
            ready,
            &[BlockArg::Value(no_original)],
        );
        self.builder.switch_to_block(populate);
        let original = if let Some(plan) = &plan.write_back {
            self.capture_input_arrays(plan, source)?
        } else {
            self.iconst(types::I64, 0)
        };
        self.populate_boundary_value(target, source, scratch, pos)?;
        if let Some(snapshot) = snapshot {
            self.copy_bytes(snapshot, scratch, size, align);
        }
        self.builder.ins().jump(ready, &[BlockArg::Value(original)]);
        self.builder.switch_to_block(ready);
        let original = self.builder.block_params(ready)[0];
        let null = self.iconst(types::I64, 0);
        let pointer = self.builder.ins().select(nonnull, scratch, null);
        let writeback = match snapshot {
            Some(snapshot) => Some(BoundaryPtrWriteback {
                plan: plan
                    .write_back
                    .clone()
                    .ok_or_else(|| internal("a written-back target has no write-back plan"))?,
                source,
                scratch,
                snapshot,
                original,
            }),
            None => None,
        };
        Ok((pointer, writeback))
    }

    /// Builds the scratch struct of `plan` at `destination` from the script
    /// struct at `source`, member by member as the plan says.
    fn populate_boundary_value(
        &mut self,
        plan: &StructPlan,
        source: Value,
        destination: Value,
        pos: &Pos,
    ) -> Result<(), String> {
        let class = plan.class.0;
        let definition = self
            .ml
            .lir
            .classes
            .get(class)
            .cloned()
            .ok_or_else(|| internal(format!("boundary class {class} is missing")))?;
        match plan.pass {
            StructPass::Scratch => {}
            StructPass::Cycle => return Err(struct_cycle(&definition.source_name)),
            StructPass::Bytes => {
                return Err(internal(format!(
                    "boundary struct `{}` copies its bytes and has no member build",
                    definition.source_name
                )))
            }
        }
        let language_layout = self.ml.layouts.class(class)?.clone();
        let (c_offsets, _, _) = self.boundary_c_layout(class)?;
        for member in &plan.members {
            let index = member.field;
            let field = definition
                .fields
                .get(index)
                .ok_or_else(|| internal("a boundary plan member has no field"))?;
            let language_offset = language_layout.field_offsets[index] as i32;
            let c_offset = c_offsets[index] as i32;
            match &member.crossing {
                MemberCrossing::Callback(callback) => {
                    let code =
                        self.builder
                            .ins()
                            .load(types::I64, flags(), source, language_offset);
                    let environment =
                        self.builder
                            .ins()
                            .load(types::I64, flags(), source, language_offset + 8);
                    // §111 rule 2: the plan reads the lifetime off the class.
                    // It never derives it from the source name.
                    let explicit = callback.explicit;
                    let trampoline_id = if explicit {
                        self.ml.rt.cb_registration_trampoline
                    } else {
                        self.ml.rt.cb_trampoline
                    };
                    let trampoline = self
                        .ml
                        .module
                        .declare_func_in_func(trampoline_id, self.builder.func);
                    let trampoline = self.builder.ins().func_addr(types::I64, trampoline);
                    self.builder
                        .ins()
                        .store(flags(), trampoline, destination, c_offset);
                    let first_offset = *language_layout
                        .field_offsets
                        .get(callback.userdata)
                        .ok_or_else(|| internal("boundary callback has no userdata field"))?
                        as i32;
                    let userdata =
                        self.builder
                            .ins()
                            .load(types::I64, flags(), source, first_offset);
                    let userdata2 = match callback.second {
                        Some(second) => {
                            let offset = language_layout.field_offsets[second] as i32;
                            self.builder.ins().load(types::I64, flags(), source, offset)
                        }
                        None => self.iconst(types::I64, 0),
                    };
                    // §111 rule 4: an explicit-lifetime crossing creates one
                    // registration; every other crossing binds as before.
                    let crossing = if explicit {
                        self.ml.rt.cb_register
                    } else {
                        self.ml.rt.cb_bind
                    };
                    let binding = self
                        .call_runtime(
                            crossing,
                            &[self.ctx, code, environment, userdata, userdata2],
                            false,
                        )?
                        .ok_or_else(|| internal("callback binding has no result"))?;
                    self.builder.ins().store(
                        flags(),
                        binding,
                        destination,
                        c_offsets[callback.userdata] as i32,
                    );
                    if let Some(second) = callback.second {
                        let zero = self.iconst(types::I64, 0);
                        self.builder.ins().store(
                            flags(),
                            zero,
                            destination,
                            c_offsets[second] as i32,
                        );
                    }
                }
                MemberCrossing::StringView => {
                    let handle =
                        self.builder
                            .ins()
                            .load(types::I64, flags(), source, language_offset);
                    self.keep_foreign_storage(handle, false)?;
                    let data = self
                        .call_runtime(self.ml.rt.str_data, &[self.ctx, handle], false)?
                        .ok_or_else(|| internal("boundary string data is missing"))?;
                    let length = self
                        .call_runtime(self.ml.rt.str_len, &[self.ctx, handle], false)?
                        .ok_or_else(|| internal("boundary string length is missing"))?;
                    let length = self.builder.ins().uextend(types::I64, length);
                    self.builder
                        .ins()
                        .store(flags(), data, destination, c_offset);
                    self.builder
                        .ins()
                        .store(flags(), length, destination, c_offset + 8);
                }
                MemberCrossing::Pair(pair) => {
                    let handle =
                        self.builder
                            .ins()
                            .load(types::I64, flags(), source, language_offset);
                    self.keep_foreign_storage(handle, pair.elements.is_none())?;
                    let length = self
                        .call_runtime(self.ml.rt.array_len, &[self.ctx, handle], false)?
                        .ok_or_else(|| internal("boundary array length is missing"))?;
                    let count = self.builder.ins().uextend(types::I64, length);
                    let source_data = self
                        .call_runtime(self.ml.rt.array_data, &[self.ctx, handle], false)?
                        .ok_or_else(|| internal("boundary array data is missing"))?;
                    if let Some(watch) = &pair.watch {
                        let name = pair.path.clone();
                        self.watch_memory(watch, &name, source_data, count, true, pos)?;
                    }
                    let data = match &pair.elements {
                        Some(elements) => {
                            self.marshal_boundary_array(elements, source_data, length, pos)?
                        }
                        None => source_data,
                    };
                    let count_offset = if pair.pointer_first {
                        c_offset + 8
                    } else {
                        c_offset
                    };
                    let pointer_offset = if pair.pointer_first {
                        c_offset
                    } else {
                        c_offset + 8
                    };
                    self.builder
                        .ins()
                        .store(flags(), count, destination, count_offset);
                    self.builder
                        .ins()
                        .store(flags(), data, destination, pointer_offset);
                }
                MemberCrossing::Pointer(pointer) => {
                    let source_pointer =
                        self.builder
                            .ins()
                            .load(types::I64, flags(), source, language_offset);
                    self.keep_foreign_storage(source_pointer, false)?;
                    // The populated struct is a scratch struct. The copy-back
                    // keeps the script link, and the call writes back the
                    // scratch copy of a non-`const` target (§187 rule 7).
                    let target = match pointer.pass {
                        PointerPass::ScriptMemory => {
                            self.snapshot_script_pointer(pointer, source_pointer, pos)?;
                            source_pointer
                        }
                        PointerPass::ScratchWrittenBack | PointerPass::ScratchReadOnly => {
                            self.scratch_target(pointer, source_pointer, pos)?
                        }
                        PointerPass::Cycle => {
                            return Err(struct_cycle(
                                &self.ml.lir.classes[pointer.class.0].source_name,
                            ));
                        }
                    };
                    self.builder
                        .ins()
                        .store(flags(), target, destination, c_offset);
                }
                MemberCrossing::Embedded(nested) => {
                    let source = self.address_offset(source, i64::from(language_offset));
                    let destination = self.address_offset(destination, i64::from(c_offset));
                    match nested.pass {
                        StructPass::Scratch => {
                            self.populate_boundary_value(nested, source, destination, pos)?
                        }
                        StructPass::Bytes => {
                            if let Some(watch) = &nested.watch {
                                let name = nested.path.clone();
                                let count = self.iconst(types::I64, 1);
                                self.watch_memory(watch, &name, source, count, false, pos)?;
                            }
                            let layout = self.ml.layouts.class(nested.class.0)?.clone();
                            self.copy_bytes(destination, source, layout.size, layout.align);
                        }
                        StructPass::Cycle => {
                            return Err(struct_cycle(
                                &self.ml.lir.classes[nested.class.0].source_name,
                            ));
                        }
                    }
                }
                // §187 rule 13: a fixed array of scalars copies as bytes.
                MemberCrossing::FixedBytes => {
                    let (size, align) = self.boundary_c_field(&field.ty)?;
                    let from = self.address_offset(source, i64::from(language_offset));
                    let to = self.address_offset(destination, i64::from(c_offset));
                    self.copy_bytes(to, from, size, align);
                }
                MemberCrossing::Bytes => {
                    let value = self.load_data(&field.ty, source, language_offset)?;
                    let value = self.expect_scalar(value)?;
                    self.builder
                        .ins()
                        .store(flags(), value, destination, c_offset);
                }
                MemberCrossing::FixedArray(elements) => {
                    for (index, nested) in elements.iter().enumerate() {
                        let language = self.ml.layouts.class(nested.class.0)?.clone();
                        let (_, c_size, _) = self.boundary_c_layout(nested.class.0)?;
                        let from = self.address_offset(
                            source,
                            i64::from(language_offset) + index as i64 * i64::from(language.size),
                        );
                        let to = self.address_offset(
                            destination,
                            i64::from(c_offset) + index as i64 * i64::from(c_size),
                        );
                        match nested.pass {
                            StructPass::Scratch => {
                                self.populate_boundary_value(nested, from, to, pos)?
                            }
                            StructPass::Bytes => {
                                if let Some(watch) = &nested.watch {
                                    let count = self.iconst(types::I64, 1);
                                    self.watch_memory(
                                        watch,
                                        &nested.path,
                                        from,
                                        count,
                                        false,
                                        pos,
                                    )?;
                                }
                                self.copy_bytes(to, from, language.size, language.align);
                            }
                            StructPass::Cycle => {
                                return Err(struct_cycle(
                                    &self.ml.lir.classes[nested.class.0].source_name,
                                ))
                            }
                        }
                    }
                }
                MemberCrossing::NotLowered(NotLowered::CallbackWithoutUserdata) => {
                    return Err(internal("boundary callback has no userdata field"));
                }
                other => {
                    return Err(internal(format!(
                        "boundary field `{}.{}` has the plan {other:?}",
                        definition.source_name, field.source_name
                    )))
                }
            }
        }
        Ok(())
    }

    /// The scratch copy of the script struct at `source` that `plan`
    /// targets, or null for a null `source`. A written-back copy holds its
    /// snapshot after the scratch struct, and stores `source` and the copy
    /// in a stack slot of the call, which the call writes back (§187 rule
    /// 7).
    fn scratch_target(
        &mut self,
        plan: &PointerPlan,
        source: Value,
        pos: &Pos,
    ) -> Result<Value, String> {
        let class = plan.class.0;
        let target = plan
            .target
            .as_ref()
            .ok_or_else(|| internal("a scratch pointer has no target plan"))?;
        let written_back = plan.pass == PointerPass::ScratchWrittenBack;
        let slot = if written_back {
            let write_back = plan
                .write_back
                .clone()
                .ok_or_else(|| internal("a written-back target has no write-back plan"))?;
            let targets = self
                .boundary_targets
                .as_mut()
                .ok_or_else(|| internal("a written-back target has no call"))?;
            if targets.elements != 0 {
                return Err(written_back_in_elements(
                    &self.ml.lir.classes[class].source_name,
                ));
            }
            let slot = self.builder.create_sized_stack_slot(StackSlotData::new(
                StackSlotKind::ExplicitSlot,
                32,
                3,
            ));
            self.boundary_targets
                .as_mut()
                .ok_or_else(|| internal("a written-back target has no call"))?
                .slots
                .push((write_back, slot));
            Some(slot)
        } else {
            None
        };
        let done = self.builder.create_block();
        self.builder.append_block_param(done, types::I64);
        let populate = self.builder.create_block();
        let null = self.iconst(types::I64, 0);
        let nonnull = self.builder.ins().icmp_imm(IntCC::NotEqual, source, 0);
        self.builder
            .ins()
            .brif(nonnull, populate, &[], done, &[BlockArg::Value(null)]);
        self.builder.switch_to_block(populate);
        let (_, size, align) = self.boundary_c_layout(class)?;
        let copies = if written_back { 2 } else { 1 };
        let bytes = self.iconst(types::I64, i64::from(size) * copies);
        let position = self.position_id(pos);
        let position = self.iconst(types::I32, position);
        let scratch = self
            .call_runtime(
                self.ml.rt.boundary_scratch_alloc,
                &[self.ctx, bytes, position],
                false,
            )?
            .ok_or_else(|| internal("boundary scratch target is missing"))?;
        self.scratch_allocation_check()?;
        self.populate_boundary_value(target, source, scratch, pos)?;
        if let Some(slot) = slot {
            let snapshot = self.address_offset(scratch, i64::from(size));
            self.copy_bytes(snapshot, scratch, size, align);
            self.builder.ins().stack_store(source, slot, 0);
            self.builder.ins().stack_store(scratch, slot, 8);
            self.builder.ins().stack_store(snapshot, slot, 16);
            let plan = plan
                .write_back
                .as_ref()
                .ok_or_else(|| internal("target has no write-back plan"))?;
            let original = self.capture_input_arrays(plan, source)?;
            self.builder.ins().stack_store(original, slot, 24);
        }
        self.builder.ins().jump(done, &[BlockArg::Value(scratch)]);
        self.builder.switch_to_block(done);
        Ok(self.builder.block_params(done)[0])
    }

    /// Builds a scratch array of the `length` script elements at `source`,
    /// which the call passes as `plan` says. The binder and the checker
    /// reject a pair whose elements the call writes back (§187 rule 11), so
    /// the pass is [`PointerPass::ScratchReadOnly`].
    fn marshal_boundary_array(
        &mut self,
        plan: &ElementsPlan,
        source: Value,
        length: Value,
        pos: &Pos,
    ) -> Result<Value, String> {
        let element_class = plan.class.0;
        match plan.pass {
            PointerPass::ScratchReadOnly => {}
            PointerPass::ScratchWrittenBack => {
                return Err(written_back_elements(
                    &self.ml.lir.classes[element_class].source_name,
                ))
            }
            PointerPass::Cycle => {
                return Err(struct_cycle(
                    &self.ml.lir.classes[element_class].source_name,
                ))
            }
            PointerPass::ScriptMemory => {
                return Err(internal(
                    "the elements of a pair copy their bytes and need no scratch array",
                ))
            }
        }
        let element = plan
            .element
            .as_ref()
            .ok_or_else(|| internal("a scratch array has no element plan"))?;
        let language_layout = self.ml.layouts.class(element_class)?.clone();
        let (_, c_size, _) = self.boundary_c_layout(element_class)?;
        let slots = crate::lower::receive::input_slots(self.ml.lir, &self.ml.layouts, plan.class)?;
        let extra = if slots.is_empty() {
            0
        } else {
            language_layout.size
        };
        let allocation_stride = c_size
            .checked_add(extra)
            .ok_or_else(|| internal("input snapshot stride overflow"))?;
        let length64 = self.builder.ins().uextend(types::I64, length);
        let bytes = self
            .builder
            .ins()
            .imul_imm(length64, i64::from(allocation_stride));
        let position = self.position_id(pos);
        let position = self.iconst(types::I32, position);
        let scratch = self
            .call_runtime(
                self.ml.rt.boundary_scratch_alloc,
                &[self.ctx, bytes, position],
                false,
            )?
            .ok_or_else(|| internal("boundary array scratch is missing"))?;
        self.scratch_allocation_check()?;
        let condition = self.builder.create_block();
        let body = self.builder.create_block();
        let done = self.builder.create_block();
        self.builder.append_block_param(condition, types::I32);
        let zero = self.iconst(types::I32, 0);
        self.builder.ins().jump(condition, &[BlockArg::Value(zero)]);
        self.builder.switch_to_block(condition);
        let index = self.builder.block_params(condition)[0];
        let more = self
            .builder
            .ins()
            .icmp(IntCC::SignedLessThan, index, length);
        self.builder.ins().brif(more, body, &[], done, &[]);
        self.builder.switch_to_block(body);
        let index64 = self.builder.ins().uextend(types::I64, index);
        let source_offset = self
            .builder
            .ins()
            .imul_imm(index64, i64::from(language_layout.size));
        let destination_offset = self.builder.ins().imul_imm(index64, i64::from(c_size));
        let source_element = self.builder.ins().iadd(source, source_offset);
        let destination_element = self.builder.ins().iadd(scratch, destination_offset);
        // §187 rule 11: no build inside the loop writes back a target.
        self.element_depth(1)?;
        let populated =
            self.populate_boundary_value(element, source_element, destination_element, pos);
        self.element_depth(-1)?;
        populated?;
        if !slots.is_empty() {
            let c_bytes = self.builder.ins().imul_imm(length64, i64::from(c_size));
            let original = self.builder.ins().iadd(scratch, c_bytes);
            let original = self.builder.ins().iadd(original, source_offset);
            for (offset, size) in slots {
                let from = self.address_offset(source_element, i64::from(offset));
                let to = self.address_offset(original, i64::from(offset));
                self.copy_bytes(to, from, size, 1);
            }
        }
        let next = self.builder.ins().iadd_imm(index, 1);
        self.builder.ins().jump(condition, &[BlockArg::Value(next)]);
        self.builder.switch_to_block(done);
        Ok(scratch)
    }

    /// Moves the element-loop depth of the call by `step`.
    fn element_depth(&mut self, step: i32) -> Result<(), String> {
        let targets = self
            .boundary_targets
            .as_mut()
            .ok_or_else(|| internal("a scratch array has no call"))?;
        targets.elements = targets
            .elements
            .checked_add_signed(step)
            .ok_or_else(|| internal("element-loop depth"))?;
        Ok(())
    }

    /// Writes back each target of `targets` after the call, the last one
    /// built first. The start of the build nulls each stack slot, so a
    /// target that the build did not reach (a null link) writes nothing.
    fn write_back_boundary_targets(
        &mut self,
        targets: &BoundaryTargets,
        pos: &Pos,
        callee: &str,
    ) -> Result<(), String> {
        if targets.slots.is_empty() {
            return Ok(());
        }
        {
            use cranelift_codegen::cursor::{Cursor, FuncCursor};
            let mut cursor =
                FuncCursor::new(self.builder.func).at_first_insertion_point(targets.start);
            let null = cursor.ins().iconst(types::I64, 0);
            for (_, slot) in &targets.slots {
                cursor.ins().stack_store(null, *slot, 0);
            }
        }
        for (plan, slot) in targets.slots.iter().rev() {
            let source = self.builder.ins().stack_load(types::I64, *slot, 0);
            let scratch = self.builder.ins().stack_load(types::I64, *slot, 8);
            let snapshot = self.builder.ins().stack_load(types::I64, *slot, 16);
            let original = self.builder.ins().stack_load(types::I64, *slot, 24);
            self.write_back_boundary_pointer(
                BoundaryPtrWriteback {
                    plan: plan.clone(),
                    source,
                    scratch,
                    snapshot,
                    original,
                },
                pos,
                callee,
            )?;
        }
        Ok(())
    }

    /// Writes back the members of one scratch struct that C changed (§187
    /// rules 6 and 7): each member that the write-back plan names is
    /// written only when its scratch bytes differ from the snapshot that
    /// the call took after it built the struct. A script write that a
    /// callback makes during the call stays when C leaves the member
    /// unchanged.
    fn write_back_boundary_pointer(
        &mut self,
        writeback: BoundaryPtrWriteback,
        pos: &Pos,
        callee: &str,
    ) -> Result<(), String> {
        let class = writeback.plan.class.0;
        let definition = self
            .ml
            .lir
            .classes
            .get(class)
            .cloned()
            .ok_or_else(|| internal(format!("boundary class {class} is missing")))?;
        let language_layout = self.ml.layouts.class(class)?.clone();
        let (c_offsets, _, _) = self.boundary_c_layout(class)?;
        let nonnull = self
            .builder
            .ins()
            .icmp_imm(IntCC::NotEqual, writeback.source, 0);
        let copy = self.builder.create_block();
        let done = self.builder.create_block();
        self.builder.ins().brif(nonnull, copy, &[], done, &[]);
        self.builder.switch_to_block(copy);
        for member in &writeback.plan.members {
            let index = member.field;
            let field = definition
                .fields
                .get(index)
                .ok_or_else(|| internal("a write-back plan member has no field"))?;
            let language_offset = language_layout.field_offsets[index] as i32;
            let c_offset = c_offsets[index] as i32;
            match &member.write {
                WriteBack::FixedArrayBytes { class, length } => {
                    let layout = self.ml.layouts.class(class.0)?.clone();
                    for index in 0..*length {
                        let at = c_offset + (index * layout.size) as i32;
                        let changed = self.bytes_differ(
                            writeback.scratch,
                            writeback.snapshot,
                            at,
                            layout.size,
                        );
                        let copy = self.builder.create_block();
                        let kept = self.builder.create_block();
                        self.builder.ins().brif(changed, copy, &[], kept, &[]);
                        self.builder.switch_to_block(copy);
                        let from = self.address_offset(writeback.scratch, i64::from(at));
                        let to = self.address_offset(
                            writeback.source,
                            i64::from(language_offset) + i64::from(index * layout.size),
                        );
                        self.copy_bytes(to, from, layout.size, layout.align);
                        self.builder.ins().jump(kept, &[]);
                        self.builder.switch_to_block(kept);
                    }
                    continue;
                }
                WriteBack::FixedArray(elements) => {
                    for (index, nested) in elements.iter().enumerate() {
                        let language = self.ml.layouts.class(nested.class.0)?.clone();
                        let (_, c_size, _) = self.boundary_c_layout(nested.class.0)?;
                        let c_at = i64::from(c_offset) + index as i64 * i64::from(c_size);
                        let language_at =
                            i64::from(language_offset) + index as i64 * i64::from(language.size);
                        let scratch = self.address_offset(writeback.scratch, c_at);
                        let snapshot = self.address_offset(writeback.snapshot, c_at);
                        let source = self.address_offset(writeback.source, language_at);
                        let original = self.address_offset(writeback.original, language_at);
                        self.write_back_boundary_pointer(
                            BoundaryPtrWriteback {
                                plan: nested.clone(),
                                source,
                                scratch,
                                snapshot,
                                original,
                            },
                            pos,
                            callee,
                        )?;
                    }
                    continue;
                }
                WriteBack::Embedded(nested) => {
                    let scratch = self.address_offset(writeback.scratch, i64::from(c_offset));
                    let snapshot = self.address_offset(writeback.snapshot, i64::from(c_offset));
                    let source = self.address_offset(writeback.source, i64::from(language_offset));
                    let original =
                        self.address_offset(writeback.original, i64::from(language_offset));
                    self.write_back_boundary_pointer(
                        BoundaryPtrWriteback {
                            plan: nested.clone(),
                            source,
                            scratch,
                            snapshot,
                            original,
                        },
                        pos,
                        callee,
                    )?;
                    continue;
                }
                WriteBack::Cycle(nested) => {
                    return Err(struct_cycle(&self.ml.lir.classes[nested.0].source_name));
                }
                _ => {}
            }
            let (c_size, _) = self.boundary_c_field(&field.ty)?;
            let changed =
                self.bytes_differ(writeback.scratch, writeback.snapshot, c_offset, c_size);
            let write = self.builder.create_block();
            let kept = self.builder.create_block();
            self.builder.ins().brif(changed, write, &[], kept, &[]);
            self.builder.switch_to_block(write);
            match &member.write {
                WriteBack::Pair { .. } | WriteBack::Pointer { .. } => {
                    let scratch = self.address_offset(writeback.scratch, i64::from(c_offset));
                    let destination =
                        self.address_offset(writeback.source, i64::from(language_offset));
                    let label = format!("{callee}.{}.{}", writeback.plan.path, field.source_name);
                    let snapshot = self.address_offset(writeback.snapshot, i64::from(c_offset));
                    let original =
                        self.address_offset(writeback.original, i64::from(language_offset));
                    self.receive_member(
                        &member.write,
                        (scratch, snapshot, original),
                        destination,
                        &label,
                        pos,
                    )?;
                }
                WriteBack::StringView => {
                    // A view that C left as the call built it keeps the
                    // script string: the copy-back allocates only for a
                    // view that C wrote.
                    let data =
                        self.builder
                            .ins()
                            .load(types::I64, flags(), writeback.scratch, c_offset);
                    let length = self.builder.ins().load(
                        types::I64,
                        flags(),
                        writeback.scratch,
                        c_offset + 8,
                    );
                    let position = self.position_id(pos);
                    let position = self.iconst(types::I32, position);
                    let handle = self
                        .call_runtime(
                            self.ml.rt.str_from_view,
                            &[self.ctx, data, length, position],
                            false,
                        )?
                        .ok_or_else(|| internal("boundary string writeback has no result"))?;
                    self.builder
                        .ins()
                        .store(flags(), handle, writeback.source, language_offset);
                }
                WriteBack::EmbeddedBytes(inner) => {
                    let layout = self.ml.layouts.class(inner.0)?.clone();
                    let source = self.address_offset(writeback.scratch, i64::from(c_offset));
                    let destination =
                        self.address_offset(writeback.source, i64::from(language_offset));
                    self.copy_bytes(destination, source, layout.size, layout.align);
                }
                WriteBack::FixedBytes => {
                    let from = self.address_offset(writeback.scratch, i64::from(c_offset));
                    let to = self.address_offset(writeback.source, i64::from(language_offset));
                    let (_, align) = self.boundary_c_field(&field.ty)?;
                    self.copy_bytes(to, from, c_size, align);
                }
                WriteBack::Bytes => {
                    let ty = &field.ty;
                    let Repr::Scalar(repr) = self.ml.layouts.repr(ty)? else {
                        return Err(internal(format!(
                            "boundary field `{}` cannot be written back",
                            field.source_name
                        )));
                    };
                    let value = self
                        .builder
                        .ins()
                        .load(repr, flags(), writeback.scratch, c_offset);
                    self.store_data(ty, writeback.source, language_offset, RV::Scalar(value))?;
                }
                other => return Err(internal(format!("boundary write-back plan {other:?}"))),
            }
            self.builder.ins().jump(kept, &[]);
            self.builder.switch_to_block(kept);
        }
        self.builder.ins().jump(done, &[]);
        self.builder.switch_to_block(done);
        Ok(())
    }

    /// True (an `i8`) when the `size` bytes at `offset` of `left` and of
    /// `right` differ. The compare reads eight, four, two, and one bytes at
    /// a time and needs no alignment.
    fn bytes_differ(&mut self, left: Value, right: Value, offset: i32, size: u32) -> Value {
        let mut differ = self.iconst(types::I64, 0);
        let mut done = 0u32;
        for (width, ty) in [
            (8u32, types::I64),
            (4, types::I32),
            (2, types::I16),
            (1, types::I8),
        ] {
            while size - done >= width {
                let at = offset + done as i32;
                let unaligned = cranelift_codegen::ir::MemFlags::new();
                let a = self.builder.ins().load(ty, unaligned, left, at);
                let b = self.builder.ins().load(ty, unaligned, right, at);
                let mut bits = self.builder.ins().bxor(a, b);
                if ty != types::I64 {
                    bits = self.builder.ins().uextend(types::I64, bits);
                }
                differ = self.builder.ins().bor(differ, bits);
                done += width;
            }
        }
        self.builder.ins().icmp_imm(IntCC::NotEqual, differ, 0)
    }

    /// Passes a by-value boundary struct as `plan` says (§187 rule 10).
    fn marshal_boundary_struct(
        &mut self,
        plan: &StructPlan,
        source: Value,
        signature: &mut Signature,
        arguments: &mut Vec<Value>,
        pos: &Pos,
    ) -> Result<(), String> {
        let class = plan.class.0;
        let (_, size, align) = self.boundary_c_layout(class)?;
        let components = self.boundary_leaf_components(class)?;
        match plan.pass {
            // §187 rule 10: the C bytes are the script bytes, a fixed array
            // of scalars included.
            StructPass::Bytes => {
                if let Some(watch) = &plan.watch {
                    let name = plan.path.clone();
                    let count = self.iconst(types::I64, 1);
                    self.watch_memory(watch, &name, source, count, false, pos)?;
                }
                self.push_boundary_aggregate(signature, arguments, source, size, align, &components)
            }
            StructPass::Scratch => {
                let scratch = self.stack_slot(size, align);
                self.zero_bytes(scratch, size, align);
                self.populate_boundary_value(plan, source, scratch, pos)?;
                self.push_boundary_aggregate(
                    signature,
                    arguments,
                    scratch,
                    size,
                    align,
                    &components,
                )
            }
            StructPass::Cycle => Err(struct_cycle(&self.ml.lir.classes[class].source_name)),
        }
    }
}
