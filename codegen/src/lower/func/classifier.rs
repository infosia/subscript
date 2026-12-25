//! Private environment classifier (compiler.md §414 rules 1, 3, and 5).

use super::*;

pub(super) fn declare<M: Module>(
    ml: &mut ModLower<'_, M>,
) -> Result<cranelift_module::FuncId, String> {
    if let Some(id) = ml.environment_classifier {
        return Ok(id);
    }
    let mut signature = cranelift_codegen::ir::Signature::new(ml.call_conv);
    signature.params.push(AbiParam::new(types::I64));
    signature.returns.push(AbiParam::new(types::I8));
    let id = ml
        .module
        .declare_function(
            "subscript_borrowed_environment",
            cranelift_module::Linkage::Local,
            &signature,
        )
        .map_err(|error| internal(format!("declare environment classifier: {error}")))?;
    ml.environment_classifier = Some(id);
    Ok(id)
}

pub(crate) fn define<M: Module>(ml: &mut ModLower<'_, M>) -> Result<(), String> {
    let Some(id) = ml.environment_classifier else {
        return Ok(());
    };
    let mut context = ml.module.make_context();
    context.func.signature = ml.signature_of(id);
    let mut builder_context = FunctionBuilderContext::new();
    {
        let mut builder = FunctionBuilder::new(&mut context.func, &mut builder_context);
        let block = builder.create_block();
        builder.append_block_params_for_function_params(block);
        builder.switch_to_block(block);
        let code = builder.block_params(block)[0];
        let mut borrowed = builder.ins().iconst(types::I8, 0);
        for function in &ml.lir.functions {
            if function.is_async
                || !function
                    .parameters
                    .iter()
                    .any(|parameter| parameter.kind == l::ParameterKind::Capture)
            {
                continue;
            }
            let target = ml.func_id(&FnKey::LirFunction(function.id))?;
            let reference = ml.module.declare_func_in_func(target, builder.func);
            let address = builder.ins().func_addr(types::I64, reference);
            let matches = builder.ins().icmp(IntCC::Equal, code, address);
            borrowed = builder.ins().bor(borrowed, matches);
        }
        builder.ins().return_(&[borrowed]);
        builder.seal_all_blocks();
        builder.finalize();
    }
    define_context(ml, id, &mut context, "borrowed environment classifier")
}
