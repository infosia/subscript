//! Runtime function declarations use the dev tier C ABI.

use super::*;

pub(super) fn declare_rt<M: Module>(module: &mut M, call_conv: CallConv) -> Result<RtFns, String> {
    let mut mk = |name: &str, params: &[types::Type], ret: Option<types::Type>| {
        let mut sig = Signature::new(call_conv);
        for &p in params {
            sig.params.push(AbiParam::new(p));
        }
        if let Some(r) = ret {
            sig.returns.push(AbiParam::new(r));
        }
        module
            .declare_function(name, Linkage::Import, &sig)
            .map_err(|e| internal(format!("declare {name}: {e}")))
    };
    use types::{F32, F64, I16, I32, I64, I8};
    // Math intrinsic imports (stdlib.md §1): one opaque symbol per
    // accepted function, in MathFn::ALL order so `f as usize` indexes
    // the table. Each match arm supplies the sized runtime signature.
    let mut math_ids: Vec<FuncId> = Vec::with_capacity(MathFn::ALL.len());
    for f in MathFn::ALL {
        let (params, ret) = match f {
            MathFn::Clz32 => (vec![I64, I32], I32),
            MathFn::Imul => (vec![I64, I32, I32], I32),
            MathFn::F32ToBits => (vec![I64, F64], I32),
            MathFn::F32FromBits => (vec![I64, I32], F64),
            _ => {
                let mut params = vec![I64];
                params.extend(std::iter::repeat_n(F64, f.arity()));
                (params, F64)
            }
        };
        math_ids.push(mk(f.symbol(), &params, Some(ret))?);
    }
    let math: [FuncId; MathFn::ALL.len()] = math_ids
        .try_into()
        .map_err(|_| internal("math import table size"))?;
    // Number and parsing intrinsics (stdlib.md §11, Q25/Q26).
    // Every import starts with Context and is opaque to both tiers.
    let mut num_ids: Vec<FuncId> = Vec::with_capacity(NumFn::ALL.len());
    for f in NumFn::ALL {
        use NumFn as N;
        let (params, ret): (&[types::Type], Option<types::Type>) = match f {
            N::IsNaN | N::IsFinite | N::IsInteger | N::IsSafeInteger => (&[I64, F64], Some(I32)),
            N::ParseInt => (&[I64, I64, I32, I32], Some(F64)),
            N::ParseFloat => (&[I64, I64, I32], Some(F64)),
            N::ToFixed => (&[I64, F64, I32, I32], Some(I64)),
            N::ToStringF32 => (&[I64, F32, I32, I32], Some(I64)),
            N::ToStringF64 | N::ToExponential | N::ToPrecision => {
                (&[I64, F64, I32, I32], Some(I64))
            }
            other => return Err(internal(format!("unknown NumFn {other:?}"))),
        };
        num_ids.push(mk(f.symbol(), params, ret)?);
    }
    let num: [FuncId; NumFn::ALL.len()] = num_ids
        .try_into()
        .map_err(|_| internal("Number import table size"))?;
    // JSON builder leaves (stdlib.md §13). The checker emits a typed
    // serializer graph; these are its only runtime-specific operations.
    let mut text_ids = Vec::new();
    for function in subscript_compiler::hir::TextFn::ALL {
        let params: &[types::Type] = if function == subscript_compiler::hir::TextFn::ErrorToString {
            &[I64, I64, I64, I32]
        } else {
            &[I64, I64, I32]
        };
        text_ids.push(mk(function.symbol(), params, Some(I64))?);
    }
    let text = text_ids
        .try_into()
        .map_err(|_| internal("Text import table size"))?;
    let mut json_ids: Vec<FuncId> = Vec::with_capacity(JsonFn::ALL.len());
    for f in JsonFn::ALL {
        use JsonFn as J;
        let (params, ret): (&[types::Type], Option<types::Type>) = match f {
            J::Begin | J::BeginTracked => (&[I64, I32], Some(I64)),
            J::Finish => (&[I64, I64, I32], Some(I64)),
            J::Raw | J::Str => (&[I64, I64, I64, I32], None),
            J::I32 | J::U32 => (&[I64, I64, I32, I32], None),
            J::I64 | J::U64 | J::Date => (&[I64, I64, I64, I32], None),
            J::F32 => (&[I64, I64, F32, I32], None),
            J::F64 => (&[I64, I64, F64, I32], None),
            J::Bool => (&[I64, I64, I8, I32], None),
            J::Null => (&[I64, I64, I32], None),
            J::Visit => (&[I64, I64, I64, I32], Some(I32)),
            J::Leave => (&[I64, I64, I64, I32], None),
            J::ParseBegin => (&[I64, I64, I32], Some(I64)),
            J::ParseEnd => (&[I64, I64, I32], None),
            J::ParseRoot => (&[I64, I64, I32], Some(I64)),
            J::ParseIsKind | J::ParseNumberFits => (&[I64, I64, I64, I32, I32], Some(I32)),
            J::ParseNumber => (&[I64, I64, I64, I32], Some(F64)),
            J::ParseInteger => (&[I64, I64, I64, I32, I32], Some(I64)),
            J::ParseBool => (&[I64, I64, I64, I32], Some(I32)),
            J::ParseAliasValue => (&[I64, I64, I64, I32, I32, I32], Some(I32)),
            J::ParseStringEquals => (&[I64, I64, I64, I64, I32], Some(I32)),
            J::ParseString => (&[I64, I64, I64, I32], Some(I64)),
            J::ParseArrayLen => (&[I64, I64, I64, I32], Some(I32)),
            J::ParseArrayGet => (&[I64, I64, I64, I32, I32], Some(I64)),
            J::ParseObjectGet => (&[I64, I64, I64, I64, I32], Some(I64)),
            J::ParseRecord => (&[I64, I64, I64, I64, I32, I32], None),
            J::ParseField => (&[I64, I64, I32], None),
            J::ParseIndex => (&[I64, I32, I32], None),
            J::ParseRelabel => (&[I64, I64, I64, I32], None),
            J::ParseMismatch => (&[I64, I64, I64, I32], Some(I64)),
            J::ParseFailure => (&[I64, I32], Some(I64)),
            other => return Err(internal(format!("unknown JsonFn {other:?}"))),
        };
        json_ids.push(mk(f.symbol(), params, ret)?);
    }
    let json: [FuncId; JsonFn::ALL.len()] = json_ids
        .try_into()
        .map_err(|_| internal("JSON import table size"))?;
    // String method imports (stdlib.md §8): one opaque symbol per
    // accepted method, `(ctx, recv, params…[, pos_id])`, in StrFn::ALL
    // order so `f as usize` indexes the table. The signature is built
    // from the StrFn tables the checker normalized against, so the two
    // sides cannot drift independently.
    let mut str_ids: Vec<FuncId> = Vec::with_capacity(StrFn::ALL.len());
    for f in StrFn::ALL {
        let mut params = vec![I64, I64]; // ctx, receiver handle
        for p in f.params() {
            params.push(match p {
                StrParam::Str => I64,
                StrParam::I32 => I32,
                // `StrParam` is #[non_exhaustive]. An unknown variant means a
                // defect in this compiler.
                other => return Err(internal(format!("unknown StrParam {other:?}"))),
            });
        }
        if f.takes_pos_id() {
            params.push(I32);
        }
        let ret = match f.ret() {
            StrRet::I32 | StrRet::Bool => I32,
            StrRet::Str | StrRet::StrArray => I64,
            // See the StrParam arm above.
            other => return Err(internal(format!("unknown StrRet {other:?}"))),
        };
        str_ids.push(mk(f.symbol(), &params, Some(ret))?);
    }
    let str_ops: [FuncId; StrFn::ALL.len()] = str_ids
        .try_into()
        .map_err(|_| internal("string import table size"))?;
    let regex_ops: [FuncId; RegexFn::ALL.len()] = {
        let mut ids = Vec::with_capacity(RegexFn::ALL.len());
        for function in RegexFn::ALL {
            use RegexFn as R;
            let (params, ret): (&[types::Type], types::Type) = match function {
                R::Literal | R::New => (&[I64, I64, I64, I32], I64),
                R::Test => (&[I64, I64, I64, I32], I32),
                R::Source | R::Flags | R::ToString => (&[I64, I64, I32], I64),
                R::Global
                | R::IgnoreCase
                | R::Multiline
                | R::DotAll
                | R::Unicode
                | R::HasIndices
                | R::Sticky => (&[I64, I64, I32], I32),
                R::Search => (&[I64, I64, I64, I32], I32),
                R::Replace | R::ReplaceAll => (&[I64, I64, I64, I64, I32], I64),
                R::Split => (&[I64, I64, I64, I32, I32], I64),
                R::MatchStart | R::MatchEnd => (&[I64, I64, I32, I32], I32),
                other => return Err(internal(format!("unknown RegexFn {other:?}"))),
            };
            ids.push(mk(function.symbol(), params, Some(ret))?);
        }
        ids.try_into()
            .map_err(|_| internal("regex import table size"))?
    };
    // Array method imports (stdlib.md §9): one opaque symbol per
    // accepted method, in ArrFn::ALL order so `f as usize` indexes the
    // table. Signatures per the §9 marshaling contract: element values
    // by pointer (I64), callbacks as `(code, env)` (I64, I64), kind
    // tags and pos ids as u32 (I32), sizes as u64 (I64).
    let mut arr_ids: Vec<FuncId> = Vec::with_capacity(ArrFn::ALL.len());
    for f in ArrFn::ALL {
        use ArrFn as A;
        let (params, ret): (&[types::Type], Option<types::Type>) = match f {
            // (ctx, recv, x_ptr, kind, from) -> i32
            A::IndexOf | A::LastIndexOf | A::Includes => (&[I64, I64, I64, I32, I32], Some(I32)),
            // (ctx, recv, sep, fmt_kind, pos_id) -> str handle
            A::Join => (&[I64, I64, I64, I32, I32], Some(I64)),
            // (ctx, recv, start, end, pos_id) -> array handle
            A::Slice => (&[I64, I64, I32, I32, I32], Some(I64)),
            // (ctx, recv, x_ptr, start, end)
            A::Fill => (&[I64, I64, I64, I32, I32], None),
            // (ctx, recv)
            A::Reverse => (&[I64, I64], None),
            // (ctx, recv, other, pos_id) -> array handle
            A::Concat => (&[I64, I64, I64, I32], Some(I64)),
            // (ctx, recv, code, env, kind, indexed)
            A::ForEach => (&[I64, I64, I64, I64, I32, I32], None),
            // (ctx, recv, code, env, elem_kind, ret_kind, ret_size,
            // pos_id, indexed, no_handle) -> array handle
            A::Map | A::FlatMap => (
                &[I64, I64, I64, I64, I32, I32, I64, I32, I32, I32],
                Some(I64),
            ),
            // (ctx, recv, code, env, kind, pos_id, indexed) -> array handle
            A::Filter => (&[I64, I64, I64, I64, I32, I32, I32], Some(I64)),
            // (ctx, recv, code, env, elem_kind, acc_kind, acc_size,
            // acc_ptr, indexed)
            A::Reduce | A::ReduceRight => (&[I64, I64, I64, I64, I32, I32, I64, I64, I32], None),
            // (ctx, recv, code, env, kind, indexed) -> i32
            A::Some | A::Every | A::FindIndex | A::FindLastIndex => {
                (&[I64, I64, I64, I64, I32, I32], Some(I32))
            }
            A::Find | A::FindLast => (&[I64, I64, I64, I64, I32, I32], Some(I64)),
            A::At => (&[I64, I64, I32, I64, I32], None),
            // (ctx, recv, code, env, kind)
            A::Sort => (&[I64, I64, I64, I64, I32], None),
            // (ctx, recv, start, delete_count, pos_id) -> array handle
            A::Splice => (&[I64, I64, I32, I32, I32], Some(I64)),
            // (ctx, recv, out_ptr, pos_id)
            A::Shift => (&[I64, I64, I64, I32], None),
            // (ctx, recv, x_ptr, pos_id) -> new length
            A::Unshift => (&[I64, I64, I64, I32], Some(I32)),
            // (ctx, recv, target, start, end)
            A::CopyWithin => (&[I64, I64, I32, I32, I32], None),
            // `ArrFn` is #[non_exhaustive]. An unknown variant means a defect
            // in this compiler.
            other => return Err(internal(format!("unknown ArrFn {other:?}"))),
        };
        arr_ids.push(mk(f.symbol(), params, ret)?);
    }
    let arr_ops: [FuncId; ArrFn::ALL.len()] = arr_ids
        .try_into()
        .map_err(|_| internal("array import table size"))?;
    // Map/Set operations (stdlib.md §10). Keys, values, and fallbacks
    // travel by pointer; new receives the concrete monomorphized widths
    // and key-kind tag. forEach receives a generated fixed-ABI bridge.
    let mut map_ids: Vec<FuncId> = Vec::with_capacity(MapFn::ALL.len());
    for f in MapFn::ALL {
        use MapFn as F;
        let (params, ret): (&[types::Type], Option<types::Type>) = match f {
            F::New => (&[I64, I64, I64, I32, I32], Some(I64)),
            F::Size => (&[I64, I64], Some(I32)),
            F::Get => (&[I64, I64, I64, I64], Some(I32)),
            F::GetOr => (&[I64, I64, I64, I64, I64], None),
            F::Set => (&[I64, I64, I64, I64, I32], Some(I64)),
            F::Has | F::Delete => (&[I64, I64, I64], Some(I32)),
            F::Clear => (&[I64, I64], None),
            F::ForEach => (&[I64, I64, I64, I64, I64], None),
            F::GroupBy => (&[I64, I64, I64, I64, I64, I64, I32, I32], Some(I64)),
            other => return Err(internal(format!("unknown MapFn {other:?}"))),
        };
        map_ids.push(mk(f.symbol(), params, ret)?);
    }
    let map_ops: [FuncId; MapFn::ALL.len()] = map_ids
        .try_into()
        .map_err(|_| internal("Map import table size"))?;
    let mut set_ids: Vec<FuncId> = Vec::with_capacity(SetFn::ALL.len());
    for f in SetFn::ALL {
        use SetFn as F;
        let (params, ret): (&[types::Type], Option<types::Type>) = match f {
            F::New => (&[I64, I64, I32, I32], Some(I64)),
            F::Size => (&[I64, I64], Some(I32)),
            F::Add => (&[I64, I64, I64, I32], Some(I64)),
            F::Has | F::Delete => (&[I64, I64, I64], Some(I32)),
            F::Clear => (&[I64, I64], None),
            F::ForEach => (&[I64, I64, I64, I64, I64], None),
            F::Union | F::Intersection | F::Difference | F::SymmetricDifference => {
                (&[I64, I64, I64, I32], Some(I64))
            }
            F::IsSubsetOf | F::IsSupersetOf | F::IsDisjointFrom => (&[I64, I64, I64], Some(I32)),
            other => return Err(internal(format!("unknown SetFn {other:?}"))),
        };
        set_ids.push(mk(f.symbol(), params, ret)?);
    }
    let set_ops: [FuncId; SetFn::ALL.len()] = set_ids
        .try_into()
        .map_err(|_| internal("Set import table size"))?;
    Ok(RtFns {
        print: mk("subscript_rt_print", &[I64, I64], None)?,
        collect: mk("subscript_rt_collect_at", &[I64, I32], None)?,
        collect_poll: mk("subscript_rt_collect_poll", &[I64], None)?,
        alloc: mk("subscript_rt_alloc", &[I64, I64, I32, I32], Some(I64))?,
        globals_init: mk("subscript_rt_globals_init", &[I64, I64, I64], Some(I64))?,
        root_add: mk("subscript_rt_root_add", &[I64, I64, I64], None)?,
        boundary_scratch_alloc: mk(
            "subscript_rt_boundary_scratch_alloc",
            &[I64, I64, I32],
            Some(I64),
        )?,
        boundary_watch_buffer: mk(
            "subscript_rt_boundary_watch_buffer",
            &[I64, I64, I32],
            Some(I64),
        )?,
        boundary_watch_error: mk(
            "subscript_rt_boundary_watch_error",
            &[I64, I64, I32, I64, I32, I32],
            None,
        )?,
        boundary_watch: mk(
            "subscript_rt_boundary_watch",
            &[I64, I64, I64, I32, I64, I64, I32, I32],
            Some(I64),
        )?,
        boundary_watch_finish: mk("subscript_rt_boundary_watch_finish", &[I64, I64], None)?,
        boundary_receive: mk(
            "subscript_rt_boundary_receive",
            &[I64, I64, I64, I64, I64, I32, I32, I64],
            Some(I64),
        )?,
        boundary_pointer: mk(
            "subscript_rt_boundary_pointer",
            &[I64, I64, I32, I64, I32, I32],
            None,
        )?,
        delete: mk("subscript_rt_delete", &[I64, I64, I32], None)?,
        trap: mk("subscript_rt_trap", &[I64, I32, I32], None)?,
        trap_index_out_of_bounds: mk(
            "subscript_rt_trap_index_out_of_bounds",
            &[I64, I32, I32, I32],
            None,
        )?,
        exception_throw: mk(
            "subscript_rt_exception_throw",
            &[I64, I64, I64, I64, I32],
            None,
        )?,
        exception_catch: mk("subscript_rt_exception_catch", &[I64], Some(I64))?,
        exception_settle: mk("subscript_rt_exception_settle", &[I64], None)?,
        exception_message: mk("subscript_rt_exception_message", &[I64], Some(I64))?,
        exception_position: mk("subscript_rt_exception_position", &[I64], Some(I32))?,
        exception_restore: mk(
            "subscript_rt_exception_restore",
            &[I64, I64, I64, I32],
            None,
        )?,
        exception_park: mk("subscript_rt_exception_park", &[I64], None)?,
        exception_resume: mk("subscript_rt_exception_resume", &[I64], None)?,
        async_complete_exception: mk("subscript_rt_async_complete_exception", &[I64, I64], None)?,
        trap_wire_enum: mk(
            "subscript_rt_trap_wire_enum",
            &[I64, I64, I64, I32, I32],
            None,
        )?,
        shadow_push: mk("subscript_rt_shadow_push", &[I64, I64, I64], None)?,
        shadow_pop: mk("subscript_rt_shadow_pop", &[I64], None)?,
        async_start: mk("subscript_rt_async_start", &[I64, I64, I64, I32], Some(I8))?,
        async_kick: mk("subscript_rt_async_kick", &[I64, I64, I64], None)?,
        task_group: mk(
            "subscript_rt_task_group",
            &[I64, I32, I64, I64, I32],
            Some(I64),
        )?,
        file_operation: mk(
            "subscript_rt_file_operation",
            &[I64, I32, I64, I64, I64],
            None,
        )?,
        async_host_operation: mk(
            "subscript_rt_async_host_operation",
            &[I64, I64, I32, I32, I64, I64],
            Some(I64),
        )?,
        async_all: mk(
            "subscript_rt_async_all",
            &[I64, I64, I64, I64, I32],
            Some(I64),
        )?,
        async_register: mk(
            "subscript_rt_async_register_uncounted",
            &[I64, I64, I64],
            None,
        )?,
        async_register_counted: mk("subscript_rt_async_register", &[I64, I64, I64, I64], None)?,
        async_park: mk("subscript_rt_async_park", &[I64, I64, I32], None)?,
        async_await: mk("subscript_rt_async_await", &[I64, I64, I64, I32], None)?,
        async_await_owned: mk(
            "subscript_rt_async_await_owned",
            &[I64, I64, I64, I32],
            None,
        )?,
        async_missing_completion: mk("subscript_rt_async_missing_completion", &[I64, I32], None)?,
        async_release: mk("subscript_rt_async_release", &[I64, I64, I32], None)?,
        async_retain_array: mk("subscript_rt_async_retain_array", &[I64, I64], None)?,
        async_release_array: mk("subscript_rt_async_release_array", &[I64, I64, I32], None)?,
        counted_array_operation: mk(
            "subscript_rt_counted_array_operation",
            &[I64, I64, I64, I32, I64, I32, I32, I32, I32],
            None,
        )?,
        object_describe: mk("subscript_rt_object_describe", &[I64, I64, I64, I64], None)?,
        map_describe: mk("subscript_rt_map_describe", &[I64, I64, I64], None)?,
        counted_value: mk(
            "subscript_rt_counted_value",
            &[I64, I64, I64, I32, I32],
            None,
        )?,
        async_is_stale: mk("subscript_rt_async_is_stale", &[I64, I64], Some(I8))?,
        async_complete: mk("subscript_rt_async_complete", &[I64, I64, I64, I64], None)?,
        async_result: mk(
            "subscript_rt_async_result_uncounted",
            &[I64, I64, I64, I64],
            Some(I8),
        )?,
        async_result_counted: mk(
            "subscript_rt_async_result_counted",
            &[I64, I64, I64, I64, I64],
            Some(I8),
        )?,
        str_lit: mk("subscript_rt_str_lit", &[I64, I64, I64, I32], Some(I64))?,
        str_from_view: mk(
            "subscript_rt_str_from_view",
            &[I64, I64, I64, I32],
            Some(I64),
        )?,
        str_len: mk("subscript_rt_str_len", &[I64, I64], Some(I32))?,
        str_concat: mk("subscript_rt_str_concat", &[I64, I64, I64, I32], Some(I64))?,
        str_eq: mk("subscript_rt_str_eq", &[I64, I64, I64], Some(I32))?,
        fmt_i32: mk("subscript_rt_fmt_i32", &[I64, I32, I32], Some(I64))?,
        fmt_u32: mk("subscript_rt_fmt_u32", &[I64, I32, I32], Some(I64))?,
        fmt_i64: mk("subscript_rt_fmt_i64", &[I64, I64, I32], Some(I64))?,
        fmt_u64: mk("subscript_rt_fmt_u64", &[I64, I64, I32], Some(I64))?,
        fmt_f32: mk("subscript_rt_fmt_f32", &[I64, F32, I32], Some(I64))?,
        fmt_f64: mk("subscript_rt_fmt_f64", &[I64, F64, I32], Some(I64))?,
        fmt_bool: mk("subscript_rt_fmt_bool", &[I64, I32, I32], Some(I64))?,
        f16_from_f64: mk("subscript_rt_f16_from_f64", &[F64], Some(I16))?,
        f16_to_f64: mk("subscript_rt_f16_to_f64", &[I16], Some(F64))?,
        fmod: mk("subscript_rt_fmod", &[I64, F64, F64], Some(F64))?,
        array_new: mk("subscript_rt_array_new", &[I64, I64, I32], Some(I64))?,
        array_new_no_handle: mk(
            "subscript_rt_array_new_no_handle",
            &[I64, I64, I32],
            Some(I64),
        )?,
        array_from_bytes: mk(
            "subscript_rt_array_from_bytes",
            &[I64, I64, I32, I32],
            Some(I64),
        )?,
        array_byte_range: mk(
            "subscript_rt_array_byte_range",
            &[I64, I64, I32, I32, I32],
            Some(I64),
        )?,
        array_len: mk("subscript_rt_array_len", &[I64, I64], Some(I32))?,
        array_append_fixed: mk(
            "subscript_rt_array_append_fixed",
            &[I64, I64, I64, I64, I32, I32],
            Some(I32),
        )?,
        array_append: mk(
            "subscript_rt_array_append",
            &[I64, I64, I64, I32, I32],
            Some(I32),
        )?,
        array_push: mk("subscript_rt_array_push", &[I64, I64, I64, I32], Some(I32))?,
        array_pop: mk("subscript_rt_array_pop", &[I64, I64, I64, I32], None)?,
        array_pop_or_absent: mk(
            "subscript_rt_array_pop_or_absent",
            &[I64, I64, I64, I32],
            None,
        )?,
        array_truncate: mk("subscript_rt_array_truncate", &[I64, I64, I32, I32], None)?,
        arr_shift_or_absent: mk(
            "subscript_rt_arr_shift_or_absent",
            &[I64, I64, I64, I32],
            None,
        )?,
        str_data: mk("subscript_rt_str_data", &[I64, I64], Some(I64))?,
        array_data: mk("subscript_rt_array_data", &[I64, I64], Some(I64))?,
        boundary_borrow: mk("subscript_rt_boundary_borrow", &[I64, I64, I32], None)?,
        boundary_scope_mark: mk("subscript_rt_boundary_scope_mark", &[I64], Some(I64))?,
        boundary_scope_release: mk("subscript_rt_boundary_scope_release", &[I64, I64], None)?,
        assoc_iter_end: mk("subscript_rt_assoc_iter_end", &[I64, I64], None)?,
        assoc_iter_bound: mk("subscript_rt_assoc_iter_bound", &[I64, I64, I32], Some(I64))?,
        assoc_iter_begin: mk("subscript_rt_assoc_iter_begin", &[I64, I64, I32], Some(I64))?,
        assoc_iter_copy: mk(
            "subscript_rt_assoc_iter_copy",
            &[I64, I64, I64, I32, I64, I32],
            Some(I32),
        )?,
        str_iter_code_point: mk(
            "subscript_rt_str_iter_code_point",
            &[I64, I64, I32, I64, I32],
            Some(I64),
        )?,
        array_spread_array: mk(
            "subscript_rt_array_spread_array",
            &[I64, I64, I64, I32],
            None,
        )?,
        array_spread_fixed: mk(
            "subscript_rt_array_spread_fixed",
            &[I64, I64, I64, I64, I32],
            None,
        )?,
        array_spread_assoc: mk(
            "subscript_rt_array_spread_assoc",
            &[I64, I64, I64, I32],
            None,
        )?,
        array_spread_string: mk(
            "subscript_rt_array_spread_string",
            &[I64, I64, I64, I32],
            None,
        )?,
        map_from_assoc: mk("subscript_rt_map_from_assoc", &[I64, I64, I32], Some(I64))?,
        set_from_array: mk(
            "subscript_rt_set_from_array",
            &[I64, I64, I64, I32, I32],
            Some(I64),
        )?,
        set_from_fixed: mk(
            "subscript_rt_set_from_fixed",
            &[I64, I64, I64, I64, I32, I32],
            Some(I64),
        )?,
        set_from_assoc: mk(
            "subscript_rt_set_from_assoc",
            &[I64, I64, I64, I32, I32],
            Some(I64),
        )?,
        set_from_string: mk(
            "subscript_rt_set_from_string",
            &[I64, I64, I64, I32, I32],
            Some(I64),
        )?,
        // (ctx, code, env, userdata1, userdata2) → binding pointer
        // (§14.4: two userdata slots).
        cb_bind: mk(
            "subscript_rt_cb_bind",
            &[I64, I64, I64, I64, I64],
            Some(I64),
        )?,
        // The generic C-ABI callback trampoline (§14.4). Generated
        // code never calls it — a foreign C API does — so it is imported
        // only to take its address (`func_addr`) for a callback-info
        // struct's function-pointer slot; the declared signature (message
        // as two words, then the two userdata slots) is unused.
        cb_trampoline: mk("subscript_rt_cb_trampoline", &[I64, I64, I64, I64], None)?,
        // (ctx, code, env, userdata1, userdata2) → registration pointer
        // (§111 rule 4: the parameters of `subscript_rt_cb_bind`).
        cb_register: mk(
            "subscript_rt_cb_register",
            &[I64, I64, I64, I64, I64],
            Some(I64),
        )?,
        // The explicit-lifetime trampoline (§111 rule 4). Imported only
        // to take its address, as `cb_trampoline` above is.
        cb_registration_trampoline: mk(
            "subscript_rt_cb_registration_trampoline",
            &[I64, I64, I64, I64],
            None,
        )?,
        math,
        num,
        // Date intrinsics (stdlib.md §3): opaque symbols on both tiers.
        date_utc: mk(
            "subscript_rt_date_utc",
            &[I64, I32, I32, I32, I32, I32, I32, I32, I32],
            Some(I64),
        )?,
        date_new: mk("subscript_rt_date_new", &[I64, I64, I32], Some(I64))?,
        date_now: mk("subscript_rt_date_now", &[I64], Some(I64))?,
        date_get: mk("subscript_rt_date_get", &[I64, I64, I32], Some(I32))?,
        date_to_iso: mk("subscript_rt_date_to_iso", &[I64, I64, I32], Some(I64))?,
        date_to_utc_string: mk(
            "subscript_rt_date_to_utc_string",
            &[I64, I64, I32],
            Some(I64),
        )?,
        json,
        text,
        str_ops,
        regex_ops,
        arr_ops,
        map_ops,
        set_ops,
        worker_spawn: mk(
            "subscript_rt_worker_spawn",
            &[I64, I64, I64, I64, I64, I32],
            Some(I64),
        )?,
        worker_post: mk("subscript_rt_worker_post", &[I64, I64, I64], Some(I32))?,
        worker_poll: mk("subscript_rt_worker_poll", &[I64, I64], Some(I64))?,
        worker_close: mk("subscript_rt_worker_close", &[I64, I64], None)?,
        worker_join: mk("subscript_rt_worker_join", &[I64, I64], Some(I32))?,
        worker_inbox_wait: mk("subscript_rt_worker_inbox_wait", &[I64, I64], Some(I64))?,
        worker_inbox_poll: mk("subscript_rt_worker_inbox_poll", &[I64, I64], Some(I64))?,
        worker_outbox_post: mk(
            "subscript_rt_worker_outbox_post",
            &[I64, I64, I64],
            Some(I32),
        )?,
        worker_receive: mk("subscript_rt_worker_receive", &[I64, I64, I32], Some(I64))?,
    })
}
