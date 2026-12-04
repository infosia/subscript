//! Compilation of one dev-tier module and the call into a finalized entry.

use cranelift_jit::{JITBuilder, JITModule};
use subscript_compiler::SourceFile;
use subscript_runtime::Context;

use super::memory::{install_reservation, instruction_count, next_reservation, reservation_bytes};
use super::symbols::register_runtime;
use super::RunError;
use crate::lower::{dev_flags, internal, lower_lir_module_with_positions, LowerOptions, Lowered};
use crate::native::{missing_symbol, register_symbols};
use crate::NativeLibrary;

/// Checks `files`, lowers the typed HIR through the shared CLIF
/// lowering, and finalizes the code in a live JIT module.
///
/// Every stage runs on the thread that calls this function (§114.2
/// rule 1).
pub(super) fn compile_jit(
    files: &[SourceFile],
    libraries: &[NativeLibrary],
) -> Result<(JITModule, Lowered), RunError> {
    compile_jit_with(
        files,
        libraries,
        &subscript_compiler::CheckOptions::default(),
    )
}

pub(super) fn compile_jit_with(
    files: &[SourceFile],
    libraries: &[NativeLibrary],
    options: &subscript_compiler::CheckOptions,
) -> Result<(JITModule, Lowered), RunError> {
    let hir = subscript_compiler::check_program_with(files, options).map_err(RunError::Rejected)?;
    hir.runner_main()
        .map_err(|diagnostic| RunError::Rejected(vec![diagnostic]))?;

    let lirm = crate::lir::lower_module_for_reload(&hir, false)
        .map_err(|e| RunError::Internal(internal(format!("LIR construction failed: {e}"))))?;
    compile_lowered(
        hir.source_bytes,
        &lirm,
        libraries,
        LowerOptions::default(),
        crate::position_table::PositionTable::new(),
        std::collections::HashMap::new(),
    )
}

/// Builds one lowered module, with retries only for arena exhaustion (§404 rule 1a).
pub(crate) fn compile_lowered(
    source_bytes: usize,
    lirm: &subscript_compiler::lir::Module,
    libraries: &[NativeLibrary],
    options: LowerOptions,
    positions: crate::position_table::PositionTable,
    slot_keys: std::collections::HashMap<String, u32>,
) -> Result<(JITModule, Lowered), RunError> {
    let mut reserved = reservation_bytes(source_bytes, instruction_count(lirm));
    #[cfg(test)]
    retry_test::STATE.with(|state| {
        if let Some((first, _)) = state.get() {
            reserved = first;
        }
    });
    loop {
        #[cfg(test)]
        retry_test::STATE.with(|state| {
            if let Some((first, builds)) = state.get() {
                state.set(Some((first, builds + 1)));
            }
        });
        let flags = dev_flags().map_err(RunError::Internal)?;
        let isa = cranelift_native::builder()
            .map_err(|e| RunError::Internal(internal(format!("host ISA: {e}"))))
            .and_then(|b| {
                b.finish(flags)
                    .map_err(|e| RunError::Internal(internal(format!("ISA flags: {e}"))))
            })?;
        let mut builder = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
        // §110 rule 1: one module holds its code and its data in one
        // reservation, so the module's own size bounds every displacement
        // a non-PIC lowering emits.
        let exhausted = install_reservation(&mut builder, source_bytes, lirm, reserved)
            .map_err(RunError::Internal)?;
        register_runtime(&mut builder);
        register_symbols(&mut builder, libraries);
        let mut module = JITModule::new(builder);

        let lowered = match lower_lir_module_with_positions(
            &mut module,
            lirm,
            options,
            positions.clone(),
            slot_keys.clone(),
        ) {
            Ok(lowered) => lowered,
            Err(error) => {
                let retry = exhausted.load(std::sync::atomic::Ordering::Relaxed);
                // SAFETY: no code ran and no pointer escaped (§404 rule 1a).
                unsafe { module.free_memory() };
                if retry {
                    if let Some(next) = next_reservation(reserved) {
                        reserved = next;
                        continue;
                    }
                }
                return Err(RunError::Internal(error));
            }
        };
        if let Some(name) = missing_symbol(&lowered.foreign_symbols, libraries) {
            // Cranelift-JIT retains a platform symbol-lookup fallback and
            // exposes only an API for appending more lookup functions. The
            // lowering's list is total: its sole `Callee::Foreign` import path
            // records every imported name. Refuse finalization here so the
            // fallback is never consulted for an unregistered foreign symbol.
            // SAFETY: no definition was finalized or executed and no pointer
            // into this module escaped.
            unsafe { module.free_memory() };
            return Err(RunError::UnresolvedForeignSymbol(name.to_string()));
        }
        if let Err(error) = module.finalize_definitions() {
            // SAFETY: no pointer escaped and no code ran.
            unsafe { module.free_memory() };
            return Err(RunError::Internal(internal(format!("finalize: {error}"))));
        }
        return Ok((module, lowered));
    }
}

/// Calls one finalized `(subscript_rt_context*) -> void` script entry under the host
/// depth discipline.
///
/// # Safety
///
/// `entry` must be finalized generated code of this exact signature and
/// remain live for the call.
pub(super) unsafe fn call_script_entry(entry: *const u8, ctx: &mut Context) {
    type Entry = unsafe extern "C" fn(*mut Context);
    // SAFETY: guaranteed by the caller.
    let entry: Entry = unsafe { std::mem::transmute(entry) };
    ctx.enter_script();
    // SAFETY: generated code never unwinds across this C boundary.
    unsafe { entry(ctx) };
    ctx.exit_script();
}

#[cfg(test)]
pub(crate) mod retry_test {
    use std::cell::Cell;

    thread_local! {
        pub(crate) static STATE: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    }

    /// Compiler.md §404 rule 1a: a lowering error with no exhaustion costs one build.
    #[test]
    fn a_lowering_error_does_not_retry() {
        let files = [subscript_compiler::SourceFile::entry(
            "empty.ts",
            "export function helper(): void {}",
        )];
        let hir = subscript_compiler::check_program(&files).expect("checks");
        let lirm = crate::lir::lower_module(&hir).expect("LIR");
        STATE.with(|state| state.set(Some((1 << 20, 0))));
        let result = super::compile_lowered(
            hir.source_bytes,
            &lirm,
            &[],
            crate::lower::LowerOptions::default(),
            Default::default(),
            Default::default(),
        );
        let builds = STATE.with(|state| state.replace(None).map(|(_, n)| n));
        assert_eq!(builds, Some(1));
        assert!(
            matches!(result, Err(crate::jit::RunError::Internal(ref error)) if error.contains("main"))
        );
    }

    /// Compiler.md §404 rule 3: both reload generations retry and run; no ship binary.
    #[test]
    fn reload_retries_each_generation_and_runs() {
        let start = std::time::Instant::now();
        let files = |value| {
            [subscript_compiler::SourceFile::entry(
                "reload.ts",
                format!("export function main(): void {{ print(`{value}`); }}"),
            )]
        };
        STATE.with(|state| state.set(Some((region::page::size(), 0))));
        let result = crate::reload::ReloadSession::new(&files(9));
        let builds = STATE.with(|state| state.replace(None).map(|(_, n)| n));
        let mut session = result.expect("session");
        assert!(builds.is_some_and(|n| n >= 2));
        session.call_main().expect("main");
        assert_eq!(session.take_output(), b"9\n");
        STATE.with(|state| state.set(Some((region::page::size(), 0))));
        let result = session.reload(&files(10));
        let builds = STATE.with(|state| state.replace(None).map(|(_, n)| n));
        result.expect("reload");
        assert!(builds.is_some_and(|n| n >= 2));
        session.call_main().expect("new main");
        assert_eq!(session.take_output(), b"10\n");
        eprintln!("compiler.md §404 reload retry cost: {:?}", start.elapsed());
    }

    /// Compiler.md §404 rule 1a: one small dev program; no ship binary.
    /// Measured debug cost: 0.043 seconds for two builds and execution.
    #[test]
    fn a_small_first_reservation_rebuilds_and_runs() {
        let start = std::time::Instant::now();
        STATE.with(|state| state.set(Some((region::page::size(), 0))));
        let result = super::compile_jit(
            &[subscript_compiler::SourceFile::entry(
                "retry.ts",
                "export function main(): void { print(`9`); }",
            )],
            &[],
        );
        let builds = STATE.with(|state| state.replace(None).map(|(_, builds)| builds));
        let (module, lowered) = result.expect("the module compiles");
        let run = crate::jit::entry::execute_entry(&module, &lowered, Default::default(), None);
        // SAFETY: execution ended and no pointer escaped.
        unsafe { module.free_memory() };
        assert_eq!(run.expect("the rebuilt module runs").stdout, b"9\n");
        assert!(builds.is_some_and(|builds| builds >= 2));
        eprintln!(
            "compiler.md §404 retry: {builds:?} builds, {:.3}s",
            start.elapsed().as_secs_f64()
        );
    }
}
