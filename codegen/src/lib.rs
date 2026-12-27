#![warn(missing_docs)]
//! Code generation for both execution tiers of subscript
//! (`specs/blocks/compiler.md` §7, §8).
//!
//! The shared lowering (`lir.rs`) lowers the checker's HIR once to LIR
//! and verifies it. The dev-tier JIT (`lower/`), ship-tier C emitter
//! (`cemit.rs`), and reference interpreter (`interpreter.rs`) each consume
//! verified LIR under the §68 contract.
//!
//! Three entry points, all returning the exact stdout bytes of a run, a
//! [`TrapReport`], or an [`AbnormalTermination`] that retains stdout produced
//! before a hard termination. Run helpers retain those bytes by default; the
//! JIT output-file environment variable is only an optional override.
//!
//! - [`run_jit`] — dev tier: check, lower, execute the exported
//!   `main(): void` in an isolated child on Unix hosts.
//! - [`run_jit_with_memory_accounting`] — the same dev-tier run with
//!   post-run Context memory figures for host-side measurement.
//! - [`run_c_aot`] — ship tier: check, emit C, compile and link it with
//!   the runtime static library and generated C entry, then run it.
//! - [`ReloadSession`] — dev tier with hot reload: a live program whose
//!   function bodies can be swapped between host calls, accepted only
//!   when its [`DeclarationHash`] is unchanged.
//!
//! The standing differential gate (§8.3) compares the first two
//! against the committed goldens on every `cargo test`.
//!
//! [`jit_bench`] is the dev tier's measurement entry point for the
//! performance gate (§9): same compilation, but the exported `main` is
//! called repeatedly and each call is timed on its own.

mod cemit;
mod counted;
mod emit_files;
mod generator_cleanup;
pub mod interpreter;
mod jit;
mod layout;
pub mod lir;
mod lir_types;
mod lower;
mod native;
mod position_table;
mod reload;
mod root_storage;
mod ship;

pub use cemit::CProgram;
pub use emit_files::{emit_c_files, emit_c_files_with_options, EmitCFilesError, EmittedCFiles};
#[cfg(unix)]
#[doc(hidden)]
pub use jit::dev_run_thread_count;
pub use jit::{
    jit_bench, jit_bench_configured, jit_bench_with_warmup_floor, jit_compile_time, run_jit,
    run_jit_configured, run_jit_with_alloc_failure,
    run_jit_with_freed_handle_diagnostics_and_native_libraries, run_jit_with_memory_accounting,
    run_jit_with_memory_accounting_and_native_libraries, run_jit_with_native_libraries,
    AbnormalTermination, BenchSamples, JitMemoryAccounting, RunError, TrapReport,
    JIT_OUTPUT_FILE_ENV,
};
pub use layout::{padding_ranges, value_class_layouts, FieldLayout, StructLayout};
pub use position_table::PositionTable;
pub use ship::{
    add_c11_optimized_flags, add_executable_output, add_object_directory, host_c_compiler,
    host_entry, include_directory_arg, posix_feature_arguments, run_c_aot, run_c_aot_configured,
    run_c_aot_configured_runs, run_c_aot_with_alloc_failure,
    run_c_aot_with_freed_handle_diagnostics_and_native_libraries, run_c_aot_with_native_libraries,
    run_c_aot_with_native_libraries_and_host_hooks, runtime_staticlib_name, runtime_staticlib_path,
    runtime_system_libraries, tool_output_report, unreferenced_code_removal_arguments,
    CCompilerStyle, HostCCompiler, AOT_ENTRY_C, HOST_HEADER_C, RUNTIME_STATICLIB_ENV,
    WINDOWS_SYSTEM_LIBRARIES,
};

/// Options shared by the development and shipping tier runners.
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct RunConfig<'a> {
    /// Standard modules enabled by this build.
    pub enabled_modules: &'a [&'a str],
    /// Development-tier file provider copied before module initialization.
    pub(crate) file_provider: Option<subscript_runtime::ffi::FileProvider>,
    /// Native libraries available to foreign calls.
    pub native_libraries: &'a [NativeLibrary],
    /// Object-level Context allocation number to reject.
    pub fail_alloc_after: Option<u64>,
    /// Enables retained freed-handle diagnostics.
    pub freed_handle_diagnostics: bool,
    /// Requests post-run Context accounting from the development tier.
    pub memory_accounting: bool,
    /// Development-tier collection mode and minimum headroom in bytes, set
    /// on the Context before module initialization (`compiler.md` §342
    /// rule 17). `None` keeps the Context default. A run with a mode stays
    /// in process.
    pub collection: Option<(subscript_runtime::context::CollectionMode, usize)>,
    /// Shipping-tier hook called after Context creation and before the
    /// module initializer. A host sets Context options here, such as a
    /// file provider (§185 rule 3).
    pub pre_init_hook: Option<&'a str>,
    /// Shipping-tier hook called after initialization and before the entry.
    pub pre_entry_hook: Option<&'a str>,
    /// Shipping-tier hook called after the run and before Context release.
    pub post_run_hook: Option<&'a str>,
}

impl<'a> RunConfig<'a> {
    /// Enables the named standard modules for checking and execution.
    #[must_use]
    pub fn with_enabled_modules(mut self, modules: &'a [&'a str]) -> Self {
        self.enabled_modules = modules;
        self
    }

    /// Installs the development-tier file provider (compiler.md section 263).
    ///
    /// # Safety
    /// The userdata and callbacks remain valid while a run or session that uses this config is alive.
    /// Each callback must accept the supplied userdata. Use the provider on the Context owner thread.
    #[must_use]
    pub unsafe fn with_file_provider(
        mut self,
        provider: subscript_runtime::ffi::FileProvider,
    ) -> Self {
        self.file_provider = Some(provider);
        self
    }

    pub(crate) fn check_options(self) -> subscript_compiler::CheckOptions {
        let mut options = subscript_compiler::CheckOptions::default();
        options.enabled_modules = self
            .enabled_modules
            .iter()
            .map(|m| (*m).to_owned())
            .collect();
        options
    }

    /// Makes `libraries` available to foreign calls.
    #[must_use]
    pub fn with_native_libraries(mut self, libraries: &'a [NativeLibrary]) -> Self {
        self.native_libraries = libraries;
        self
    }
}

/// Output from one configured tier run.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct RunOutput {
    /// Exact stdout bytes.
    pub stdout: Vec<u8>,
    /// Development-tier Context accounting when requested.
    pub memory_accounting: Option<JitMemoryAccounting>,
}

/// Failure while emitting checked HIR as C.
#[derive(Debug)]
#[non_exhaustive]
pub enum EmitCError {
    /// The runner entry was rejected by the checker.
    Diagnostic(subscript_compiler::Diagnostic),
    /// C lowering or transcription failed.
    Emission(String),
}

impl std::fmt::Display for EmitCError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Diagnostic(diagnostic) => {
                write!(f, "{diagnostic}\n{}", diagnostic.detail_lines())
            }
            Self::Emission(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for EmitCError {}

impl From<String> for EmitCError {
    fn from(message: String) -> Self {
        Self::Emission(message)
    }
}

/// Lowers checked HIR to verified LIR and emits ship-tier C.
///
/// # Errors
///
/// Returns an error for discovery HIR, invalid LIR, unsupported target
/// transcription, or a missing exported `main(): void`.
pub fn emit_c(module: &subscript_compiler::hir::Module) -> Result<CProgram, EmitCError> {
    emit_c_program(module, true)
}

/// Lowers checked HIR to verified LIR and emits host-owned ship-tier C.
///
/// This variant permits an entryless module.
///
/// # Errors
///
/// Returns an error for discovery HIR, invalid LIR, or unsupported target
/// transcription.
pub fn emit_c_without_main(
    module: &subscript_compiler::hir::Module,
) -> Result<CProgram, EmitCError> {
    emit_c_program(module, false)
}

fn emit_c_program(
    module: &subscript_compiler::hir::Module,
    with_main: bool,
) -> Result<CProgram, EmitCError> {
    reject_discovery_hir_for_c(module)?;
    if with_main {
        module.runner_main().map_err(EmitCError::Diagnostic)?;
    }
    let lir = lir::lower_module(module)
        .map_err(|error| format!("internal error: LIR construction failed: {error}"))?;
    cemit::emit_lir_c(&lir, with_main).map_err(EmitCError::Emission)
}

fn reject_discovery_hir_for_c(module: &subscript_compiler::hir::Module) -> Result<(), String> {
    if let Some(import) = module.poisoned_imports.first() {
        return Err(format!(
            "cannot emit discovery HIR: poisoned import `{}`",
            import.module
        ));
    }
    Ok(())
}
pub use native::NativeLibrary;
pub use reload::{declaration_hash, DeclarationHash, EntryArg, ReloadError, ReloadSession};

#[cfg(test)]
mod tests {
    use super::*;
    use subscript_compiler::SourceFile;
    use subscript_runtime::TrapKind;

    #[test]
    fn embedder_displays_stop_at_cli_item_limit() {
        let diagnostics = (0..subscript_compiler::MAX_ITEMS + 1)
            .map(|index| {
                subscript_compiler::Diagnostic::new(
                    subscript_compiler::RuleCode::S100,
                    format!("item {index}"),
                    subscript_compiler::Pos::new("test.ts", 1, 1),
                )
            })
            .collect::<Vec<_>>();
        for text in [
            RunError::Rejected(diagnostics.clone()).to_string(),
            ReloadError::Rejected(diagnostics.clone()).to_string(),
            EmitCFilesError::Diagnostics(diagnostics).to_string(),
        ] {
            assert_eq!(
                text.matches("= rule:").count(),
                subscript_compiler::MAX_ITEMS
            );
            assert!(text.contains("item 199"));
            assert!(!text.contains("item 200"));
        }
    }

    #[test]
    fn configured_tier_runs_use_the_default_contract() {
        let files = [SourceFile::new(
            "configured.ts",
            "export function main(): void { print(\"configured\"); }\n",
        )];
        let jit = run_jit_configured(&files, RunConfig::default()).expect("configured JIT run");
        let ship =
            run_c_aot_configured(&files, RunConfig::default()).expect("configured C-AOT run");
        assert_eq!(jit.stdout, b"configured\n");
        assert_eq!(ship.stdout, jit.stdout);
        assert!(jit.memory_accounting.is_none());
        assert!(ship.memory_accounting.is_none());
    }

    /// The reference interpreter runs one lowered module and answers
    /// its captured stdout.
    #[test]
    fn the_interpreter_runs_a_lowered_module() {
        use subscript_compiler::check_program;

        let files = [SourceFile::new(
            "interpreted.ts",
            "function step(value: i32): i32 {\n\
             \x20 return value + 1;\n\
             }\n\
             export function main(): void {\n\
             \x20 let total: i32 = 0;\n\
             \x20 for (let index: i32 = 0; index < 4; index = index + 1) {\n\
             \x20   total = step(total);\n\
             \x20 }\n\
             \x20 print(`${total}`);\n\
             }\n",
        )];
        let hir = check_program(&files).expect("the source checks");
        let lir = lir::lower_module(&hir).expect("the source lowers");
        let output = interpreter::interpret(&lir).expect("the interpreter runs the module");
        assert_eq!(output, b"4\n");
    }

    /// The [`RunConfig`] builder sets its own field and leaves the rest
    /// at the default contract.
    #[test]
    fn run_config_builders_set_one_field_each() {
        let default = RunConfig::default();
        assert!(default.native_libraries.is_empty());
        assert_eq!(default.fail_alloc_after, None);

        // SAFETY: the library declares no symbol, so no run reads an
        // address of it.
        let library = unsafe {
            NativeLibrary::new(
                vec![std::path::PathBuf::from("include")],
                Vec::new(),
                Vec::new(),
            )
        };
        let libraries = [library];
        let with_libraries = default.with_native_libraries(&libraries);
        assert_eq!(with_libraries.native_libraries.len(), 1);
        assert_eq!(
            with_libraries.native_libraries[0]
                .include_directories()
                .collect::<Vec<_>>(),
            [std::path::Path::new("include")]
        );
        assert_eq!(with_libraries.fail_alloc_after, None);
    }

    fn run(src: &str) -> Result<Vec<u8>, RunError> {
        run_jit(&[SourceFile::new("test.ts", src)])
    }

    fn run_ok(src: &str) -> String {
        match run(src) {
            Ok(bytes) => String::from_utf8(bytes).expect("utf-8 output"),
            Err(e) => panic!("run failed: {e}"),
        }
    }

    fn run_trap(src: &str) -> TrapReport {
        match run(src) {
            Err(RunError::Trap(t)) => t,
            Ok(out) => panic!(
                "expected a trap, got output {:?}",
                String::from_utf8_lossy(&out)
            ),
            Err(e) => panic!("expected a trap, got {e}"),
        }
    }

    fn run_freed_handle_trap(src: &str) -> TrapReport {
        match run_jit_with_memory_accounting(&[SourceFile::new("test.ts", src)], true) {
            Err(RunError::Trap(t)) => t,
            Ok((out, _)) => panic!(
                "expected a freed-handle trap, got output {:?}",
                String::from_utf8_lossy(&out)
            ),
            Err(e) => panic!("expected a freed-handle trap, got {e}"),
        }
    }

    #[test]
    fn oversized_accumulated_frame_is_rejected_before_cranelift() {
        // The constructor carries the field value, so the frame limit is
        // the only rule the source reaches (compiler.md §108.1 rule 1).
        let source = "\
@ValueType
class Accumulated {
  prefix: FixedArray<u8, 2147483640>;
  constructor(prefix: FixedArray<u8, 2147483640>) {
    this.prefix = prefix;
  }
}
function build(source: FixedArray<u8, 2147483640>): void {
  const a: Accumulated = new Accumulated(source);
  print(`${a.prefix.length}`);
}
export function main(): void {}
";
        let files = [SourceFile::new("frame.ts", source)];
        match run_jit(&files) {
            Err(RunError::Rejected(diagnostics)) => {
                assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
                assert!(
                    diagnostics.iter().any(|diagnostic| {
                        diagnostic.code == subscript_compiler::RuleCode::S100
                            && diagnostic.message.contains("2147483632 bytes")
                    }),
                    "missing frame-limit S100: {diagnostics:?}"
                );
            }
            other => panic!("oversized frame reached the backend: {other:?}"),
        }
    }

    #[test]
    fn date_field_codes_agree_between_compiler_and_runtime() {
        // The subscript_rt_date_get contract: the checker/codegen field codes
        // (hir::DateFn::field_code) and the runtime's FIELD_* constants
        // are one table. This crate sees both crates, so it holds the
        // cross-check.
        use subscript_compiler::hir::DateFn;
        use subscript_runtime::date;
        let pairs = [
            (DateFn::GetUtcFullYear, date::FIELD_FULL_YEAR),
            (DateFn::GetUtcMonth, date::FIELD_MONTH),
            (DateFn::GetUtcDate, date::FIELD_DATE),
            (DateFn::GetUtcDay, date::FIELD_DAY),
            (DateFn::GetUtcHours, date::FIELD_HOURS),
            (DateFn::GetUtcMinutes, date::FIELD_MINUTES),
            (DateFn::GetUtcSeconds, date::FIELD_SECONDS),
            (DateFn::GetUtcMilliseconds, date::FIELD_MILLISECONDS),
        ];
        for (f, code) in pairs {
            assert_eq!(f.field_code(), Some(code), "field code of {}", f.name());
        }
    }

    #[test]
    fn each_tier_reads_the_one_array_element_kind_table() {
        use subscript_compiler::hir::ArrElemKind;
        use subscript_compiler::types::{Absence, ClassId};
        use subscript_compiler::Type;
        let module = lir::lower_module(
            &subscript_compiler::check_program(&[subscript_compiler::SourceFile::new(
                "kinds.ts",
                "class R { x: i32 = 0; }\n@ValueType\nclass V { x: i32 = 0; }\n\
                 export function main(): void {}\n",
            )])
            .expect("the program checks clean"),
        )
        .expect("the program lowers");
        let nullable = |ty| Type::Nullable(Box::new(ty), Absence::Null);
        let reference = module
            .classes
            .iter()
            .find(|class| !class.is_value)
            .map_or(ClassId(0), |class| class.id);
        for (ty, kind) in [
            (Type::Str, ArrElemKind::Str),
            (nullable(Type::Str), ArrElemKind::Str),
            (nullable(Type::Class(reference)), ArrElemKind::Int),
            (Type::Class(reference), ArrElemKind::Int),
            (Type::I32, ArrElemKind::SignedInt),
            (
                Type::StringAlias(subscript_compiler::StringAliasId(0)),
                ArrElemKind::SignedInt,
            ),
            (Type::F64, ArrElemKind::F64),
        ] {
            assert_eq!(lir_types::array_element_kind(&module, &ty), Ok(kind.code()));
            assert_eq!(interpreter::array_elem_kind(&ty, &module), kind.code());
        }
        // Control: a function value has no element kind.
        let function = Type::Func(Box::new(subscript_compiler::types::FuncType {
            callback_typedef: None,
            params: Vec::new(),
            ret: Type::Void,
        }));
        assert!(lir_types::array_element_kind(&module, &function).is_err());
    }

    #[test]
    fn arr_kind_codes_agree_between_compiler_and_runtime() {
        // The subscript_rt_arr_* tag contract (stdlib.md §9): the compiler's
        // ArrElemKind/ArrFmtKind codes and the runtime arrops decoders
        // are one table. This crate sees both crates, so it holds the
        // cross-check.
        use subscript_compiler::hir::{ArrElemKind, ArrFmtKind};
        use subscript_runtime::arrops::{ElemKind, FmtKind};
        for (compiler, runtime) in [
            (ArrElemKind::Int, ElemKind::Int),
            (ArrElemKind::F32, ElemKind::F32),
            (ArrElemKind::F64, ElemKind::F64),
            (ArrElemKind::Str, ElemKind::Str),
            (ArrElemKind::F16, ElemKind::F16),
            (ArrElemKind::SignedInt, ElemKind::SignedInt),
        ] {
            assert_eq!(
                ElemKind::from_u32(compiler.code()),
                Some(runtime),
                "elem kind {compiler:?}"
            );
        }
        for (compiler, runtime) in [
            (ArrFmtKind::I32, FmtKind::I32),
            (ArrFmtKind::U32, FmtKind::U32),
            (ArrFmtKind::I64, FmtKind::I64),
            (ArrFmtKind::U64, FmtKind::U64),
            (ArrFmtKind::F32, FmtKind::F32),
            (ArrFmtKind::F64, FmtKind::F64),
            (ArrFmtKind::Bool, FmtKind::Bool),
            (ArrFmtKind::Str, FmtKind::Str),
            (ArrFmtKind::I8, FmtKind::I8),
            (ArrFmtKind::U8, FmtKind::U8),
            (ArrFmtKind::I16, FmtKind::I16),
            (ArrFmtKind::U16, FmtKind::U16),
            (ArrFmtKind::F16, FmtKind::F16),
        ] {
            assert_eq!(
                FmtKind::from_u32(compiler.code()),
                Some(runtime),
                "format kind {compiler:?}"
            );
        }
    }

    #[test]
    fn assoc_key_kind_codes_agree_between_compiler_and_runtime() {
        use subscript_compiler::hir::AssocKeyKind;
        use subscript_runtime::assocops::KeyKind;
        for (compiler, runtime) in [
            (AssocKeyKind::Bits, KeyKind::Bits),
            (AssocKeyKind::F32, KeyKind::F32),
            (AssocKeyKind::F64, KeyKind::F64),
            (AssocKeyKind::Str, KeyKind::Str),
            (AssocKeyKind::Ref, KeyKind::Ref),
        ] {
            assert_eq!(
                KeyKind::from_u32(compiler.code()),
                Some(runtime),
                "association key kind {compiler:?}"
            );
        }
    }

    #[test]
    fn hello_prints_to_the_sink() {
        assert_eq!(
            run_ok("export function main(): void {\n  print(\"hello\");\n}\n"),
            "hello\n"
        );
    }

    #[test]
    fn rejected_programs_surface_diagnostics() {
        let err = run("const x: number = 1;\n");
        assert!(matches!(err, Err(RunError::Rejected(_))));
    }

    #[test]
    fn oversized_fixed_array_is_rejected_before_layout() {
        let err = run(
            "@ValueType\nclass Big {\n  data: FixedArray<u8, 4294967295>;\n}\n\
             export function main(): void {\n  const b: Big = new Big();\n  \
             print(`${b.data.length}`);\n}\n",
        );
        match err {
            Err(RunError::Rejected(diagnostics)) => {
                assert_eq!(diagnostics[0].code, subscript_compiler::RuleCode::S100);
                assert_eq!((diagnostics[0].pos.line, diagnostics[0].pos.col), (3, 9));
                assert!(diagnostics[0].message.contains("2147483647 bytes"));
            }
            other => panic!("expected a checker rejection, got {other:?}"),
        }
    }

    #[test]
    fn sized_arithmetic_and_q14_formatting() {
        let out = run_ok(
            "export function main(): void {\n  const a: i32 = -7;\n  const b: u32 = 4294967295;\n  const c: i64 = 1;\n  let d: u64 = 0;\n  d -= 1;\n  print(`${a},${b},${c - 2},${d}`);\n}\n",
        );
        // The u64 literal surface caps at 2^53-1, so u64::MAX is built
        // by wraparound (two's complement per C3).
        assert_eq!(out, "-7,4294967295,-1,18446744073709551615\n");
    }

    #[test]
    fn q18_bitwise_is_true_64_bit() {
        let out = run_ok(
            "export function main(): void {\n  const one: u64 = 1;\n  const high: u64 = one << 40;\n  const mixed: u64 = high | 255;\n  print(`${high},${mixed},${~one}`);\n}\n",
        );
        assert_eq!(out, "1099511627776,1099511628031,18446744073709551614\n");
    }

    #[test]
    fn f32_arithmetic_stays_in_f32() {
        // 16777216f32 + 1 == 16777216 in f32; computing in f64 and
        // rounding would give 16777217 (a22's checksum depends on
        // true f32 arithmetic).
        let out = run_ok(
            "export function main(): void {\n  const big: f32 = 16777216.0;\n  const one: f32 = 1.0;\n  print(`${big + one}`);\n}\n",
        );
        assert_eq!(out, "16777216\n");
    }

    #[test]
    fn division_by_zero_traps_with_position() {
        let t = run_trap(
            "function f(d: i32): i32 {\n  return 10 / d;\n}\nexport function main(): void {\n  print(`${f(0)}`);\n}\n",
        );
        assert_eq!(t.rule, TrapKind::DivisionByZero);
        assert_eq!(t.pos.file, "test.ts");
        assert_eq!(t.pos.line, 2);
    }

    #[test]
    fn signed_division_min_by_minus_one_wraps() {
        let out = run_ok(
            "export function main(): void {\n  let x: i32 = -2147483648;\n  let d: i32 = -1;\n  print(`${x / d},${x % d}`);\n}\n",
        );
        assert_eq!(out, "-2147483648,0\n");
    }

    #[test]
    fn array_oob_traps_at_the_index_expression() {
        let t = run_trap(
            "export function main(): void {\n  const xs: i32[] = [1, 2];\n  print(`${xs[5]}`);\n}\n",
        );
        assert_eq!(t.rule, TrapKind::IndexOutOfBounds);
        assert_eq!(t.pos.line, 3);
    }

    #[test]
    fn empty_pop_traps() {
        let t =
            run_trap("export function main(): void {\n  const xs: i32[] = [];\n  xs.pop();\n}\n");
        assert_eq!(t.rule, TrapKind::EmptyPop);
    }

    #[test]
    fn fixed_array_oob_traps() {
        let t = run_trap(
            "export function main(): void {\n  const xs: FixedArray<i32, 3> = [1, 2, 3];\n  let i: i32 = 7;\n  print(`${xs[i]}`);\n}\n",
        );
        assert_eq!(t.rule, TrapKind::IndexOutOfBounds);
    }

    #[test]
    fn string_slice_off_boundary_traps() {
        let t = run_trap(
            "export function main(): void {\n  const s: string = \"h\\u00e9llo\";\n  print(s.slice(0, 2));\n}\n",
        );
        assert_eq!(t.rule, TrapKind::StringSlice);
        assert_eq!(t.pos.line, 3);
    }

    #[test]
    fn double_delete_traps() {
        let t = run_freed_handle_trap(
            "class C { x: i32; constructor() { this.x = 1; } }\nexport function main(): void {\n  const c: C = new C();\n  Context.free(c);\n  Context.free(c);\n}\n",
        );
        assert_eq!(t.rule, TrapKind::DoubleDelete);
        assert_eq!(t.message, "Context.free of an already-deleted allocation");
        assert_eq!(
            (t.pos.file.as_str(), t.pos.line, t.pos.col),
            ("test.ts", 5, 3)
        );
    }

    #[test]
    fn use_after_delete_traps() {
        let t = run_freed_handle_trap(
            "class C { x: i32; constructor() { this.x = 1; } }\nexport function main(): void {\n  const c: C = new C();\n  Context.free(c);\n  print(`${c.x}`);\n}\n",
        );
        assert_eq!(t.rule, TrapKind::UseAfterDelete);
        assert_eq!(t.message, "use of a deleted allocation");
        assert_eq!(
            (t.pos.file.as_str(), t.pos.line, t.pos.col),
            ("test.ts", 5, 12)
        );
    }

    #[test]
    fn map_and_set_use_after_delete_trap() {
        for (kind, src) in [
            (
                "Map",
                "export function main(): void {\n  const value: Map<i32, i32> = new Map<i32, i32>();\n  Context.free(value);\n  print(`${value.size}`);\n}\n",
            ),
            (
                "Set",
                "export function main(): void {\n  const value: Set<i32> = new Set<i32>();\n  Context.free(value);\n  print(`${value.size}`);\n}\n",
            ),
        ] {
            let t = run_freed_handle_trap(src);
            assert_eq!(t.rule, TrapKind::UseAfterDelete, "{kind}");
            assert_eq!(t.message, "use of a deleted allocation", "{kind}");
            assert_eq!(
                (t.pos.file.as_str(), t.pos.line, t.pos.col),
                ("test.ts", 4, 12),
                "{kind}"
            );
        }
    }

    #[test]
    fn value_class_copies_on_assign_and_pass() {
        let out = run_ok(
            "@ValueType\nclass V { x: i32; constructor(x: i32) { this.x = x; } }\nfunction bump(v: V): i32 {\n  v.x += 100;\n  return v.x;\n}\nexport function main(): void {\n  const a: V = new V(1);\n  const b: V = a;\n  b.x = 9;\n  print(`${a.x},${b.x},${bump(a)},${a.x}`);\n}\n",
        );
        assert_eq!(out, "1,9,101,1\n");
    }

    #[test]
    fn default_parameters_fill_at_the_call_site() {
        let out = run_ok(
            "function scale(v: i32, k: i32 = 3): i32 {\n  return v * k;\n}\nexport function main(): void {\n  print(`${scale(7)},${scale(7, 4)}`);\n}\n",
        );
        assert_eq!(out, "21,28\n");
    }

    #[test]
    fn function_pointers_and_capturing_lambdas() {
        let out = run_ok(
            "function inc(x: i32): i32 {\n  return x + 1;\n}\nfunction apply(f: (x: i32) => i32, v: i32): i32 {\n  return f(v);\n}\nexport function main(): void {\n  const k: i32 = 5;\n  const addK: (x: i32) => i32 = (x: i32): i32 => x + k;\n  print(`${apply(inc, 8)},${apply(addK, 8)}`);\n}\n",
        );
        assert_eq!(out, "9,13\n");
    }

    #[test]
    fn generator_drives_to_done_with_zeroed_value() {
        let out = run_ok(
            "function* seq(limit: i32) {\n  for (let v: i32 = 1; v <= limit; v += 1) {\n    yield v;\n  }\n}\nexport function main(): void {\n  const g = seq(3);\n  let total: i32 = 0;\n  let steps: i32 = 0;\n  while (true) {\n    const s = g.next();\n    if (s.done) {\n      total += s.value;\n      break;\n    }\n    total += s.value;\n    steps += 1;\n  }\n  const t = g.next();\n  print(`${total},${steps},${t.done},${t.value}`);\n}\n",
        );
        // 1+2+3 plus a zeroed value at done; done stays done.
        assert_eq!(out, "6,3,true,0\n");
    }

    #[test]
    fn generator_frame_offsets_survive_dead_code_lets() {
        // `let`s after a terminator are counted by the frame pre-pass
        // but never lowered; the offset cursor must stay aligned.
        let out = run_ok(
            "function* seq() {\n  let i: i32 = 0;\n  while (i < 2) {\n    yield i;\n    i += 1;\n    continue;\n    const deadA: i64 = 9;\n    const deadB: i32 = 1;\n  }\n  const tail: i32 = 40 + i;\n  yield tail;\n}\nexport function main(): void {\n  const g = seq();\n  let total: i32 = 0;\n  while (true) {\n    const s = g.next();\n    if (s.done) {\n      break;\n    }\n    total += s.value;\n  }\n  print(`${total}`);\n}\n",
        );
        // 0 + 1 + (40 + 2)
        assert_eq!(out, "43\n");
    }

    #[test]
    fn collect_after_dropping_the_last_reference_is_safe() {
        let out = run_ok(
            "class T { id: i32; constructor(id: i32) { this.id = id; } }\nexport function main(): void {\n  let t: T | null = new T(17);\n  if (t !== null) {\n    print(`${t.id}`);\n  }\n  t = null;\n  Context.collect();\n  print(\"ok\");\n}\n",
        );
        assert_eq!(out, "17\nok\n");
    }

    #[test]
    fn collect_keeps_rooted_locals_alive() {
        let out = run_ok(
            "class T { id: i32; constructor(id: i32) { this.id = id; } }\nexport function main(): void {\n  const t: T = new T(5);\n  Context.collect();\n  print(`${t.id}`);\n}\n",
        );
        assert_eq!(out, "5\n");
    }

    #[test]
    fn string_equality_is_by_content() {
        let out = run_ok(
            "export function main(): void {\n  const a: string = \"al\" + \"pha\";\n  const b: string = \"alpha\";\n  if (a === b) {\n    print(\"same\");\n  }\n  if (a !== \"beta\") {\n    print(\"diff\");\n  }\n}\n",
        );
        assert_eq!(out, "same\ndiff\n");
    }

    #[test]
    fn two_file_programs_link_across_modules() {
        let out = run_jit(&[
            SourceFile::entry(
                "main.ts",
                "import { double } from \"./util\";\nexport function main(): void {\n  print(`${double(21)}`);\n}\n",
            ),
            SourceFile::new(
                "util.ts",
                "export function double(x: i32): i32 {\n  return x * 2;\n}\n",
            ),
        ])
        .expect("two-file run");
        assert_eq!(out, b"42\n");
    }

    #[test]
    fn global_state_persists_across_calls() {
        let out = run_ok(
            "let counter: i32 = 10;\nfunction bump(): i32 {\n  counter += 1;\n  return counter;\n}\nexport function main(): void {\n  print(`${bump()},${bump()},${counter}`);\n}\n",
        );
        assert_eq!(out, "11,12,12\n");
    }

    // ----- lowering regression tests -----

    #[test]
    fn m1_reference_held_only_in_a_fixed_array_survives_collect() {
        // GC root coverage: the only handle to the C instance lives
        // inside a FixedArray local; Context.collect() must not free it.
        let out = run_ok(
            "class C { x: i32; constructor(x: i32) { this.x = x; } }\nexport function main(): void {\n  const xs: FixedArray<C, 1> = [new C(7)];\n  Context.collect();\n  print(`${xs[0].x}`);\n}\n",
        );
        assert_eq!(out, "7\n");
    }

    #[test]
    fn m1_string_held_only_in_an_aggregate_survives_collect() {
        // The concatenation result is not interned; the FixedArray
        // interior is its only reference.
        let out = run_ok(
            "export function main(): void {\n  const parts: FixedArray<string, 2> = [\"al\" + \"pha\", \"beta\"];\n  Context.collect();\n  print(parts[0] + parts[1]);\n}\n",
        );
        assert_eq!(out, "alphabeta\n");
    }

    #[test]
    fn m1_iter_result_string_survives_collect() {
        let out = run_ok(
            "function* words() {\n  yield \"al\" + \"pha\";\n}\nexport function main(): void {\n  const g = words();\n  const s = g.next();\n  Context.collect();\n  print(s.value);\n}\n",
        );
        assert_eq!(out, "alpha\n");
    }

    #[test]
    fn m1_aggregate_params_are_rooted_in_the_callee() {
        // The caller's argument temp is not a root; the callee must
        // root its own copy before running Context.collect().
        let out = run_ok(
            "class C { x: i32; constructor(x: i32) { this.x = x; } }\nfunction probe(xs: FixedArray<C, 1>): i32 {\n  Context.collect();\n  return xs[0].x;\n}\nexport function main(): void {\n  print(`${probe([new C(9)])}`);\n}\n",
        );
        assert_eq!(out, "9\n");
    }

    #[test]
    fn m2_generator_with_unreachable_yield_after_continue() {
        let out = run_ok(
            "function* seq() {\n  let i: i32 = 0;\n  while (i < 2) {\n    yield i;\n    i += 1;\n    continue;\n    yield 99;\n  }\n}\nexport function main(): void {\n  const g = seq();\n  let total: i32 = 0;\n  while (true) {\n    const s = g.next();\n    if (s.done) {\n      break;\n    }\n    total += s.value;\n  }\n  print(`${total}`);\n}\n",
        );
        assert_eq!(out, "1\n");
    }

    #[test]
    fn m2_unreachable_yield_inside_dead_if_arm_after_return() {
        let out = run_ok(
            "function* seq() {\n  yield 4;\n  return;\n  if (true) {\n    yield 99;\n  }\n}\nexport function main(): void {\n  const g = seq();\n  let total: i32 = 0;\n  while (true) {\n    const s = g.next();\n    if (s.done) {\n      break;\n    }\n    total += s.value;\n  }\n  print(`${total}`);\n}\n",
        );
        assert_eq!(out, "4\n");
    }

    #[test]
    fn n3_assignment_rhs_that_grows_the_array_is_not_lost() {
        // xs starts at len 4 == capacity; grow() reallocates the
        // element storage, so the element address must be resolved
        // after the RHS runs.
        let out = run_ok(
            "let xs: i32[] = [];\nfunction grow(): i32 {\n  for (let i: i32 = 0; i < 60; i += 1) {\n    xs.push(0);\n  }\n  return 42;\n}\nexport function main(): void {\n  xs.push(1);\n  xs.push(2);\n  xs.push(3);\n  xs.push(4);\n  xs[0] = grow();\n  print(`${xs[0]},${xs.length}`);\n}\n",
        );
        assert_eq!(out, "42,64\n");
    }

    #[test]
    fn n4_trap_inside_a_generator_unwinds_to_a_report() {
        // The resume unwind path stores the terminal state and must
        // hand the trap back through `.next()` and `main`.
        let t = run_trap(
            "function* bad() {\n  const xs: i32[] = [1];\n  yield xs[5];\n}\nexport function main(): void {\n  const g = bad();\n  const s = g.next();\n  print(`${s.value}`);\n}\n",
        );
        assert_eq!(t.rule, TrapKind::IndexOutOfBounds);
        assert_eq!(t.pos.line, 3);
    }

    #[test]
    fn n2_forward_nested_value_classes_run_correctly() {
        // Outer embeds Inner declared after it; the layout must be
        // computed by resolving the forward reference.
        let out = run_ok(
            "@ValueType\nclass Outer { inner: Inner; pad: f32;\n  constructor(inner: Inner, pad: f32) { this.inner = inner; this.pad = pad; }\n}\n@ValueType\nclass Inner { x: f64;\n  constructor(x: f64) { this.x = x; }\n}\nexport function main(): void {\n  const o: Outer = new Outer(new Inner(2.5), 1.0);\n  print(`${o.inner.x},${o.pad}`);\n}\n",
        );
        assert_eq!(out, "2.5,1\n");
    }

    #[test]
    fn n2_value_class_cycle_is_an_internal_error_not_a_crash() {
        let err = run(
            "@ValueType\nclass S { s: S;\n  constructor(s: S) { this.s = s; }\n}\nexport function main(): void {}\n",
        );
        match err {
            Err(RunError::Internal(msg)) => assert!(msg.contains("cycle"), "got: {msg}"),
            other => panic!("expected an internal error, got {other:?}"),
        }
    }

    #[test]
    fn r34_mixed_bytes_clear_padding_on_both_tiers() {
        let source = "@ValueType({ align: 16 })\nclass Vec3f {\n  x: f32 = 0.0; y: f32 = 0.0; z: f32 = 0.0;\n  constructor(x: f32, y: f32, z: f32) { this.x = x; this.y = y; this.z = z; }\n}\n@ValueType\nclass Mixed {\n  a: f32 = 0.0; p: Vec3f = new Vec3f(0.0, 0.0, 0.0);\n  constructor(a: f32, p: Vec3f) { this.a = a; this.p = p; }\n}\nexport function main(): void {\n  const mixed: Mixed = new Mixed(1.0, new Vec3f(2.0, 3.0, 4.0));\n  print(Context.bytesOf<Mixed>(mixed).join(\",\"));\n  const source: u8[] = [255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255];\n  const decoded: Mixed = Context.fromBytes<Mixed>(source, 0);\n  print(Context.bytesOf<Mixed>(decoded).join(\",\"));\n}\n";
        let files = [SourceFile::new("test.ts", source)];
        let expected = b"0,0,128,63,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,64,0,0,64,64,0,0,128,64,0,0,0,0\n255,255,255,255,0,0,0,0,0,0,0,0,0,0,0,0,255,255,255,255,255,255,255,255,255,255,255,255,0,0,0,0\n";
        let jit = run_jit(&files).expect("dev Context bytes run");
        let ship = run_c_aot(&files).expect("ship Context bytes run");
        assert_eq!(jit, expected);
        assert_eq!(ship, expected);
    }

    #[test]
    fn nan_and_infinity_spellings() {
        let out = run_ok(
            "export function main(): void {\n  const zero: f64 = 0.0;\n  const one: f64 = 1.0;\n  print(`${zero / zero},${one / zero},${-one / zero},${-zero}`);\n}\n",
        );
        assert_eq!(out, "NaN,Infinity,-Infinity,0\n");
    }

    // ----- bounds-check elimination: safety net (compiler.md §10) -----
    //
    // Proven-in-range FixedArray indices lose their check; every index
    // the analysis cannot prove must still trap at its TS position.

    #[test]
    fn proven_induction_indices_compute_the_right_sum() {
        // Nested counted loops with `r*4+c` in [0,15]: every access is
        // proven and elided, and the result must still be correct
        // (0+1+...+15 = 120).
        let out = run_ok(
            "export function main(): void {\n  const m: FixedArray<i32, 16> = [0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15];\n  let sum: i32 = 0;\n  for (let r: i32 = 0; r < 4; r += 1) {\n    for (let c: i32 = 0; c < 4; c += 1) {\n      sum += m[r * 4 + c];\n    }\n  }\n  print(`${sum}`);\n}\n",
        );
        assert_eq!(out, "120\n");
    }

    #[test]
    fn proven_last_element_is_elided_and_correct() {
        // Boundary: the counter reaches exactly the last valid index
        // (n-1); the check is elided and the last element is read.
        let out = run_ok(
            "export function main(): void {\n  const xs: FixedArray<i32, 4> = [10, 20, 30, 40];\n  let sum: i32 = 0;\n  for (let i: i32 = 0; i < 4; i += 1) {\n    sum += xs[i];\n  }\n  print(`${sum}`);\n}\n",
        );
        assert_eq!(out, "100\n");
    }

    #[test]
    fn dynamic_index_from_argument_still_traps() {
        // The index is a parameter — unprovable — so the check stays and
        // fires at the indexing expression's position.
        let t = run_trap(
            "function at(xs: FixedArray<i32, 3>, i: i32): i32 {\n  return xs[i];\n}\nexport function main(): void {\n  const xs: FixedArray<i32, 3> = [1, 2, 3];\n  print(`${at(xs, 5)}`);\n}\n",
        );
        assert_eq!(t.rule, TrapKind::IndexOutOfBounds);
        assert_eq!(t.pos.line, 2);
    }

    #[test]
    fn loop_with_runtime_bound_still_traps() {
        // The loop bound is a parameter, so the counter's range is not
        // proven and the check stays; it fires when i reaches 3.
        let t = run_trap(
            "function fill(xs: FixedArray<i32, 3>, n: i32): i32 {\n  let total: i32 = 0;\n  for (let i: i32 = 0; i < n; i += 1) {\n    total += xs[i];\n  }\n  return total;\n}\nexport function main(): void {\n  const xs: FixedArray<i32, 3> = [1, 2, 3];\n  print(`${fill(xs, 5)}`);\n}\n",
        );
        assert_eq!(t.rule, TrapKind::IndexOutOfBounds);
        assert_eq!(t.pos.line, 4);
    }

    #[test]
    fn loop_counter_from_negative_start_still_traps() {
        // A counter proven to be [-1, 2] is not in [0, n): the check
        // stays and fires on the first (i == -1) iteration.
        let t = run_trap(
            "export function main(): void {\n  const xs: FixedArray<i32, 3> = [1, 2, 3];\n  let sink: i32 = 0;\n  for (let i: i32 = -1; i < 3; i += 1) {\n    sink += xs[i];\n  }\n  print(`${sink}`);\n}\n",
        );
        assert_eq!(t.rule, TrapKind::IndexOutOfBounds);
        assert_eq!(t.pos.line, 5);
    }

    #[test]
    fn reassigned_counter_is_not_proven_and_still_traps() {
        // The body mutates the counter outside the step, so it is no
        // longer monotonic: the analysis must decline the proof and keep
        // the check, which fires when the mutated index leaves range.
        // Without the reassignment guard the counter would be wrongly
        // proven [0,2] and the out-of-range read would go unchecked.
        let t = run_trap(
            "export function main(): void {\n  const xs: FixedArray<i32, 3> = [1, 2, 3];\n  let out: i32 = 0;\n  for (let i: i32 = 0; i < 3; i += 1) {\n    i += 5;\n    out += xs[i];\n  }\n  print(`${out}`);\n}\n",
        );
        assert_eq!(t.rule, TrapKind::IndexOutOfBounds);
        assert_eq!(t.pos.line, 6);
    }

    #[test]
    fn constant_out_of_range_index_stays_a_checker_error() {
        // A constant literal index equal to the length is a checker
        // error (S100). The bounds-check elimination must never turn a
        // rejected program into an unchecked access. The checker owns a
        // constant out-of-range index; every non-constant index the
        // analysis cannot prove is a runtime trap (the tests above).
        let err = run(
            "export function main(): void {\n  const xs: FixedArray<i32, 3> = [1, 2, 3];\n  print(`${xs[3]}`);\n}\n",
        );
        assert!(
            matches!(err, Err(RunError::Rejected(_))),
            "expected a checker rejection, got {err:?}"
        );
    }
}

#[cfg(test)]
mod postfix_update_tests;

#[cfg(test)]
mod seq_lowering_tests;

mod async_inspection;
pub use async_inspection::AsyncTaskInfo;

#[cfg(test)]
mod finally_tests;

#[cfg(test)]
mod private_name_tests;

#[cfg(test)]
mod raw_registration_tests {
    #[test]
    fn file_provider_builder_copies_provider() {
        let provider = subscript_runtime::ffi::FileProvider::default();
        // SAFETY: the default provider has no userdata or callbacks (section 263).
        let config = unsafe { super::RunConfig::default().with_file_provider(provider) };
        assert!(config.file_provider.is_some());
    }
}

#[cfg(test)]
mod position_operand_tests;
