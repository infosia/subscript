//! The C-ABI boundary called by generated code.
//!
//! Every function here is `extern "C"` with a stable signature; the
//! code generator declares them by name and the JIT resolves them by
//! symbol registration. Guarantee: no unwinding ever crosses this
//! boundary — script faults are reported through the Context trap
//! state, never through panics, and *Context* allocation failure is
//! a trap. Host-heap exhaustion inside `format!`/`Vec` growth aborts
//! the process (Rust's default OOM behavior); that is the accepted
//! FFI-boundary exception of CLAUDE.md core principle 5, not an
//! unwind.
//!
//! Shared safety contract (each function's `# Safety` builds on it):
//! `ctx` is the non-null Context of the current script run, created by
//! [`Context::new`] and passed to the script entry by the driver;
//! handles were produced by this context's allocation functions and
//! the script ran under the emitted trap-check discipline, so a null
//! result from a trapping function is never fed into another call.

use crate::context::completion_kind;
use crate::context::{
    AllocationVisitor, AsyncStepReport, AsyncTaskVisitor, CollectionStats, Context,
    DiagnosticsObserver, PrintObserver, TrapObserver,
};
use crate::context::{CompletionEndpoint, CompletionStatus};
use crate::trap::TrapKind;
use crate::worker::{Worker, WorkerEntry, WorkerInbox, WorkerInit, WorkerOutbox};
use std::ffi::c_void;

/// A `(ptr, len)` string view, ABI-identical to the synthetic header's
/// `SubStringView` (`{ const char*; size_t; }`) and to the language's
/// own string representation (Q5). It is the by-value first argument the
/// C callback ABI hands [`subscript_rt_cb_trampoline`].
#[repr(C)]
pub struct SubStrView {
    /// UTF-8 bytes; no NUL terminator assumed.
    pub data: *const u8,
    /// Byte length.
    pub len: usize,
}

#[macro_use]
mod conversions;
mod array_methods;
mod arrays;
mod associations;
mod async_frames;
mod boundary;
mod callbacks;
mod dates;
mod files;
mod json;
mod memory;
mod numbers;
mod receive;
mod regex;
mod strings;
mod text;
mod uri;
pub(crate) mod watch;

pub use array_methods::*;
pub use arrays::*;
pub use associations::*;
pub use async_frames::*;
pub use boundary::*;
pub use callbacks::*;
pub use dates::*;
pub use files::*;
pub use json::*;
pub use memory::*;
pub use numbers::*;
pub use receive::*;
pub use regex::*;
pub use strings::*;
pub use text::*;
pub use uri::*;
pub use watch::*;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_string_lifetimes;
#[cfg(test)]
mod tests_strings;

/// Reseeds the Context's `Math.random` stream by re-expanding `seed`
/// (stdlib.md §2, host replay control).
///
/// # Safety
///
/// Shared contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_seed_random(ctx: *mut Context, seed: u64) {
    // SAFETY: shared contract.
    unsafe { &mut *ctx }.seed_random(seed);
}

/// Pins the Context's `Date.now` clock to `ms` (stdlib.md §3; tests and
/// replays). The default, unpinned source is the system UTC clock.
///
/// # Safety
///
/// Shared contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_set_now(ctx: *mut Context, ms: i64) {
    // SAFETY: shared contract.
    unsafe { &mut *ctx }.set_now(ms);
}

/// Sets the deterministic Context regex execution budget.
///
/// The budget applies to every regular-expression search in this
/// Context.
///
/// # Safety
///
/// Shared contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_set_regex_budget(ctx: *mut Context, budget: u64) {
    // SAFETY: shared contract.
    unsafe { &mut *ctx }.set_regex_budget(budget);
}

/// Enables or disables freed-handle diagnostics for this Context.
///
/// When enabled, freed allocations whose requested payload is at least
/// `min_payload_bytes` are retained within `max_retained_bytes` of layout
/// storage. When a new retained allocation would exceed that budget, the
/// oldest retained allocations are evicted and released first. Memory held
/// by the mode is bounded by `max_retained_bytes`.
///
/// Dangling-handle and double-free diagnostics are guaranteed for the most
/// recently retained frees whose layouts fit the budget, within the class
/// covered by the threshold, and best-effort otherwise. Freeing a pointer
/// the Context never owned still traps regardless of the threshold or
/// budget. A zero threshold covers every payload; a zero budget retains
/// nothing. `UINT64_MAX` is effectively unbounded. `min_payload_bytes` and
/// `max_retained_bytes` are ignored when `enabled` is 0.
/// The setting is disabled by default.
///
/// This must be called before the first allocation. Returns 1 when the
/// setting was applied, or 0 when allocation had already started and the
/// setting was left unchanged.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_set_freed_handle_diagnostics(
    ctx: *mut Context,
    enabled: u32,
    min_payload_bytes: u64,
    max_retained_bytes: u64,
) -> i32 {
    let min_payload_bytes = usize::try_from(min_payload_bytes).unwrap_or(usize::MAX);
    let max_retained_bytes = usize::try_from(max_retained_bytes).unwrap_or(usize::MAX);
    // SAFETY: exclusive Context contract.
    i32::from(unsafe { &mut *ctx }.set_freed_handle_diagnostics(
        enabled != 0,
        min_payload_bytes,
        max_retained_bytes,
    ))
}

/// Refuses the `n`-th subsequent object-level Context allocation.
///
/// The count is independent of the allocator tier: arena chunk
/// allocations are implementation details and are not counted. `n == 0`
/// disables a pending injected failure.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_fail_alloc_after(ctx: *mut Context, n: u64) {
    // SAFETY: exclusive Context contract.
    unsafe { &mut *ctx }.fail_alloc_after(n);
}

/// Ends one callback registration (§111 rule 5).
///
/// The call states a guarantee: the host starts no more calls through
/// this registration. Calls that already run can return. The call does
/// not cancel native work and does not unregister a native callback.
/// The host adapter does those first.
///
/// The call returns 1 when `registration` is an open registration of
/// `ctx`. For every other pointer it changes nothing and returns 0:
/// null, a binding of `subscript_rt_cb_bind`, a registration this call
/// already closed, and a registration that ended. The runtime tests
/// membership in its live set first, so it never reads a pointer that
/// the set does not hold.
///
/// After a registration ends, a later registration can take its address.
/// A second release of the old pointer then closes the new registration.
/// That case is in the best-effort class of §111 rule 14: the host ends
/// each registration one time, and the runtime keeps no record of the
/// registrations that ended.
///
/// Release removes a collection root and does nothing else (§111 rule
/// 7). It does not collect, it does not free the userdata, and it does
/// not walk the userdata graph. The userdata then follows the
/// reachability rules of the Context: a script reference keeps it, and
/// the next explicit collection reclaims it when nothing reaches it.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract. `registration` is any
/// pointer value; the call reads it only as an address.
#[must_use]
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_callback_release(
    ctx: *mut Context,
    registration: *mut std::ffi::c_void,
) -> i32 {
    // SAFETY: shared exclusive Context contract.
    i32::from(unsafe { &mut *ctx }.release_callback_registration(registration))
}

/// Answers which Context one callback registration belongs to
/// (§111 rule 5a).
///
/// A host function that a script calls receives the mirrored arguments
/// and no Context. A host that runs more than one Context therefore
/// cannot name the Context that `subscript_rt_ctx_callback_release`
/// needs. The registration carries that fact, and this call reads it.
///
/// A null `registration` answers null. Every other pointer is read
/// through, so the host calls this while the registration is certainly
/// live: at the crossing that delivers the registration, or inside a
/// fire. A pointer that is not a live registration is a violation of the
/// host's guarantee, in the class of §111 rule 14.
///
/// The call reads one field. It allocates nothing, it changes nothing,
/// and it starts no call.
///
/// # Safety
///
/// `registration` is null, or a registration that
/// `subscript_rt_cb_register` produced and no release ended.
#[must_use]
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_cb_registration_context(
    registration: *mut std::ffi::c_void,
) -> *mut Context {
    if registration.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: the caller contract supplies a live registration.
    unsafe { crate::registration::registration_context(registration.cast()) }
}

/// Spawns a runtime-owned OS thread with a fresh dedicated Context.
///
/// The worker thread calls `init`, then calls `entry` with its Context and
/// worker-side endpoints unless initialization trapped. `input_descriptor`
/// describes messages accepted by [`subscript_rt_worker_post`], and
/// `output_descriptor` describes messages accepted by
/// [`subscript_rt_worker_outbox_post`]. Both queues are unbounded byte-copy
/// queues. The runtime copies both descriptors during this call. The returned
/// handle is owned by `parent` and remains valid until that Context is
/// released. Null is returned after a parent trap when a callback or
/// descriptor is invalid, or thread creation fails.
/// If `parent` is a Worker Context, no thread starts. The Context records
/// trap kind 35 (`worker-spawn-in-worker`), and this call returns null.
/// The trap records `pos_id`, the position of the spawn call.
///
/// # Safety
///
/// `parent` follows the exclusive Context contract. `init` and `entry` must
/// be linked C-callable functions that obey the runtime trap discipline and
/// remain callable until the worker is joined. Both descriptors and their
/// offset arrays must be readable for this call.
#[must_use]
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_worker_spawn(
    parent: *mut Context,
    init: Option<WorkerInit>,
    entry: Option<WorkerEntry>,
    input_descriptor: *const crate::worker::WorkerMessageDescriptor,
    output_descriptor: *const crate::worker::WorkerMessageDescriptor,
    pos_id: u32,
) -> *mut Worker {
    // SAFETY: shared exclusive Context contract.
    let parent = unsafe { &mut *parent };
    let Some(init) = init else {
        parent.trap(
            TrapKind::Internal,
            "worker spawn requires an initializer",
            0,
        );
        return std::ptr::null_mut();
    };
    let Some(entry) = entry else {
        parent.trap(TrapKind::Internal, "worker spawn requires an entry", 0);
        return std::ptr::null_mut();
    };
    // SAFETY: generated code supplies readable program-image descriptors.
    let input_descriptor =
        match unsafe { crate::worker::QueueDescriptor::copy_from(input_descriptor) } {
            Ok(descriptor) => descriptor,
            Err(message) => {
                parent.trap(TrapKind::Internal, message, 0);
                return std::ptr::null_mut();
            }
        };
    // SAFETY: generated code supplies readable program-image descriptors.
    let output_descriptor =
        match unsafe { crate::worker::QueueDescriptor::copy_from(output_descriptor) } {
            Ok(descriptor) => descriptor,
            Err(message) => {
                parent.trap(TrapKind::Internal, message, 0);
                return std::ptr::null_mut();
            }
        };
    parent.worker_spawn(init, entry, input_descriptor, output_descriptor, pos_id)
}

/// Copies one fixed-size payload into a worker's parent-to-worker queue.
///
/// Posting never blocks. Returns 1 when accepted and 0 when the worker input
/// is closed or the Context is trapped.
///
/// # Safety
///
/// `parent` follows the exclusive Context contract; `worker` belongs to it.
/// `payload` points to the input payload size supplied at spawn (and may be
/// null only when that size is zero).
#[must_use]
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_worker_post(
    parent: *mut Context,
    worker: *mut Worker,
    payload: *const u8,
) -> i32 {
    // SAFETY: forwarded parent, worker, and payload contracts.
    i32::from(unsafe { &mut *parent }.worker_post(worker, payload))
}

/// Non-blockingly receives one worker-to-parent message.
///
/// A message is copied into a fresh allocation owned by `parent` and that
/// allocation is returned. Null means that no message is currently queued,
/// the output is closed and drained, or the Context trapped while allocating.
/// The result is valid until the next call into this Context that can run
/// script code or collect (compiler.md §342 rule 19). A host that keeps the
/// message copies it first.
///
/// # Safety
///
/// `parent` follows the exclusive Context contract and `worker` belongs to it.
#[must_use]
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_worker_poll(
    parent: *mut Context,
    worker: *mut Worker,
) -> *mut u8 {
    // SAFETY: forwarded parent and worker contracts.
    unsafe { &mut *parent }.worker_poll(worker)
}

/// Starts one awaitable receive of a worker-to-parent message
/// (`compiler.md` §349). Returns a task handle with one count, which the
/// caller owns and ends with `subscript_rt_async_release`. Its completion is
/// one message pointer: a fresh allocation owned by `parent`, or null when the
/// Worker ended and its outbox is empty.
///
/// If no earlier receive of `worker` waits and a message is queued, the handle
/// has its completion at the return. Otherwise the receive waits, and a
/// scheduler step of `parent` completes it, oldest receive first. While a
/// receive waits, `subscript_rt_worker_poll` returns null. If the Worker
/// trapped and its outbox is empty, the call or the step records trap kind 22
/// (`worker-trapped`) at the trap site of the Worker, as
/// `subscript_rt_worker_join` does. A trap returns null. `pos_id` is the
/// position of the call.
///
/// # Safety
///
/// `parent` follows the exclusive Context contract and `worker` belongs to it.
#[must_use]
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_worker_receive(
    parent: *mut Context,
    worker: *mut Worker,
    pos_id: u32,
) -> *mut u8 {
    // SAFETY: forwarded parent and worker contracts.
    unsafe { &mut *parent }.worker_receive(worker, pos_id)
}

/// Closes a worker's parent-to-worker queue.
///
/// Already queued messages remain receivable. After they are drained, worker
/// inbox receives observe end-of-input as a null result. The operation is
/// idempotent.
///
/// # Safety
///
/// `parent` follows the exclusive Context contract and `worker` belongs to it.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_worker_close(parent: *mut Context, worker: *mut Worker) {
    // SAFETY: forwarded parent and worker contracts.
    unsafe { &mut *parent }.worker_close(worker);
}

/// Joins a worker thread, blocking until its entry and Context teardown end.
///
/// Returns 1 for a clean worker. If the worker Context trapped, this returns 0
/// and records trap kind 22 (`worker-trapped`) on the joining Context. Joining
/// an already joined worker repeats its recorded outcome.
///
/// # Safety
///
/// `parent` follows the exclusive Context contract and `worker` belongs to it.
#[must_use]
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_worker_join(
    parent: *mut Context,
    worker: *mut Worker,
) -> i32 {
    // SAFETY: forwarded parent and worker contracts.
    i32::from(unsafe { &mut *parent }.worker_join(worker))
}

/// Blocks until one parent-to-worker message or end-of-input is available.
///
/// A message is copied into a fresh allocation owned by the worker `ctx`.
/// Null reports closed-and-drained input or a trap. The blocking path sleeps
/// on an OS condition variable and never spins.
/// The result is valid until the next call into this Context that can run
/// script code or collect (compiler.md §342 rule 19). A host that keeps the
/// message copies it first.
///
/// # Safety
///
/// `ctx` is the current worker's exclusive Context and `inbox` is the live
/// endpoint passed to that worker's entry.
#[must_use]
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_worker_inbox_wait(
    ctx: *mut Context,
    inbox: *mut WorkerInbox,
) -> *mut u8 {
    // SAFETY: forwarded worker Context and endpoint contracts.
    unsafe { crate::worker::inbox_wait(&mut *ctx, inbox) }
}

/// Non-blockingly receives one parent-to-worker message.
///
/// A message is copied into a fresh allocation owned by the worker `ctx`.
/// Null means no queued message, closed-and-drained input, or a trap.
/// The result is valid until the next call into this Context that can run
/// script code or collect (compiler.md §342 rule 19). A host that keeps the
/// message copies it first.
///
/// # Safety
///
/// `ctx` is the current worker's exclusive Context and `inbox` is the live
/// endpoint passed to that worker's entry.
#[must_use]
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_worker_inbox_poll(
    ctx: *mut Context,
    inbox: *mut WorkerInbox,
) -> *mut u8 {
    // SAFETY: forwarded worker Context and endpoint contracts.
    unsafe { crate::worker::inbox_poll(&mut *ctx, inbox) }
}

/// Copies one fixed-size payload into the worker-to-parent queue.
///
/// Posting never blocks. Returns 1 when accepted and 0 when the endpoint or
/// Context is no longer usable.
///
/// # Safety
///
/// `ctx` is the current worker's exclusive Context, `outbox` is its live
/// endpoint, and `payload` points to the output payload size supplied at
/// spawn (or is null only when that size is zero).
#[must_use]
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_worker_outbox_post(
    ctx: *mut Context,
    outbox: *mut WorkerOutbox,
    payload: *const u8,
) -> i32 {
    // SAFETY: forwarded worker Context, endpoint, and payload contracts.
    let ctx = unsafe { &mut *ctx };
    match unsafe { crate::worker::outbox_post(ctx, outbox, payload) } {
        crate::worker::PostResult::Posted => 1,
        crate::worker::PostResult::Closed => 0,
        crate::worker::PostResult::NullPayload => {
            ctx.trap(
                TrapKind::Internal,
                "worker outbox post received a null non-empty payload",
                0,
            );
            0
        }
        crate::worker::PostResult::AllocationFailed => {
            ctx.trap(
                TrapKind::AllocationFailure,
                "worker message record allocation failed",
                0,
            );
            0
        }
    }
}

/// Creates a Context and transfers ownership to the caller, who must
/// return it with [`subscript_rt_ctx_release`]. Never null.
///
/// The returned Context is a ship-tier (releasing) Context (§8.1a/§8.1b):
/// its `Context.free`/`Context.collect` release storage immediately — arena
/// blocks to their free lists, large allocations to the system — rather
/// than retaining and poisoning (built via [`Context::new_releasing`]).
/// Freed-handle diagnostics are disabled by default.
#[no_mangle]
pub extern "C" fn subscript_rt_ctx_new() -> *mut Context {
    Box::into_raw(Context::new_releasing())
}

/// Destroys a Context created by [`subscript_rt_ctx_new`], freeing every
/// allocation it owns.
///
/// # Safety
///
/// `ctx` must be a pointer returned by [`subscript_rt_ctx_new`] that has not
/// been released yet; no handle into it may be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_release(ctx: *mut Context) {
    if ctx.is_null() {
        return;
    }
    // SAFETY: caller guarantees `ctx` came from `subscript_rt_ctx_new` and is
    // released exactly once.
    drop(unsafe { Box::from_raw(ctx) });
}

/// Borrows the captured stdout bytes: returns the base pointer and
/// writes the byte length through `len`. The bytes stay valid until
/// the next script call or the Context's release.
///
/// # Safety
///
/// Shared contract; `len` is a writable `u64`.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_stdout(ctx: *const Context, len: *mut u64) -> *const u8 {
    // SAFETY: shared contract.
    let bytes = unsafe { &*ctx }.stdout_bytes();
    if !len.is_null() {
        // SAFETY: caller guarantees `len` is writable.
        unsafe { len.write(bytes.len() as u64) };
    }
    bytes.as_ptr()
}

/// The pending trap's kind as its stable `u32`, or 0 when the run did
/// not trap.
///
/// # Safety
///
/// Shared contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_trap_kind(ctx: *const Context) -> u32 {
    // SAFETY: shared contract.
    unsafe { &*ctx }.trap_record().map_or(0, |r| r.kind as u32)
}

/// The pending trap's position-table index, or 0 when the run did not
/// trap.
///
/// # Safety
///
/// Shared contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_trap_pos_id(ctx: *const Context) -> u32 {
    // SAFETY: shared contract.
    unsafe { &*ctx }.trap_record().map_or(0, |r| r.pos_id)
}

/// Borrows the pending trap's message bytes (UTF-8, no terminator);
/// writes the length through `len`. Null with length 0 when the run
/// did not trap.
///
/// # Safety
///
/// Shared contract; `len` is a writable `u64`.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_trap_message(
    ctx: *const Context,
    len: *mut u64,
) -> *const u8 {
    // SAFETY: shared contract.
    let msg = unsafe { &*ctx }.trap_record().map(|r| r.message.as_bytes());
    let bytes = msg.unwrap_or(&[]);
    if !len.is_null() {
        // SAFETY: caller guarantees `len` is writable.
        unsafe { len.write(bytes.len() as u64) };
    }
    if bytes.is_empty() {
        std::ptr::null()
    } else {
        bytes.as_ptr()
    }
}

/// Installs the callback invoked when `ctx` records its first trap.
/// Passing a null `observer` clears it.
///
/// The callback receives no Context handle. It runs from inside
/// [`Context::trap`] while the Context is exclusively borrowed, so it
/// must not call any `subscript_rt_*` function taking that Context (including
/// by recovering the pointer from `userdata`); doing so is an aliasing
/// violation and undefined behaviour. The message points into the
/// stored trap record and remains valid until the trap is cleared or
/// the Context is released.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract. `observer`, when
/// present, must be callable with `userdata` and obey the no-re-entry
/// rule above.
/// The callback and its userdata remain valid until removal, replacement, or Context drop.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_set_trap_observer(
    ctx: *mut Context,
    observer: Option<TrapObserver>,
    userdata: *mut std::ffi::c_void,
) {
    // SAFETY: exclusive Context contract.
    unsafe {
        // SAFETY: the C caller retains the callback and userdata until removal, replacement, or Context drop (section 263).
        (&mut *ctx).set_trap_observer(observer, userdata)
    };
}

/// Installs the callback invoked for each line printed by `ctx`. Passing a
/// null `observer` clears it.
///
/// While set, the callback receives each line without its trailing newline
/// and the Context stdout sink retains none of that line's bytes. The line
/// is valid only for the duration of the callback.
///
/// The callback receives no Context handle. It runs from inside
/// [`Context::print_line`] while the Context is exclusively borrowed, so it
/// must not call any `subscript_rt_*` function taking that Context (including by
/// recovering the pointer from `userdata`); doing so is an aliasing
/// violation and undefined behaviour.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract. `observer`, when present,
/// must be callable with `userdata` and obey the no-re-entry rule above.
/// The callback and its userdata remain valid until removal, replacement, or Context drop.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_set_print_observer(
    ctx: *mut Context,
    observer: Option<PrintObserver>,
    userdata: *mut std::ffi::c_void,
) {
    // SAFETY: exclusive Context contract.
    unsafe {
        // SAFETY: the C caller retains the callback and userdata until removal, replacement, or Context drop (section 263).
        (&mut *ctx).set_print_observer(observer, userdata)
    };
}

/// Installs the observation-only callback invoked for optional runtime
/// diagnostics advisories. Passing a null `observer` clears it.
///
/// The first advisory kind is
/// `SUBSCRIPT_RT_DIAGNOSTICS_ADVISORY_CALLBACK_USERDATA_FREE`: immediately
/// before an explicit free releases an address held in either userdata slot
/// of a live callback binding. Freeing such userdata is legal;
/// the advisory does not trap, cancel, or otherwise change the release.
///
/// `SUBSCRIPT_RT_DIAGNOSTICS_ADVISORY_BINDING_COUNT` reports each newly
/// interned callback binding at or above the host-configured count threshold;
/// its position id is zero and its message carries the count and threshold.
///
/// The callback receives no Context handle. It runs while the Context is
/// exclusively borrowed, so it must not call any `subscript_rt_*` function
/// taking that Context (including by recovering the pointer from `userdata`);
/// doing so is an aliasing violation and undefined behaviour. It must not
/// call back into script. The message is valid only for the duration of the
/// callback.
///
/// With no observer installed (the default), explicit frees skip the
/// registered-binding check entirely.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract. `observer`, when present,
/// must be callable with `userdata` and obey the no-re-entry rule above.
/// The callback and its userdata remain valid until removal, replacement, or Context drop.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_set_diagnostics_observer(
    ctx: *mut Context,
    observer: Option<DiagnosticsObserver>,
    userdata: *mut std::ffi::c_void,
) {
    // SAFETY: exclusive Context contract.
    unsafe {
        // SAFETY: the C caller retains the callback and userdata until removal, replacement, or Context drop (section 263).
        (&mut *ctx).set_diagnostics_observer(observer, userdata)
    };
}

/// Sets the callback-binding count advisory threshold.
///
/// Whenever a new callback binding is interned and the resulting count is at
/// least `threshold`, the installed diagnostics observer receives
/// `SUBSCRIPT_RT_DIAGNOSTICS_ADVISORY_BINDING_COUNT`, position id zero, and a
/// message carrying the count and threshold. Re-registering an existing
/// binding identity never advises.
///
/// The threshold has literal semantics: zero advises on the first record.
/// The default is `UINT64_MAX`. With the default threshold or no diagnostics
/// observer, the check retains no event or message state.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_set_binding_count_advisory(
    ctx: *mut Context,
    threshold: u64,
) {
    // SAFETY: exclusive Context contract.
    unsafe { &mut *ctx }.set_binding_count_advisory(threshold);
}

/// Sets the collection mode and the minimum headroom of this Context.
///
/// A collection runs only inside a call into this Context, on the thread of
/// that call. The host selects one of three levels. Automatic is mode 1:
/// polls and `subscript_rt_ctx_exit_script` collect. Host-timed is mode 0
/// with `subscript_rt_ctx_collect`, or with the steps of
/// `subscript_rt_ctx_collect_step`, at a point the host selects. Manual is
/// mode 0 with `Context.free` in script code, and no collection.
///
/// A change to mode 0 during a collection in steps keeps that collection.
/// No poll serves it. The host ends it with `subscript_rt_ctx_collect_step`
/// or `subscript_rt_ctx_collect`.
///
/// Mode 0 is off: no allocation starts a collection, and the outermost exit
/// runs no detection collection. Mode 1 is automatic, and is the mode of a
/// new Context: a poll or the outermost exit collects when a collection is
/// due. A collection becomes due when the bytes allocated since the last
/// collection exceed the larger of the live bytes after it and
/// `min_headroom_bytes`. The headroom counts the bytes that the program
/// allocates. The ship tier can hold up to the size-class capacity for
/// them: at most twice the request plus 16 bytes, and a header of 16 bytes
/// for each block. A release in script code subtracts the bytes that the
/// allocation of the block requested. This call keeps the bytes allocated
/// since the last collection.
/// Mode 2 makes each poll and each outermost exit
/// collect; it is for tests. Mode 3 is the step stress mode, for tests: each
/// poll and each outermost exit runs one pause of a collection in steps with
/// the budget of `subscript_rt_ctx_set_collection_step`, and each end of a
/// collection checks the mark and stops the process with a message if the
/// check fails. A `min_headroom_bytes` of 0 keeps the default of
/// 16 MiB. A worker Context takes the mode and the headroom of its parent at
/// the spawn.
///
/// Returns 0 when the setting was applied. Returns -1, with no change, for
/// an unknown mode or while a script call is live (`script_depth != 0`).
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_set_collection(
    ctx: *mut Context,
    mode: i32,
    min_headroom_bytes: u64,
) -> i32 {
    let Some(mode) = crate::context::CollectionMode::from_raw(mode) else {
        return -1;
    };
    let min_headroom_bytes = usize::try_from(min_headroom_bytes).unwrap_or(usize::MAX);
    // SAFETY: exclusive Context contract.
    if unsafe { &mut *ctx }.set_collection(mode, min_headroom_bytes) {
        0
    } else {
        -1
    }
}

/// Marks entry into an exported script function.
///
/// The host calls this immediately before each `subscript_init` or
/// `subscript_export_<name>` call and pairs it with
/// [`subscript_rt_ctx_exit_script`] after the call returns (compiler.md §342
/// rule 8a). [`subscript_rt_ctx_clear_trap`] also needs the bracket.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_enter_script(ctx: *mut Context) {
    // SAFETY: exclusive Context contract.
    unsafe { &mut *ctx }.enter_script();
}

/// Marks return from an exported script function.
///
/// When this call takes the script depth to zero, it is the outermost exit
/// (compiler.md §342 rules 8, 8a, 14, and 15). With no trap on the Context,
/// it reports a failed task that nobody awaits as an `UncaughtException` trap
/// at the throw position, on the detection schedule. Then it runs the
/// collection that an allocation requested. An export does not mark the
/// outermost exit by itself.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract and this call pairs with
/// a preceding [`subscript_rt_ctx_enter_script`].
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_exit_script(ctx: *mut Context) {
    // SAFETY: exclusive Context contract.
    unsafe { &mut *ctx }.exit_script();
}

/// Clears the pending trap reporting state when no script call is live.
///
/// Returns 1 after clearing. Returns 0, without changing the Context,
/// while a trap observer is active or `script_depth != 0`.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_clear_trap(ctx: *mut Context) -> i32 {
    // SAFETY: exclusive Context contract.
    let ctx = unsafe { &mut *ctx };
    if !ctx.can_clear_trap() {
        return 0;
    }
    ctx.clear_trap();
    1
}

/// Returns the work a host checkpoint can advance: runnable continuations
/// and aggregate reactions, plus frames that wait for the next checkpoint.
/// It also counts one while a Worker receive waits and a Worker of this
/// Context posted, ended, or trapped since the last step that read the
/// outboxes (`compiler.md` §349 rule 10). So a host that steps while this
/// count is not zero delivers each Worker message.
///
/// # Safety
///
/// `ctx` follows the shared Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_async_pending(ctx: *const Context) -> u64 {
    // SAFETY: shared Context contract.
    unsafe { &*ctx }.async_pending() as u64
}

/// Returns the number of started invocations without a completion, plus pending host operations
/// and Worker receives that wait (`compiler.md` §349 rule 9).
///
/// # Safety
///
/// `ctx` follows the shared Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_async_unfinished(ctx: *const Context) -> u64 {
    // SAFETY: shared Context contract.
    unsafe { &*ctx }.async_unfinished() as u64
}

/// Makes every parked waiter runnable, then drains the ready queue to
/// empty, and returns the work still pending. On a trapped Context this
/// is a no-op returning the current count; an empty Context returns zero.
/// `compiler.md` §168 supplies the bounded form.
/// This API is a host entry (`compiler.md` §223). A call while a host entry
/// of the same Context runs traps with `SUBSCRIPT_RT_TRAP_HOST_ENTRY_REENTRY`
/// and runs no script code.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract. Generated code for every
/// registered frame remains linked and callable.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_async_step(ctx: *mut Context) -> u64 {
    // SAFETY: exclusive Context contract.
    let ctx = unsafe { &mut *ctx };
    let began = ctx.begin_host_entry("subscript_rt_ctx_async_step");
    // SAFETY: queued callbacks were installed by generated code from the
    // same live program. A refused entry leaves the Context trapped, so the
    // step runs no job.
    let pending = unsafe { ctx.async_step() } as u64;
    if began {
        ctx.end_host_entry();
    }
    pending
}

/// Blocks until a Worker of this Context posts, ends, or traps, if a Worker
/// receive waits (`compiler.md` §349 rule 11). Returns 1 after such a wait.
/// Returns 0 at once if no receive waits or the Context is trapped. The
/// thread sleeps on a condition variable and does not spin.
/// Only a driver that owns its loop calls it, when
/// `subscript_rt_ctx_async_pending` is zero, and steps again after a
/// return of 1. A host that owns its loop and calls the step function does
/// not call it.
///
/// # Safety
///
/// `ctx` follows the shared Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_async_wait(ctx: *const Context) -> i32 {
    // SAFETY: shared Context contract.
    i32::from(unsafe { &*ctx }.async_wait())
}

/// Starts at most `max_dispatches` jobs and returns checkpoint counts (`compiler.md` §168).
/// Call this API each frame. Work remains while `pending` is not zero.
/// A zero budget runs no script and promotes no parked frame.
/// One dispatch runs to its next suspension, completion, or a trap.
/// The budget does not bound that segment's time. This API is no time limit.
/// A trapped Context starts no job and returns the current counts.
/// This API is a host entry (`compiler.md` §223). A call while a host entry
/// of the same Context runs traps with `SUBSCRIPT_RT_TRAP_HOST_ENTRY_REENTRY`
/// and starts no job.
///
/// # Safety
/// `ctx` follows the exclusive Context contract. All queued generated code remains callable.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_async_step_budget(
    ctx: *mut Context,
    max_dispatches: u64,
) -> AsyncStepReport {
    // SAFETY: the caller supplies a live exclusive Context.
    let ctx = unsafe { &mut *ctx };
    let began = ctx.begin_host_entry("subscript_rt_ctx_async_step_budget");
    // SAFETY: the queued callbacks are live. A refused entry leaves the
    // Context trapped, so the step starts no job.
    let report = unsafe { ctx.async_step_budget(max_dispatches) };
    if began {
        ctx.end_host_entry();
    }
    report
}

/// Records the trap of a host entry called during a host entry of the same
/// Context (`compiler.md` §223 rule 3). A ship-tier host entry wrapper calls
/// it when it reads a raised host-entry-active flag. The message names
/// `entry`.
///
/// # Safety
///
/// Shared contract; `entry` addresses `entry_len` readable UTF-8 bytes for
/// the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_host_entry_reentry(
    ctx: *mut Context,
    entry: *const u8,
    entry_len: u64,
) {
    // SAFETY: shared contract supplies a readable compiler-owned byte span.
    let bytes = unsafe { std::slice::from_raw_parts(entry, entry_len as usize) };
    let entry = std::str::from_utf8(bytes).unwrap_or("<invalid entry name>");
    // SAFETY: shared contract.
    unsafe { &mut *ctx }.trap_host_entry_reentry(entry);
}

/// Number of live Context-owned allocations.
///
/// The count is equal in the tiers only directly after an explicit
/// collection. Between explicit collections it depends on where automatic
/// collections ran (compiler.md §342 rule 20). In the ship tier, while a
/// sweep in steps is in progress, the count includes the objects that the
/// sweep did not reach yet (compiler.md §357 rule 3).
///
/// # Safety
///
/// `ctx` follows the shared Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_live_allocations(ctx: *const Context) -> u64 {
    // SAFETY: shared Context contract.
    unsafe { &*ctx }.live_count() as u64
}

/// Payload capacity in live Context-owned allocations.
///
/// Development reports exact requested sizes; ship reports size-class
/// capacity for arena blocks and exact sizes for large allocations. Between
/// explicit collections the figure also depends on where automatic
/// collections ran (compiler.md §342 rule 20). In the ship tier, while a
/// sweep in steps is in progress, the figure includes the objects that the
/// sweep did not reach yet (compiler.md §357 rule 11). The program cannot
/// reach them.
///
/// # Safety
///
/// `ctx` follows the shared Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_live_bytes(ctx: *const Context) -> u64 {
    // SAFETY: shared Context contract.
    unsafe { &*ctx }.live_bytes() as u64
}

/// Bytes currently reserved from the system for Context allocations.
///
/// In the ship tier the figure includes 2 bytes for each block of a size
/// class, which record the request of the block (compiler.md §346 rule
/// 2c).
///
/// # Safety
///
/// `ctx` follows the shared Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_reserved_bytes(ctx: *const Context) -> u64 {
    // SAFETY: shared Context contract.
    unsafe { &*ctx }.reserved_bytes() as u64
}

/// The host's explicit collection: it collects at a point that the host
/// selects, in each collection mode (compiler.md §342 rules 13 and 17).
///
/// This is the same collector that `Context.collect()` reaches from
/// script and that an automatic collection runs, so the callers share one
/// mark-sweep. If it releases the last holder of a failed task that nobody
/// awaits, it traps (rule 13). If a sweep in steps is in progress, the
/// call completes it in the same pause first (compiler.md §357 rule 10).
/// The script
/// intrinsic keeps its own symbol, `subscript_rt_collect`, which the
/// generated host header does not declare.
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract. The host calls this
/// between script calls, at script depth 0. A call from inside a
/// script call, such as a host callback, aliases the Context that
/// generated code holds.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_collect(ctx: *mut Context) {
    // SAFETY: exclusive Context contract.
    unsafe { &mut *ctx }.collect();
}

/// Writes the statistics of the collections of `ctx` to `out`
/// (compiler.md §353 rules 2 and 3).
///
/// The record holds the count of the automatic collections (at a poll, at
/// an outermost exit, and the detection collection), the count of the
/// explicit collections, the times in nanoseconds on a monotonic clock, the
/// words that the mark read, and the live bytes after the last collection.
/// `pauses` counts the pauses.
/// Three fields are of the collections whose mark runs in steps
/// (compiler.md §356 rule 17): `mark_steps`, `forced_ends`, and
/// `max_pause_words_read`. Three fields are of the sweep in steps after
/// the end of such a collection (compiler.md §357 rule 13): `sweep_steps`,
/// `max_pause_slots_swept`, and `late_sweeps`. For such a collection,
/// `last_ns` and `max_ns` are of one pause, and `total_ns` is the sum of
/// the pauses. A sweep step is a pause. `last_live_bytes_after` is of the
/// last sweep that ended.
/// Each field is for the span from the start of `ctx` or from the last
/// `subscript_rt_ctx_reset_collection_stats`. `max_ns` and `max_words_read`
/// are each the largest of one collection in that span, and they can come
/// from different collections. The record is for `ctx` only: a Worker has a
/// record of its own, and its collections are not in this record. A null
/// `ctx` or a null `out` writes nothing.
///
/// # Safety
///
/// `ctx` is null or follows the shared Context contract. `out` is null or
/// points to writable storage for one record. The host calls this between
/// script calls, as it calls `subscript_rt_ctx_live_bytes`.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_collection_stats(
    ctx: *const Context,
    out: *mut CollectionStats,
) {
    if ctx.is_null() || out.is_null() {
        return;
    }
    // SAFETY: `ctx` is a live Context and `out` is writable storage for one
    // record, by the contract above; an unaligned write accepts any address.
    unsafe { out.write_unaligned((&*ctx).collection_stats()) };
}

/// Sets each field of the statistics of the collections of `ctx` to zero
/// (compiler.md §353 rule 3). The collection mode, the headroom, and the
/// trigger state do not change. A null `ctx` does nothing.
///
/// # Safety
///
/// `ctx` is null or follows the exclusive Context contract. The host calls
/// this between script calls.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_reset_collection_stats(ctx: *mut Context) {
    if ctx.is_null() {
        return;
    }
    // SAFETY: exclusive Context contract.
    unsafe { &mut *ctx }.reset_collection_stats();
}

/// Sets the budget of one mark step of this Context, in words
/// (compiler.md §356 rule 16).
///
/// With a budget above 0, the mark of an automatic collection runs in
/// steps: a start, mark steps, and an end, and each of the three is a
/// pause. Script code runs between two pauses. In mode 1 the steps follow
/// the allocation and the stores of references. A step reads about
/// `budget_words` words. The unit is the word of 8 bytes that the mark
/// tests (compiler.md §353 rule 5). The default is 50,000 words. A budget
/// of 0 makes each collection one pause. If a collection in steps is in
/// progress, the new budget applies to its next step, and a budget of 0
/// ends it at the next poll. A worker Context takes the budget of its
/// parent at the spawn.
///
/// The budget limits one pause (`compiler.md` §417 rule 1).
/// In automatic mode, one host call can run more than one pause.
/// For at most one pause per frame, use mode 0 and one
/// `subscript_rt_ctx_collect_step` call per frame (`compiler.md` §417 rule 2).
///
/// The end of a collection in steps reads the roots again and marks with
/// the budget. If mark work is left after the budget, the pause is a step,
/// and the next pause tries the end again. If no mark work is left, the
/// releases and the release of the large objects with no mark follow in
/// the same pause. Then the sweep runs in sweep steps after the end
/// (compiler.md §357). A sweep step reads at most 5 block slots for each
/// word of the budget. In mode 3 a sweep has at most 8 sweep steps, so a
/// step of a large heap can read more slots (compiler.md §357 rule 15). In
/// mode 1 the sweep steps follow the allocation, so
/// that the sweep ends before the next collection starts. No collection
/// starts while a sweep is in progress.
///
/// An explicit collection, the failed-task check of the outermost exit
/// (compiler.md §342 rule 14), and each collection of mode 2 are one pause
/// at each budget. If a collection in steps is in progress, each of them
/// ends it first, with no budget, and then runs one whole collection. If a
/// sweep is in progress, each of them completes it in its pause first, and
/// a budget of 0 completes it at the next poll. The
/// dev tier and the interpreter run each collection in one pause, and the
/// budget has no effect there. A ship Context that is created while
/// `SUBSCRIPT_MARK_TRACE` is set also runs each collection in one pause,
/// because the trace records the path to each block in one whole mark.
///
/// Returns 0 when the setting was applied. Returns -1, with no change,
/// while a script call is live (`script_depth != 0`).
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_set_collection_step(
    ctx: *mut Context,
    budget_words: u64,
) -> i32 {
    let budget_words = usize::try_from(budget_words).unwrap_or(usize::MAX);
    // SAFETY: exclusive Context contract.
    if unsafe { &mut *ctx }.set_collection_step(budget_words) {
        0
    } else {
        -1
    }
}

/// Runs one host-timed pause of a collection in steps (compiler.md §356
/// rule 18).
///
/// If no collection in steps is in progress, the call starts one. If its
/// work list is not empty, the call runs one step of `budget_words` words.
/// If the work list is empty, or the last step left it empty, the call
/// runs the end. The mark of the end has the budget (compiler.md §356
/// rule 5): if mark work is left after the budget, the call is a step and
/// returns 1, and the next call tries the end again. So the end can take
/// more than one call. Each call after the start that returns 1 marks
/// blocks that had no mark, so a loop of calls ends. The end starts a
/// sweep, and each call after it runs one sweep step of at most 5 slots for
/// each word of `budget_words` (compiler.md §357 rules 5 and 12). Returns 1
/// if a collection in steps or its sweep is in progress after the call, and
/// 0 if the call completed the sweep. The call is valid in mode 0
/// and in mode 1. A host of the host-timed level calls it at each frame
/// until it returns 0. The host must end each collection that it starts:
/// until the end, the memory that the program drops stays, and the work
/// list holds at most one word for each block (compiler.md §356 rule 10).
/// In the dev tier, in the interpreter, and in a ship Context that is
/// created while `SUBSCRIPT_MARK_TRACE` is set, the call runs one whole
/// collection and returns 0. Returns -1, with no work, while a script call
/// is live, for a budget of 0, or in mode 2 or mode 3.
///
/// The call that returns 0 reports the recorded failure with the lowest task
/// id as an UncaughtException trap at the throw position, and drops each record
/// (compiler.md §392 rule 1). A call that returns 1 reports nothing (rule 2).
///
/// ```c
/// int32_t cycle = 0;
/// // At the end of each frame, outside the script bracket:
/// if (cycle == 1 || frame % 60 == 0) {
///     cycle = subscript_rt_ctx_collect_step(ctx, 50000);
///     if (cycle == 0 && subscript_rt_ctx_trap_kind(ctx) != 0) {
///         uint64_t message_len = 0;
///         const uint8_t* message = subscript_rt_ctx_trap_message(ctx, &message_len);
///         uint32_t position = subscript_rt_ctx_trap_pos_id(ctx);
///         // Report the message and position to the host error handler.
///     }
/// }
/// ```
///
/// # Safety
///
/// `ctx` follows the exclusive Context contract.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_collect_step(
    ctx: *mut Context,
    budget_words: u64,
) -> i32 {
    let budget_words = usize::try_from(budget_words).unwrap_or(usize::MAX);
    // SAFETY: exclusive Context contract.
    unsafe { &mut *ctx }.collect_step(budget_words)
}

/// Visits each live Context-owned allocation and returns the number visited.
///
/// The callback receives the allocation's class id, allocating position
/// id, and tier-specific payload byte figure. The iteration order is
/// unspecified. A null visitor returns zero without visiting.
///
/// # Safety
///
/// `ctx` follows the shared Context contract. `visitor`, when present,
/// must be callable with `userdata` for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_visit_live_allocations(
    ctx: *const Context,
    visitor: Option<AllocationVisitor>,
    userdata: *mut std::ffi::c_void,
) -> u64 {
    // SAFETY: shared Context contract plus the callback/userdata contract
    // documented above.
    unsafe { (&*ctx).visit_live_allocations(visitor, userdata) }
}

/// Visits registered tasks in task-id order (§169), without script or Context allocation.
/// States: READY=1, PARKED=2, WAITING=3, ACTIVE=4, COMPLETE=5, STOPPED=6.
/// Kinds: invocation=1, aggregate=2, group join=3, host operation=4, worker receive=5.
/// A null visitor returns zero.
/// If pending is zero and unfinished is positive, follow each waiting task's awaited_task_id.
/// Resolve position ids through program.alloc.h; zero means no script site.
///
/// # Safety
/// Shared contract. The callback must not change or release the Context.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_ctx_visit_async_tasks(
    ctx: *const Context,
    visitor: Option<AsyncTaskVisitor>,
    userdata: *mut std::ffi::c_void,
) -> u64 {
    unsafe { (&*ctx).visit_async_tasks(visitor, userdata) }
}

/// Completes a value source (§178). The call copies bytes and queues waiters without script execution.
/// It checks TRAPPED, STALE, DUPLICATE, then MISMATCH. Allocation failure returns TRAPPED.
///
/// # Safety
/// The Context is live on its owner thread. On a matching pending source, value holds size readable bytes.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_complete_value(
    ctx: *mut Context,
    endpoint: CompletionEndpoint,
    value: *const c_void,
    size: usize,
) -> CompletionStatus {
    unsafe { (&mut *ctx).host_complete_value(endpoint, value.cast(), size, completion_kind::VALUE) }
}

/// Completes a void source (§178). The call queues waiters without script execution.
/// It checks TRAPPED, STALE, DUPLICATE, then MISMATCH.
///
/// # Safety
/// The Context is live on its owner thread, including during a script-to-host call.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_complete_void(
    ctx: *mut Context,
    endpoint: CompletionEndpoint,
) -> CompletionStatus {
    unsafe { (&mut *ctx).host_complete_value(endpoint, std::ptr::null(), 0, completion_kind::VOID) }
}

/// Completes a string source with a Context-owned UTF-8 copy (§184).
/// Checks TRAPPED, STALE, DUPLICATE, MISMATCH, TOO_LARGE, then INVALID_UTF8.
/// Input errors leave the source pending. Allocation failure returns TRAPPED.
///
/// # Safety
/// The Context is live on its owner thread. Nonzero length requires readable bytes during this call.
/// A zero length accepts a null pointer.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_complete_string(
    ctx: *mut Context,
    endpoint: CompletionEndpoint,
    bytes: *const std::ffi::c_char,
    length: usize,
) -> CompletionStatus {
    unsafe {
        (&mut *ctx).host_complete_buffer(endpoint, bytes.cast(), length, completion_kind::STRING)
    }
}

/// Completes a byte-array source with a Context-owned copy (§184).
/// Checks TRAPPED, STALE, DUPLICATE, MISMATCH, then TOO_LARGE. The runtime accepts all byte values.
/// Input errors leave the source pending. Allocation failure returns TRAPPED.
///
/// # Safety
/// The Context is live on its owner thread. Nonzero length requires readable bytes during this call.
/// A zero length accepts a null pointer.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_complete_bytes(
    ctx: *mut Context,
    endpoint: CompletionEndpoint,
    bytes: *const u8,
    length: usize,
) -> CompletionStatus {
    unsafe { (&mut *ctx).host_complete_buffer(endpoint, bytes, length, completion_kind::BYTES) }
}

/// Completes a source with an Error at its creation position (§178).
/// The runtime copies `message` bytes and returns INVALID_UTF8 if they are not valid UTF-8.
/// The call queues waiters without script execution. Allocation failure returns TRAPPED.
/// Checks TRAPPED, STALE, DUPLICATE, TOO_LARGE, then INVALID_UTF8. Input errors leave the source pending.
/// A last unobserved release traps 29 and returns OK.
///
/// # Safety
/// The Context is live on its owner thread. Nonzero length requires readable message bytes during this call.
/// A zero length accepts a null pointer.
#[no_mangle]
pub unsafe extern "C" fn subscript_rt_complete_error(
    ctx: *mut Context,
    endpoint: CompletionEndpoint,
    message: *const std::ffi::c_char,
    length: usize,
) -> CompletionStatus {
    unsafe { (&mut *ctx).host_complete_error(endpoint, message.cast(), length) }
}
