//! The Context: owner of every script allocation (reference-class
//! instances, array storage, string storage, coroutine frames), the
//! stdout sink, the GC roots the generated code registers, and the
//! trap state.
//!
//! # Memory model
//!
//! Every allocation is `HEADER_SIZE` bytes of header followed by the
//! payload; handles held by script code are payload pointers. The
//! header holds a state word, the class id, and the allocating
//! source-position id. A live block of the dev tier holds `LIVE_STATE`; a
//! live block of the ship arena holds the live word of its Context, which
//! the end of each collection exchanges with the marked word (`compiler.md`
//! §357 rule 1). A released block holds `DEAD_STATE`. Generated code of the
//! dev tier reads the first two words directly (use-after-delete checks,
//! checked `as` narrowing), so their offsets are part of the runtime's ABI
//! contract.
//!
//! Freed-handle diagnostics (§8.1a-3) are disabled by default. When a host
//! enables them before the first allocation, `Context.free` and
//! `Context.collect()` can mark an allocation dead and poison its header.
//! Retention is limited by a requested-payload threshold and a layout-byte
//! budget; oldest records are evicted first when the budget fills.
//!
//! Ship-tier policy (§8.1b): no per-allocation map. Blocks up to the
//! largest size class are carved from Context-owned per-class chunks by
//! bump pointer; `Context.free` pushes a block onto its class's LIFO
//! free list (threaded through the freed payload's first word; the second
//! word holds the index of the chunk, `compiler.md` §346 rule 1a) and the
//! next same-class `alloc` pops it. The allocator zeroes classes that can
//! hold handles. A string writer replaces all exposed bytes, so it does
//! not zero that class. Larger allocations are individual system
//! allocations with their own record. Double delete and use-after-delete
//! are undefined here (Q6, trusted scripts). Enabling freed-handle
//! diagnostics switches either construction path to exact-size allocation
//! and budgeted retain-and-poison at or above the configured payload
//! threshold.
//!
//! # Collection
//!
//! `Context.collect()` is the explicit collection. In the automatic mode a
//! poll or the outermost exit also collects (`compiler.md` §342). Roots are the
//! addresses generated code registers: module-global slots
//! (`root_add`) and per-call shadow frames of managed locals
//! (`shadow_push`/`shadow_pop`). Marking is conservative for each class
//! that can hold handles. Its payload words are candidates for live
//! payload addresses. This covers reference-class fields, array elements,
//! array data pointers, and coroutine frame slots without layout metadata.
//! A class that holds no handle is marked without a payload scan.
//! Conservative marking can retain garbage; it never frees a reachable
//! allocation.

use std::alloc::{alloc_zeroed, dealloc, Layout};
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::c_void;
use std::hash::{BuildHasherDefault, Hasher};

use crate::trap::{TrapKind, TrapRecord};
use crate::worker::{
    PostResult, QueueDescriptor, Worker, WorkerEntry, WorkerInit, WorkerOutcome, WorkerSet,
};

/// Host callback invoked when a Context records its first trap.
///
/// The callback deliberately receives no [`Context`] handle. It runs
/// inside [`Context::trap`] while that method holds exclusive access to
/// the Context, so calling any `subscript_rt_*` API that takes that Context
/// (including through a pointer smuggled in `userdata`) would violate
/// Rust's aliasing rules and is undefined behaviour.
///
/// `message` points into the stored [`TrapRecord`]. The bytes remain
/// valid after the callback returns, until the trap is cleared or the
/// Context is released.
pub type TrapObserver = unsafe extern "C" fn(
    userdata: *mut c_void,
    kind: u32,
    pos_id: u32,
    message: *const u8,
    message_len: u64,
);

/// Host callback invoked for each line printed while it is installed.
///
/// The callback receives no [`Context`] handle. It runs inside
/// [`Context::print_line`] while that method holds exclusive access to the
/// Context, so calling any `subscript_rt_*` API that takes that Context
/// (including through a pointer smuggled in `userdata`) would violate
/// Rust's aliasing rules and is undefined behaviour.
///
/// `line` excludes the trailing newline and is valid only for the duration
/// of the callback.
pub type PrintObserver =
    unsafe extern "C" fn(userdata: *mut c_void, line: *const u8, line_len: u64);

/// Host callback invoked for optional runtime diagnostics advisories.
///
/// The callback deliberately receives no [`Context`] handle. It runs while
/// the Context is exclusively borrowed, so calling any `subscript_rt_*` API
/// that takes that Context (including through a pointer smuggled in
/// `userdata`) would violate Rust's aliasing rules and is undefined
/// behaviour. The callback is observation-only and must not call back into
/// script.
///
/// `message` is valid only for the duration of the callback.
pub type DiagnosticsObserver = unsafe extern "C" fn(
    userdata: *mut c_void,
    kind: u32,
    pos_id: u32,
    message: *const u8,
    message_len: u64,
);

/// Host callback invoked once for each live Context allocation.
///
/// `payload_bytes` follows the same tier policy as
/// [`Context::live_bytes`]: exact requested bytes in the development
/// tier and for ship-tier large allocations, size-class payload capacity
/// for ship-tier arena blocks.
pub type AllocationVisitor =
    unsafe extern "C" fn(userdata: *mut c_void, class_id: u32, pos_id: u32, payload_bytes: u64);

/// C calling convention shared by the module initializer (`subscript_init`) and every
/// supported host export.
///
/// The host brackets each call with `subscript_rt_ctx_enter_script` and
/// `subscript_rt_ctx_exit_script` (compiler.md §342 rule 8a). A call does not
/// mark the outermost exit by itself. The exit that takes the script depth to
/// zero runs the collection that an allocation requested, and reports a failed
/// task that nobody awaits as an `UncaughtException` trap at the throw position,
/// on the detection schedule (rules 8, 14, and 15). Without the bracket, an
/// export with no loop and no call does not reclaim its memory across calls,
/// and no outermost exit reports such a failure. The bracket also lets the
/// host clear a trap.
///
/// An ordinary run entry uses `subscript_export_main`; a host-owned entry may instead
/// drive other zero-argument `void` exports using the symbol
/// `subscript_export_<name>` and this same C signature.
///
/// compiler.md §223: a host entry is `subscript_init`, each
/// `subscript_export_<name>`, `subscript_rt_ctx_async_step`, and
/// `subscript_rt_ctx_async_step_budget`. A call of a host entry while a host
/// entry of the same Context runs, from a foreign function or from a callback
/// that C calls, runs no script code. It sets the trap kind
/// `SUBSCRIPT_RT_TRAP_HOST_ENTRY_REENTRY`, and the outer entry stops with that
/// trap when the foreign call returns.
///
/// compiler.md §224: a stored callback that the host calls outside a host
/// entry is a host entry for its run. No outer entry exists, so its trap stays
/// on the Context for the host to read with `subscript_rt_ctx_trap_kind`.
pub type ScriptMainEntry = unsafe extern "C" fn(ctx: *mut Context);

/// Fixed ABI of a compiler-generated async-frame resume function.
///
/// `frame` is a Context-owned coroutine frame and `out` points at storage
/// for the fulfilled value (null for the zero-argument `Promise<void>` root
/// exports driven by the runtime). The return is 1 on completion and 0 on
/// suspension.
pub type AsyncResume = unsafe extern "C" fn(ctx: *mut Context, frame: *mut u8, out: *mut u8) -> u8;

/// Bytes between an allocation's base and its payload.
pub const HEADER_SIZE: usize = 16;
/// Recommended byte ceiling for freed-handle diagnostic retention.
///
/// The runtime treats this as an ordinary literal budget; hosts may pass any
/// other value accepted by [`Context::set_freed_handle_diagnostics`].
pub const FREED_HANDLE_DIAGNOSTICS_DEFAULT_MAX_RETAINED_BYTES: usize = 1_073_741_824;
/// Advisory kind reported when `Context.free` releases registered callback
/// userdata.
pub const DIAGNOSTICS_ADVISORY_CALLBACK_USERDATA_FREE: u32 = 1;
/// Advisory kind reported when the callback-binding count reaches its
/// host-configured threshold.
pub const DIAGNOSTICS_ADVISORY_BINDING_COUNT: u32 = 2;
/// Header state word for a live allocation (offset -16 from payload).
pub const LIVE_STATE: u64 = 0x5355_4253_4C49_5645; // "SUBSLIVE"
/// Header state word for a deleted/collected allocation.
pub const DEAD_STATE: u64 = 0x5355_4253_4445_4144; // "SUBSDEAD"
/// Byte offset of the state word relative to the payload pointer.
pub const STATE_OFFSET: i32 = -16;
/// Byte offset of the class id relative to the payload pointer.
pub const CLASS_ID_OFFSET: i32 = -8;
/// Byte offset of the allocating position id relative to the payload pointer.
pub const POS_ID_OFFSET: i32 = -4;

/// Writes the state, class, and position words of an allocation header.
/// `state` is the `alloc_state` of the Context: [`LIVE_STATE`] in the dev
/// tier; in the ship arena, the live word of the Context, or its marked
/// word for a block allocated during a mark (`compiler.md` §356 rule 4 and
/// §357 rule 1).
///
/// # Safety
///
/// `base` must point to at least [`HEADER_SIZE`] writable bytes.
unsafe fn write_header(base: *mut u8, state: u64, class_id: u32, pos_id: u32) {
    // SAFETY: the caller supplies a complete writable header.
    unsafe {
        base.cast::<u64>().write(state);
        base.add((HEADER_SIZE as i32 + CLASS_ID_OFFSET) as usize)
            .cast::<u32>()
            .write(class_id);
        base.add((HEADER_SIZE as i32 + POS_ID_OFFSET) as usize)
            .cast::<u32>()
            .write(pos_id);
    }
}

/// Reads the class word of an initialized allocation header.
///
/// # Safety
///
/// `base` must point to a readable initialized allocation header.
unsafe fn header_class_id(base: *const u8) -> u32 {
    // SAFETY: the caller supplies a complete readable header.
    unsafe {
        base.add((HEADER_SIZE as i32 + CLASS_ID_OFFSET) as usize)
            .cast::<u32>()
            .read()
    }
}

/// Reads the position word of an initialized allocation header.
///
/// # Safety
///
/// `base` must point to a readable initialized allocation header.
unsafe fn header_pos_id(base: *const u8) -> u32 {
    // SAFETY: the caller supplies a complete readable header.
    unsafe {
        base.add((HEADER_SIZE as i32 + POS_ID_OFFSET) as usize)
            .cast::<u32>()
            .read()
    }
}

fn set_observer<T: Copy>(
    slot: &mut Option<T>,
    userdata_slot: &mut *mut c_void,
    observer: Option<T>,
    userdata: *mut c_void,
) {
    *slot = observer;
    *userdata_slot = if observer.is_some() {
        userdata
    } else {
        std::ptr::null_mut()
    };
}

/// Class id used for string allocations.
pub const CLASS_STRING: u32 = 0xFFFF_FF01;

// A BMP string produced by `for…of` contains exactly one Unicode scalar.
// Encode that scalar in an odd handle (Context allocations are
// 16-byte-aligned) and serve its bytes from immutable process data.
// Astral scalars use ordinary allocated string handles, interned for the
// Context's lifetime; keeping the tagged range BMP-only makes the two
// handle forms disjoint.
const BMP_CODE_POINT_COUNT: usize = 0x1_0000;
const INLINE_STRING_TAG: usize = 1;

const fn encode_utf8_word(scalar: u32) -> u32 {
    let mut bytes = [0u8; 4];
    if scalar <= 0x7f {
        bytes[0] = scalar as u8;
    } else if scalar <= 0x7ff {
        bytes[0] = 0xc0 | (scalar >> 6) as u8;
        bytes[1] = 0x80 | (scalar & 0x3f) as u8;
    } else if scalar <= 0xffff {
        bytes[0] = 0xe0 | (scalar >> 12) as u8;
        bytes[1] = 0x80 | ((scalar >> 6) & 0x3f) as u8;
        bytes[2] = 0x80 | (scalar & 0x3f) as u8;
    } else {
        bytes[0] = 0xf0 | (scalar >> 18) as u8;
        bytes[1] = 0x80 | ((scalar >> 12) & 0x3f) as u8;
        bytes[2] = 0x80 | ((scalar >> 6) & 0x3f) as u8;
        bytes[3] = 0x80 | (scalar & 0x3f) as u8;
    }
    u32::from_ne_bytes(bytes)
}

const fn code_point_utf8_table() -> [u32; BMP_CODE_POINT_COUNT] {
    let mut table = [0u32; BMP_CODE_POINT_COUNT];
    let mut scalar = 0;
    while scalar < BMP_CODE_POINT_COUNT {
        table[scalar] = encode_utf8_word(scalar as u32);
        scalar += 1;
    }
    table
}

static CODE_POINT_UTF8: [u32; BMP_CODE_POINT_COUNT] = code_point_utf8_table();

fn inline_string_scalar(handle: *const u8) -> Option<u32> {
    let raw = handle as usize;
    if raw & INLINE_STRING_TAG == 0 {
        return None;
    }
    let encoded = raw >> 1;
    (encoded > 0 && encoded <= BMP_CODE_POINT_COUNT).then_some((encoded - 1) as u32)
}

fn scalar_utf8_len(scalar: u32) -> usize {
    match scalar {
        0..=0x7f => 1,
        0x80..=0x7ff => 2,
        0x800..=0xffff => 3,
        _ => 4,
    }
}

/// Class id used for dynamic-array headers.
pub const CLASS_ARRAY: u32 = 0xFFFF_FF02;
/// Class id used for dynamic-array element storage.
pub const CLASS_ARRAY_DATA: u32 = 0xFFFF_FF03;
/// Class id used for coroutine frames.
pub const CLASS_GENERATOR: u32 = 0xFFFF_FF04;
/// Class id used for `Map` headers.
pub const CLASS_MAP: u32 = 0xFFFF_FF05;
/// Class id used for `Set` headers.
pub const CLASS_SET: u32 = 0xFFFF_FF06;
/// Class id used for insertion-ordered Map/Set entry storage.
pub const CLASS_MAP_DATA: u32 = 0xFFFF_FF07;
/// Class id used for Map/Set open-addressed bucket storage.
pub const CLASS_MAP_INDEX: u32 = 0xFFFF_FF08;
/// Class id used for RegExp handles.
pub const CLASS_REGEX: u32 = 0xFFFF_FF09;
/// Class id used for the header of a dynamic array whose elements hold no
/// handle (compiler.md §344 rule 1).
pub const CLASS_ARRAY_NO_HANDLE: u32 = 0xFFFF_FF0B;
/// Class id used for the element storage of a dynamic array whose elements
/// hold no handle (compiler.md §344 rule 1).
pub const CLASS_ARRAY_DATA_NO_HANDLE: u32 = 0xFFFF_FF0C;

/// The handle fact of a dynamic array (compiler.md §344 rule 1). The fact
/// belongs to the array for its whole life. It is a closed fact with two
/// values: the elements can hold a handle, or they hold none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrayElements {
    /// An element can hold a handle. The mark reads the element storage.
    CanHoldHandle,
    /// No element holds a handle. The mark does not read the element
    /// storage.
    NoHandle,
}

impl ArrayElements {
    /// Returns [`ArrayElements::NoHandle`] when `no_handle` is true, and
    /// [`ArrayElements::CanHoldHandle`] otherwise.
    #[must_use]
    pub fn from_no_handle(no_handle: bool) -> Self {
        if no_handle {
            ArrayElements::NoHandle
        } else {
            ArrayElements::CanHoldHandle
        }
    }

    /// The header class id of an array with this fact.
    fn header_class(self) -> u32 {
        match self {
            ArrayElements::CanHoldHandle => CLASS_ARRAY,
            ArrayElements::NoHandle => CLASS_ARRAY_NO_HANDLE,
        }
    }

    /// The fact of both inputs: no handle only if neither input holds one.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self::from_no_handle(self == ArrayElements::NoHandle && other == ArrayElements::NoHandle)
    }
}

/// The class id that a host and a diagnostic see for `class_id`. Both
/// facts of an array report the array classes (compiler.md §344 rule 2).
#[must_use]
pub fn reported_class_id(class_id: u32) -> u32 {
    match class_id {
        CLASS_ARRAY_NO_HANDLE => CLASS_ARRAY,
        CLASS_ARRAY_DATA_NO_HANDLE => CLASS_ARRAY_DATA,
        other => other,
    }
}

/// True for the header class of a dynamic array with either fact
/// (compiler.md §344 rule 2). Each test for "this is an array" uses it.
#[must_use]
pub fn is_array_class(class_id: u32) -> bool {
    reported_class_id(class_id) == CLASS_ARRAY
}

/// True for the element-storage class of a dynamic array with either fact
/// (compiler.md §344 rule 2).
#[must_use]
pub fn is_array_data_class(class_id: u32) -> bool {
    reported_class_id(class_id) == CLASS_ARRAY_DATA
}

/// The element-storage class for an array header class. Each storage
/// allocation of an array takes the fact of its header (compiler.md §344
/// rule 4).
fn array_data_class(header_class: u32) -> u32 {
    if header_class == CLASS_ARRAY_NO_HANDLE {
        CLASS_ARRAY_DATA_NO_HANDLE
    } else {
        CLASS_ARRAY_DATA
    }
}

/// One live array whose unused data tail contains a nonzero byte.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArrayTailViolation {
    /// Address of the live array header allocation.
    pub handle: usize,
    /// Current number of live elements in the array.
    pub len: u64,
    /// Offset of the first nonzero byte in the data allocation.
    pub offset: usize,
}

/// True for a class whose payload holds no handle. The mark does not read
/// such a payload (compiler.md §344 rule 1).
#[inline]
fn class_holds_no_handle(class_id: u32) -> bool {
    matches!(class_id, CLASS_STRING | CLASS_ARRAY_DATA_NO_HANDLE)
}

/// True for a class whose creator writes each payload byte. The arena does
/// not zero a reused block of such a class. Array storage is not one: its
/// unused tail must stay zero.
#[inline]
fn class_written_in_full(class_id: u32) -> bool {
    matches!(class_id, CLASS_STRING)
}

// ----- ship-tier arena (§8.1b) -----

// The second header state word of the ship arena (`compiler.md` §357 rule
// 1). A Context starts with `LIVE_STATE` as its live word and this word as
// its marked word, and the end of each collection exchanges the two. Each
// test of a header state in the ship arena reads the words of the Context,
// not these constants. Generated code of the ship tier does not read the
// state word.
const MARK_STATE: u64 = 0x5355_4253_4D41_524B; // "SUBSMARK"

// Header state word for a live block that has no mark and is in the work
// list of a mark in steps (`compiler.md` §356 rule 10). Only the barrier
// sets it, and only during a cycle. A step gives the block the mark. The
// end empties the work list, so the sweep never reads it. Each test of a
// live block accepts it.
const GREY_STATE: u64 = 0x5355_4253_4752_4559; // "SUBSGREY"

// Total block size (header + payload capacity) of the smallest size
// class: fits the 16-byte header plus a 16-byte payload (the `tree`
// benchmark's node) exactly.
const SMALLEST_BLOCK: usize = 32;
// Total block size of the largest class; anything needing more is an
// individual system allocation with a `LargeAlloc` record.
const LARGEST_BLOCK: usize = 4096;
// Classes are power-of-two block sizes: 32, 64, ..., 4096.
const NUM_CLASSES: usize =
    (LARGEST_BLOCK.trailing_zeros() - SMALLEST_BLOCK.trailing_zeros() + 1) as usize;
// Bytes per chunk; every chunk serves a single size class, so its block
// grid is uniform and membership is computable (§8.1b).
const CHUNK_SIZE: usize = 64 * 1024;

/// One ship-tier arena chunk: a system allocation carved into
/// equal-size blocks of one size class. `base` is 16-aligned and every
/// block size is a multiple of 16, so payloads keep 16-byte alignment.
struct Chunk {
    base: *mut u8,
    layout: Layout,
    /// Total block size (header + payload capacity); the grid pitch.
    block_size: usize,
    /// Size-class index (selects the free list).
    class: usize,
    /// Blocks handed out so far; the membership/sweep watermark.
    bump: usize,
    /// The request of each block, by block index: the size that the
    /// allocation of the block added to the requested bytes. A release
    /// subtracts it (`compiler.md` §346 rules 1 and 1a). A request is at
    /// most `LARGEST_BLOCK - HEADER_SIZE`, so it fits in 16 bits.
    requests: Box<[u16]>,
}

/// A ship-tier allocation above `LARGEST_BLOCK` (§8.1b): an individual
/// system allocation, keyed by payload address in `Context::large` so
/// it stays enumerable. Presence in the map means live (records are
/// removed when freed); the block still carries the 16-byte header for
/// generated code and for the collect mark state.
struct LargeAlloc {
    base: *mut u8,
    layout: Layout,
    payload_size: usize,
}

/// Test-only balance of arena resources a Context holds, shared out via
/// `Arc` so a test can observe that `Drop` released everything.
#[cfg(test)]
#[derive(Default)]
pub(crate) struct ArenaStats {
    chunks: std::sync::atomic::AtomicUsize,
    large: std::sync::atomic::AtomicUsize,
    membership_lookups: std::sync::atomic::AtomicUsize,
    // compiler.md §344 acceptance 2: payload words that the mark reads.
    words_read: std::sync::atomic::AtomicUsize,
    // compiler.md §348 acceptance 6: unreachable objects that the step of
    // rule 3 reads.
    completed_task_objects_read: std::sync::atomic::AtomicUsize,
    pub(crate) string_intern_scans: std::sync::atomic::AtomicUsize,
    container_delete_entries: std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl ArenaStats {
    pub(crate) fn owned_resources(&self) -> (usize, usize) {
        use std::sync::atomic::Ordering;

        (
            self.chunks.load(Ordering::SeqCst),
            self.large.load(Ordering::SeqCst),
        )
    }
}

/// Payload layout of a dynamic array (Q4): length, capacity, element
/// size, a pointer to a separate `CLASS_ARRAY_DATA` allocation, and the
/// counted-array holder count at offset 32. The native borrow count uses
/// offset 36 (compiler.md §323 rule 4).
#[repr(C)]
struct ArrayHeader {
    len: u64,
    cap: u64,
    elem_size: u64,
    data: *mut u8,
    holders: u32,
    // compiler.md §323 rule 4: this field uses the header padding.
    native_borrows: u32,
}

struct Allocation {
    base: *mut u8,
    layout: Layout,
    payload_size: usize,
    class_id: u32,
    marked: bool,
}

#[derive(Clone, Copy)]
enum MarkSource {
    Root {
        set: &'static str,
        index: usize,
        word: usize,
    },
    Payload {
        class_id: u32,
        address: usize,
        word: usize,
    },
}

#[derive(Clone, Copy)]
enum MarkTraceTarget {
    All,
    Strings,
    Address(usize),
}

struct MarkTracer {
    target: MarkTraceTarget,
    records: Vec<String>,
}

impl MarkTracer {
    fn new(target: MarkTraceTarget) -> Self {
        Self {
            target,
            records: Vec::new(),
        }
    }

    fn matches(&self, address: usize, class_id: u32) -> bool {
        matches!(self.target, MarkTraceTarget::All)
            || matches!(self.target, MarkTraceTarget::Strings if class_id == CLASS_STRING)
            || matches!(self.target, MarkTraceTarget::Address(target) if target == address)
    }

    fn record(&mut self, address: usize, class_id: u32, source: MarkSource) {
        if !self.matches(address, class_id) {
            return;
        }
        let source = match source {
            MarkSource::Root { set, index, word } => {
                format!("source=root set={set} index={index} word={word} value=0x{address:x}")
            }
            MarkSource::Payload {
                class_id,
                address: parent,
                word,
            } => format!(
                "source=payload {} address=0x{parent:x} word={word} \
                 value=0x{address:x}",
                trace_class(class_id)
            ),
        };
        let record = format!(
            "SUBSCRIPT_MARK_TRACE payload=0x{address:x} {} {source}",
            trace_class(class_id)
        );
        eprintln!("{record}");
        self.records.push(record);
    }
}

/// The class of a mark-trace record: the class id that a host sees, and the
/// handle fact of an array class that holds no handle (compiler.md §344
/// rule 2). A reader compares the id with the allocation report of the host.
fn trace_class(class_id: u32) -> String {
    let reported = reported_class_id(class_id);
    if reported == class_id {
        format!("class_id={class_id}")
    } else {
        format!("class_id={reported} elements=no_handle")
    }
}

fn mark_trace_target() -> Option<MarkTraceTarget> {
    // Set SUBSCRIPT_MARK_TRACE to one payload address (decimal or 0x-prefixed
    // hexadecimal), `strings`, or `all`. The marker prints each word that
    // pushes a selected allocation. The variable is absent by default.
    let value = std::env::var("SUBSCRIPT_MARK_TRACE").ok()?;
    if value == "all" {
        return Some(MarkTraceTarget::All);
    }
    if value == "strings" {
        return Some(MarkTraceTarget::Strings);
    }
    let address = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .map_or_else(
            || value.parse::<usize>(),
            |digits| usize::from_str_radix(digits, 16),
        );
    match address {
        Ok(address) => Some(MarkTraceTarget::Address(address)),
        Err(error) => {
            eprintln!("SUBSCRIPT_MARK_TRACE ignored invalid payload address `{value}`: {error}");
            None
        }
    }
}

/// Host allocations used only while recursively lowering one foreign-call
/// argument tree (§32/§33). They are deliberately outside the managed heap:
/// a callback may collect while C is borrowing scratch arrays or pointed-to
/// structs. Nested foreign calls take a length mark and release only their
/// own suffix.
struct BoundaryScratchAllocation {
    base: *mut u8,
    layout: Layout,
}

// compiler.md §323: a call scope owns each exact storage snapshot.
enum BoundaryBorrow {
    Scope {
        watch: (usize, usize),
        scratch: usize,
    },
    Value {
        value: usize,
        array_count: Option<u32>,
    },
}

/// Ship-tier module-global storage owned directly by one Context.
struct ModuleGlobals {
    base: *mut u8,
    layout: Layout,
}

/// One retained-and-poisoned exact-size allocation, in retirement order.
struct RetainedAllocation {
    payload: usize,
    base: *mut u8,
    layout: Layout,
}

/// Fast deterministic hashing for Context-owned, 16-byte-aligned payload
/// addresses. Script data cannot choose these keys, so randomized hashing
/// buys no collision-resistance here.
#[derive(Default)]
pub(crate) struct AddressHasher(u64);

impl Hasher for AddressHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        // HashSet<usize> dispatches to `write_usize`; keep a complete
        // implementation for the Hasher contract and future refactors.
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100_0000_01b3);
        }
        self.0 = hash;
    }

    fn write_usize(&mut self, value: usize) {
        // Remove the guaranteed alignment zeros, then use the FxHash
        // multiplier to spread adjacent allocator addresses. The low bits
        // of a product depend only on the low bits of the input, and the
        // map takes its first bucket from the low bits of the hash. The
        // payloads of page-aligned allocations differ only above bit 12, so
        // the high half of the product, which depends on each input bit,
        // rotates into the low half (`compiler.md` §355 rule 5).
        self.0 = ((value >> 4) as u64)
            .wrapping_mul(0x517c_c1b7_2722_0a95)
            .rotate_left(32);
    }
}

type AddressSet = HashSet<usize, BuildHasherDefault<AddressHasher>>;

// Valid boundary callbacks have a null `env`, so §14.4a exposes the
// `(code, userdata1, userdata2)` identity. Keeping `env` in the internal
// key prevents invalid non-null environments from aliasing in release
// builds, where the premise assertion is disabled.
type CallbackIdentity = (*const u8, *const u8, *mut u8, *mut u8);

/// A registered C-callback binding. The language's function value
/// is a `(code, env)` pair with the calling convention `(ctx, env,
/// args...)`; a C callback wants a bare `(fnptr, void* userdata)`. A
/// generic C-ABI trampoline ([`crate::ffi::subscript_rt_cb_trampoline`]) bridges
/// the two: the record is what the trampoline receives through the C
/// `userdata` slot, so it carries everything the language convention needs
/// — the Context, the language `code`/`env`, and the *real* userdata the
/// script registered. Records live for the whole Context (the Q13
/// lifetime rule: userdata must outlive the registration that holds it).
///
/// The record carries **two** userdata slots (`userdata1`, `userdata2`,
/// §14.4), both delivered to the language callback. A callback-info
/// with one userdata slot binds the second as null.
#[repr(C)]
pub struct CallbackBinding {
    /// The Context the script runs under; captured at bind time.
    pub ctx: *mut Context,
    /// The language function value's code pointer (a wrapper taking
    /// `(ctx, env, args...)`, host C calling convention).
    pub code: *const u8,
    /// The language function value's environment pointer (null for a
    /// non-capturing function — the only kind usable as a C callback, C5).
    pub env: *const u8,
    /// The first userdata the script registered, passed back to the
    /// language callback unchanged.
    pub userdata1: *mut u8,
    /// The second userdata (§14.4); null when the callback-info carries
    /// only one slot.
    pub userdata2: *mut u8,
}

/// The script execution context.
///
/// `repr(C)` with a fixed prefix that generated code reads directly
/// (the runtime's ABI contract):
///
/// | offset | field | read by |
/// |---|---|---|
/// | 0 | trap flag (`u32`) | every emitted trap check |
/// | 4 | reload epoch (`u32`) | coroutine resume, hot-reload mode |
/// | 8 | function table (`*const *const u8`) | script calls, hot-reload mode |
/// | 16 | module-global block (`*mut u8`) | global access, ship C and hot reload |
/// | 24 | host-entry-active flag (`u32`) | ship C host entry wrappers (§223) |
/// | 28 | collection pending flag (`u8`) | collection polls (§342 rule 9) |
/// | 29 | mark-in-progress flag (`u8`) | stores of a reference (§356 rule 12) |
///
/// Everything past the prefix is opaque to generated code. The function
/// table and reload epoch are read only by code lowered in reload mode;
/// ship C and hot-reload code both read the module-global block slot.
#[repr(C)]
pub struct Context {
    pub(crate) trap_flag: u32,
    reload_epoch: u32,
    fn_table: *const *const u8,
    globals: *mut u8,
    // compiler.md §223: non-zero while a host entry of this Context runs.
    host_entry_active: u32,
    // compiler.md §342 rule 5: the pending flag. Generated code loads it at
    // `Context::collection_pending_offset()`.
    pub(crate) collection_pending: u8,
    // compiler.md §356 rule 12: 1 while a mark in steps is in progress.
    // Generated code loads it at `Context::mark_in_progress_offset()`.
    pub(crate) mark_in_progress: u8,
    // The ship C tier installs one layout-fixed block here. Reload mode
    // instead points `globals` at storage owned by its ReloadSession and
    // leaves this empty.
    module_globals: Option<ModuleGlobals>,
    // Parent-owned worker handles. Queue synchronization lives entirely in
    // the worker module; the Context itself remains thread-affine.
    workers: WorkerSet,
    is_worker: bool,
    script_depth: u32,
    // Active frames are tracked separately while a callback is on the stack
    // so explicit collection keeps the running frame alive.
    // §94 scheduler state: runnable continuations in FIFO order, and the
    // frames that wait for the next host checkpoint.
    pub(crate) async_ready: VecDeque<AsyncJob>,
    async_parked: VecDeque<*mut u8>,
    // §94.2: clearance transfers the recorded ready job to stopped storage.
    async_trapping: Option<(AsyncJob, TrapKind)>,
    async_stopped: Vec<*mut u8>,
    active_async_frames: Vec<usize>,
    // §70 held async handles. The reference count itself occupies the
    // frame header's four-byte `reserved` word; Context metadata holds
    // reload provenance, the fulfilled-value size the scheduler needs, the
    // cached completion, and the continuations registered on the frame.
    // Registered frame addresses use the same pointer hash as callback registrations.
    pub(crate) async_frames: HashMap<usize, AsyncFrameMeta, BuildHasherDefault<AddressHasher>>,
    next_async_task_id: u64,
    context_id: u64,
    next_host_operation_id: u64,
    host_operations: HashMap<u64, usize>,
    pub(crate) file_provider: Option<crate::ffi::FileProvider>,
    pub(crate) counted_maps: HashMap<usize, Vec<u8>>,
    task_groups: HashMap<usize, task_group::Group>,
    // §113.2 rule 4: live payload bytes (§18.2d) in both memory modes.
    // Every site that changes the live set moves it, so a per-frame host
    // read costs the same at every live count.
    live_bytes_counter: usize,
    // compiler.md §342 and §346: the mode, the limit, the requested bytes,
    // the recorded failures, and the detection schedule.
    collection: collection::CollectionState,
    // Exact-size live allocations. The dev tier uses this path; a ship
    // Context switches to it when freed-handle diagnostics are enabled.
    // Collection marks and sweeps only this map.
    allocations: HashMap<usize, Allocation>,
    boundary_scratch: Vec<BoundaryScratchAllocation>,
    pub(crate) boundary_watch: crate::ffi::watch::WatchPool,
    boundary_borrows: Vec<BoundaryBorrow>,
    // Diagnostic-mode retained-and-poisoned addresses. Exact membership
    // preserves double-delete classification without putting dead records
    // in the map collection sweeps.
    dead_allocations: AddressSet,
    // FIFO ownership records for retained-dead backing allocations. The
    // collector never walks this queue; budget eviction pops from its front.
    retained_allocations: VecDeque<RetainedAllocation>,
    // Exact sum of `retained_allocations` layout bytes.
    retained_bytes: usize,
    stdout: Vec<u8>,
    print_observer: Option<PrintObserver>,
    print_observer_userdata: *mut c_void,
    trap: Option<TrapRecord>,
    // compiler.md §115.6 rule 1: the Error object behind word state 2.
    pub(crate) pending_exception: Option<crate::exception::PendingException>,
    // compiler.md §115.5 rule 7: the exceptions that wait while the hooks
    // of an exception exit run, innermost last.
    pub(crate) parked_exceptions: Vec<crate::exception::PendingException>,
    trap_observer: Option<TrapObserver>,
    trap_observer_userdata: *mut c_void,
    trap_observer_active: bool,
    diagnostics_observer: Option<DiagnosticsObserver>,
    diagnostics_observer_userdata: *mut c_void,
    binding_count_advisory_threshold: u64,
    interned: HashMap<(usize, usize), usize>,
    // One ordinary allocated string per distinct astral scalar observed by
    // string `for…of`. Values are permanent collection roots.
    astral_code_points: HashMap<u32, usize>,
    shadow: Vec<(usize, usize)>,
    roots: Vec<(usize, usize)>,
    // Only counted class allocations have a release description.
    object_descriptions: HashMap<usize, Vec<u8>>,
    callbacks: Vec<Box<CallbackBinding>>,
    callback_interns: HashMap<CallbackIdentity, *mut CallbackBinding>,
    // The live set of §111: the open and the active callback
    // registrations. `crate::registration` owns every operation on it.
    pub(crate) registrations: crate::registration::RegistrationSet,
    // Transient JSON output builders (stdlib.md §13). Untracked
    // serializers create no active-reference set; tracked ones do so
    // explicitly.
    json_builders: crate::json::JsonBuilders,
    // Transient parsed JSON syntax trees. They contain no language
    // allocations and are removed before JSON.parse returns.
    json_parsers: crate::json::JsonParsers,
    // The ship construction path uses the §8.1b arena while freed-handle
    // diagnostics are off. The dev path keeps exact-size individual
    // allocations so §18.2d accounting remains exact.
    ship_arena: bool,
    // §8.1a-3 diagnostic mode. When true, freed allocations at or above
    // `freed_handle_diagnostics_min_payload_bytes` are retained and poisoned
    // within `freed_handle_diagnostics_max_retained_bytes`. Both construction
    // paths default to false.
    freed_handle_diagnostics: bool,
    // Requested-payload boundary for diagnostic retention. This is the same
    // quantity exact-size `live_bytes` sums, not the allocation layout size.
    freed_handle_diagnostics_min_payload_bytes: usize,
    // Hard ceiling on retained layout bytes. Oldest records are evicted to
    // make room for a newly retired allocation.
    freed_handle_diagnostics_max_retained_bytes: usize,
    // The diagnostic setting is immutable after the first object-level
    // allocation request, including one rejected by fault injection.
    allocation_started: bool,
    // The `Math.random` PRNG (stdlib.md §2), default-seeded on every
    // construction path so dev and ship draw the same contract stream.
    rng: crate::math::Rng,
    // The `Date.now` source (stdlib.md §3): `Some` pins the clock
    // (tests, replays); `None` reads the system UTC clock.
    now_override: Option<i64>,
    // The maximum matching work for one budgeted regex search.
    regex_budget: u64,
    regex: crate::regexops::RegexStore,
    // One-shot object-request allocation fault. `Some(n)` refuses the
    // n-th subsequent Context::alloc request; underlying arena chunk
    // allocations are deliberately not counted because their sequence
    // is tier-specific.
    alloc_fail_countdown: Option<u64>,
    // ----- ship-tier arena state (§8.1b); unused in diagnostic mode -----
    // Every chunk, in creation order.
    chunks: Vec<Chunk>,
    // The page table from a 64 KiB page to the chunks that have a byte in
    // it: the membership lookup (`compiler.md` §355 rule 1).
    chunk_pages: chunk_pages::ChunkPages,
    // Per-class LIFO free list head: a freed payload address, 0 when
    // empty; the next link is the freed payload's first word, and the
    // index of its chunk the second word (`compiler.md` §346 rule 1a).
    free_heads: [usize; NUM_CLASSES],
    // Per-class chunk currently being bump-allocated (index into
    // `chunks`), if any.
    open: [Option<usize>; NUM_CLASSES],
    // Allocations above LARGEST_BLOCK, keyed by payload address
    // (`compiler.md` §355 rule 5).
    large: HashMap<usize, LargeAlloc, BuildHasherDefault<AddressHasher>>,
    // compiler.md §356 rules 1 to 9: the state of a mark in steps.
    mark_cycle: mark_cycle::MarkCycle,
    #[cfg(test)]
    pub(crate) stats: std::sync::Arc<ArenaStats>,
}

impl Drop for Context {
    fn drop(&mut self) {
        // Closing before joining wakes children blocked in inbox waits. The
        // worker threads release their own Contexts before join completes.
        self.workers.shutdown();
        self.boundary_scope_release(0);
        self.boundary_scratch_release(0);
        if let Some(block) = self.module_globals.take() {
            // SAFETY: `base`/`layout` came from `alloc_zeroed` in
            // `init_module_globals` and are freed exactly once, here.
            unsafe { dealloc(block.base, block.layout) };
        }
        for a in self.allocations.values() {
            // SAFETY: `base`/`layout` came from `alloc_zeroed` in
            // `Context::alloc` and are freed exactly once, here.
            unsafe { dealloc(a.base, a.layout) };
        }
        for a in &self.retained_allocations {
            // SAFETY: retained records own allocations not present in the
            // live map; any evicted records were already popped and freed.
            unsafe { dealloc(a.base, a.layout) };
        }
        // Ship-tier arena (§8.1b): chunks and large records are freed
        // wholesale — Context-scoped memory.
        for c in &self.chunks {
            // SAFETY: `base`/`layout` came from `alloc_zeroed` in
            // `arena_new_chunk` and are freed exactly once, here.
            unsafe { dealloc(c.base, c.layout) };
        }
        for a in self.large.values() {
            // SAFETY: `base`/`layout` came from `alloc_zeroed` in
            // `arena_alloc_large` and are freed exactly once, here.
            unsafe { dealloc(a.base, a.layout) };
        }
        #[cfg(test)]
        {
            self.stats
                .chunks
                .fetch_sub(self.chunks.len(), std::sync::atomic::Ordering::SeqCst);
            self.stats
                .large
                .fetch_sub(self.large.len(), std::sync::atomic::Ordering::SeqCst);
        }
    }
}

impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context")
            .field("trap_flag", &self.trap_flag)
            .field("allocations", &self.allocations.len())
            .field("dead_allocations", &self.dead_allocations.len())
            .field("stdout_len", &self.stdout.len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
#[path = "context/tests.rs"]
mod tests;

#[path = "context/async_scheduler.rs"]
mod async_scheduler;
mod host_operation;
mod task_group;
pub use host_operation::{completion_kind, CompletionEndpoint, CompletionStatus};
#[cfg(test)]
#[path = "context/async_drain_poll_tests.rs"]
mod async_drain_poll_tests;
#[cfg(test)]
#[path = "context/task_group_tests.rs"]
mod task_group_tests;
pub(crate) use async_scheduler::AsyncFrameMeta;
use async_scheduler::AsyncJob;
pub use async_scheduler::AsyncStepReport;
#[path = "context/async_inspection.rs"]
mod async_inspection;
pub use async_inspection::{AsyncTaskInfo, AsyncTaskVisitor};

#[path = "context/lifecycle.rs"]
mod lifecycle;

#[path = "context/memory.rs"]
mod memory;

#[path = "context/chunk_pages.rs"]
mod chunk_pages;

#[path = "context/collection.rs"]
mod collection;

#[path = "context/collection_stats.rs"]
mod collection_stats;

#[path = "context/mark_cycle.rs"]
mod mark_cycle;

#[path = "context/sweep_steps.rs"]
mod sweep_steps;

#[cfg(test)]
#[path = "context/sweep_steps_tests.rs"]
mod sweep_steps_tests;

#[cfg(test)]
#[path = "context/mark_cycle_tests.rs"]
mod mark_cycle_tests;

#[cfg(test)]
#[path = "context/mark_writer_tests.rs"]
mod mark_writer_tests;
pub use collection_stats::CollectionStats;

#[cfg(test)]
#[path = "context/collection_stats_tests.rs"]
mod collection_stats_tests;

#[path = "context/operation_root.rs"]
mod operation_root;
pub(crate) use collection::CollectionSettings;
pub use collection::{
    CollectionMode, ExitService, DEFAULT_COLLECTION_MODE, DEFAULT_COLLECTION_STEP_WORDS,
    DEFAULT_MIN_HEADROOM_BYTES, MAX_DETECTION_INTERVAL,
};
pub(crate) use operation_root::{root_word, OperationRoot};

// compiler.md §342 rule 9: generated code loads the pending flag at a
// fixed offset of the prefix.
const _: () = assert!(Context::collection_pending_offset() == 28);
// compiler.md §356 rule 12: generated code loads the mark-in-progress flag
// at a fixed offset of the prefix, beside the pending flag.
const _: () = assert!(Context::mark_in_progress_offset() == 29);

#[cfg(test)]
#[path = "context/async_all_tests.rs"]
mod async_all_tests;

#[cfg(test)]
#[path = "context/async_race_tests.rs"]
mod async_race_tests;

#[cfg(test)]
#[path = "context/array_fact_tests.rs"]
mod array_fact_tests;

mod counted;

mod completed_tasks;
use completed_tasks::CompletedTasks;

#[cfg(test)]
#[path = "context/completed_task_tests.rs"]
mod completed_task_tests;
