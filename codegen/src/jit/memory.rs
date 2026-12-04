//! One dev-JIT module is one reservation (`specs/blocks/compiler.md`
//! §110).
//!
//! `JITBuilder::with_isa` refuses position-independent code, so a call
//! from a module's code to the module's own data carries a 32-bit
//! displacement. Separate mappings put no bound on that displacement.
//! An `ArenaMemoryProvider` reserves one contiguous region per module
//! and carves the code, read-write, and read-only segments from it, so
//! the module's own reservation bounds the displacement.

use std::io;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use cranelift_jit::{ArenaMemoryProvider, BranchProtection, JITBuilder, JITMemoryProvider};
use cranelift_module::ModuleResult;

use crate::lower::internal;

/// The per-module cost in bytes (compiler.md §404 rule 1).
/// The §110 floor comes from reload module `a338-counted-array-holders`.
/// Its 3,897 source bytes require 196,608 bytes after page rounding.
const RESERVATION_FLOOR_BYTES: u64 = 196_608;

/// Source bytes cover data (compiler.md §110 rule 3).
/// The worst source slope was 2.998: 1,583,180 span bytes over 493,178 source bytes,
/// after the measured 104,466-byte floor. Its ceiling is 3.
const SOURCE_BYTES_SLOPE: u64 = 3;

/// Reservation bytes per LIR instruction (compiler.md §404 rule 1).
/// The worst `(span - floor - 3 * source_bytes) / instructions` is 48.794036.
/// `array_alias_measurement_rows_and_zero_controls_release_every_task` sets it:
/// 7,985 source bytes, 1,442 instructions, and a 290,924-byte span.
/// The ceiling is 49 over 2,646 finished debug workspace modules.
/// The span includes code, data, and arena segment gaps.
const RESERVATION_SLOPE: u64 = 49;

/// The margin the reservation holds over the derived size, as a
/// numerator over a denominator (§110 rule 3: 1.5).
const MARGIN_NUMERATOR: u64 = 3;

/// The denominator of the §110 rule 3 margin.
const MARGIN_DENOMINATOR: u64 = 2;

/// Returns the bytes one module reserves for source bytes and LIR instructions
/// (compiler.md §404 rule 1).
pub(crate) fn reservation_bytes(source_bytes: usize, lir_instructions: usize) -> usize {
    let derived = RESERVATION_FLOOR_BYTES
        .saturating_add(SOURCE_BYTES_SLOPE.saturating_mul(source_bytes as u64))
        .saturating_add(RESERVATION_SLOPE.saturating_mul(lir_instructions as u64))
        .saturating_mul(MARGIN_NUMERATOR)
        / MARGIN_DENOMINATOR;
    usize::try_from(derived)
        .unwrap_or(usize::MAX)
        .min(RESERVATION_LIMIT)
}

/// The 1 GiB displacement limit (compiler.md §404 rule 1a).
pub(crate) const RESERVATION_LIMIT: usize = 1 << 30;

/// Doubles an exhausted reservation up to the displacement limit (§404 rule 1a).
pub(crate) fn next_reservation(current: usize) -> Option<usize> {
    (current < RESERVATION_LIMIT).then(|| current.saturating_mul(2).min(RESERVATION_LIMIT))
}

/// One module arena and the sizes for the §110 rule 4 exhaustion report.
struct OneReservation {
    exhausted: Arc<AtomicBool>,
    arena: ArenaMemoryProvider,
    source_bytes: usize,
    lir_instructions: usize,
    reserved_bytes: usize,
    derived_bytes: usize,
}

impl OneReservation {
    /// Names the module's LIR instruction count, the reservation the derivation
    /// gave, and the bytes the module asked for (§110 rule 4).
    fn report(&self, request: usize, result: io::Result<*mut u8>) -> io::Result<*mut u8> {
        result.map_err(|error| {
            self.exhausted.store(true, Ordering::Relaxed);
            io::Error::other(format!(
                "the reservation of one dev-JIT module ran out: module source {} bytes, LIR \
                 {} instructions, derived first reservation {} bytes, last reservation {} bytes, \
                 request {request} bytes; compiler.md §404 rule 1a reservation limit \
                 {RESERVATION_LIMIT} bytes: {error}",
                self.source_bytes, self.lir_instructions, self.derived_bytes, self.reserved_bytes
            ))
        })
    }
}

impl JITMemoryProvider for OneReservation {
    fn allocate_readexec(&mut self, size: usize, align: u64) -> io::Result<*mut u8> {
        let result = self.arena.allocate_readexec(size, align);
        self.report(size, result)
    }

    fn allocate_readwrite(&mut self, size: usize, align: u64) -> io::Result<*mut u8> {
        let result = self.arena.allocate_readwrite(size, align);
        self.report(size, result)
    }

    fn allocate_readonly(&mut self, size: usize, align: u64) -> io::Result<*mut u8> {
        let result = self.arena.allocate_readonly(size, align);
        self.report(size, result)
    }

    unsafe fn free_memory(&mut self) {
        // SAFETY: the caller states that no pointer into this module
        // is live, which is the same condition the arena requires.
        unsafe { self.arena.free_memory() };
    }

    fn finalize(&mut self, branch_protection: BranchProtection) -> ModuleResult<()> {
        self.arena.finalize(branch_protection)
    }
}

/// Counts every function body (compiler.md §404 rule 1).
pub(crate) fn instruction_count(module: &subscript_compiler::lir::Module) -> usize {
    module
        .functions
        .iter()
        .flat_map(|f| &f.blocks)
        .map(|b| b.instructions.len())
        .sum()
}

/// Installs one reservation on `builder` for a module of
/// lowered code (compiler.md §404 rule 1).
///
/// # Errors
///
/// Returns an internal error when the host refuses the reservation.
pub(crate) fn install_reservation(
    builder: &mut JITBuilder,
    source_bytes: usize,
    lirm: &subscript_compiler::lir::Module,
    reserved_bytes: usize,
) -> Result<Arc<AtomicBool>, String> {
    let lir_instructions = instruction_count(lirm);
    let arena = ArenaMemoryProvider::new_with_size(reserved_bytes).map_err(|error| {
        internal(format!(
            "the host refused a dev-JIT reservation of {reserved_bytes} bytes: {error}"
        ))
    })?;
    let exhausted = Arc::new(AtomicBool::new(false));
    builder.memory_provider(Box::new(OneReservation {
        exhausted: exhausted.clone(),
        arena,
        source_bytes,
        lir_instructions,
        reserved_bytes,
        derived_bytes: reservation_bytes(source_bytes, lir_instructions),
    }));
    Ok(exhausted)
}

#[cfg(test)]
mod tests {
    use cranelift_module::{FuncOrDataId, Module};
    use subscript_compiler::SourceFile;

    use super::{instruction_count, reservation_bytes};
    use crate::jit::compile::compile_jit;

    /// An exhausted arena doubles; the 1 GiB limit retains the §110 rule 4 error.
    /// Cost: three arena allocations, no generated code; the test reports elapsed time.
    #[test]
    fn exhausted_reservation_doubles_and_stops_at_the_limit() {
        let start = std::time::Instant::now();
        use super::{install_reservation, next_reservation, RESERVATION_LIMIT};
        use cranelift_jit::{JITBuilder, JITMemoryProvider};
        use std::sync::atomic::Ordering;

        let files = [SourceFile::entry(
            "main.ts",
            "export function main(): void {}",
        )];
        let hir = subscript_compiler::check_program(&files).expect("module checks");
        let lir = crate::lir::lower_module(&hir).expect("module lowers");
        for (reserved, request, fits) in [
            (65_536, 131_072, false),
            (131_072, 131_072, true),
            (RESERVATION_LIMIT, RESERVATION_LIMIT + 1, false),
        ] {
            let mut builder =
                JITBuilder::new(cranelift_module::default_libcall_names()).expect("builder");
            let exhausted =
                install_reservation(&mut builder, 31, &lir, reserved).expect("reservation");
            // Exercise the same provider independently of machine-code size.
            let arena = cranelift_jit::ArenaMemoryProvider::new_with_size(reserved).expect("arena");
            let mut provider = super::OneReservation {
                arena,
                exhausted: exhausted.clone(),
                source_bytes: 31,
                lir_instructions: instruction_count(&lir),
                reserved_bytes: reserved,
                derived_bytes: reservation_bytes(31, instruction_count(&lir)),
            };
            let result = provider.allocate_readexec(request, 1);
            assert_eq!(result.is_ok(), fits);
            assert_eq!(exhausted.load(Ordering::Relaxed), !fits);
            if reserved == 65_536 {
                assert_eq!(next_reservation(reserved), Some(131_072));
            }
            if reserved == RESERVATION_LIMIT {
                assert_eq!(next_reservation(reserved), None);
                let message = result.expect_err("limit fails").to_string();
                assert!(message.contains("the reservation of one dev-JIT module ran out"));
                assert!(message.contains("source 31 bytes"));
                assert!(message.contains("LIR"));
                assert!(message.contains("reservation 1073741824 bytes"));
                assert!(message.contains("request 1073741825 bytes"));
                assert!(message.contains("reservation limit 1073741824 bytes"));
                assert!(message.contains(&format!(
                    "derived first reservation {} bytes",
                    reservation_bytes(31, instruction_count(&lir))
                )));
                assert!(!message.contains("too small"));
            }
            // SAFETY: no pointer escaped or executed.
            unsafe { provider.free_memory() };
        }
        assert_eq!(
            next_reservation(RESERVATION_LIMIT - 1),
            Some(RESERVATION_LIMIT)
        );
        assert_eq!(reservation_bytes(usize::MAX, usize::MAX), RESERVATION_LIMIT);
        eprintln!("compiler.md §404 doubling and limit: {:?}", start.elapsed());
    }

    /// §110 rule 2: the displacement between two items of one finished
    /// module is inside that module's reservation.
    ///
    /// The two addresses come from the finished module, and the bound
    /// comes from the derivation of compiler.md §404 rule 1.
    ///
    /// Without the reservation, this mebibyte literal exceeds the signed 32-bit displacement
    /// in the measured Linux runs; a short literal does not trigger the failure.
    /// The literal holds one mebibyte. The finished module supplies both addresses.
    /// The source bytes and LIR instruction count supply the bound (§404 rule 2).
    #[test]
    fn two_items_of_one_module_are_inside_that_modules_reservation() {
        let literal = "a".repeat(1 << 20);
        let source = format!("export function main(): void {{\n  print(\"{literal}\");\n}}\n");
        let source = source.as_str();
        let files = [SourceFile::entry("main.ts", source)];
        let hir = subscript_compiler::check_program(&files).expect("the module checks");
        let lir = crate::lir::lower_module(&hir).expect("the module lowers");
        let count = instruction_count(&lir);
        let (module, lowered) = compile_jit(&files, &[]).expect("the dev JIT compiles the module");
        let main = lowered.main_id().expect("the module exports `main`");
        let code = module.get_finalized_function(main) as usize;
        let data_id = match module.get_name("subscript_str0") {
            Some(FuncOrDataId::Data(id)) => id,
            other => panic!("the module defines no string literal data: {other:?}"),
        };
        let (data, _) = module.get_finalized_data(data_id);
        let data = data as usize;
        // SAFETY: nothing ran, and no address of this module leaves
        // this test as a pointer.
        unsafe { module.free_memory() };

        let displacement = code.abs_diff(data);
        let reservation = reservation_bytes(source.len(), count);
        assert!(
            displacement < reservation,
            "the code-to-data displacement is {displacement} bytes, \
             and the module reserves {reservation} bytes"
        );
    }

    /// The derivation is the floor plus the slope, times the margin.
    #[test]
    fn the_reservation_is_the_floor_plus_the_slope_times_the_margin() {
        assert_eq!(reservation_bytes(0, 0), 294_912);
        assert_eq!(reservation_bytes(100, 0), 295_362);
        assert_eq!(reservation_bytes(100, 10), 296_097);
    }
}
