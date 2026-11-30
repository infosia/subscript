/*
 * interop.h — synthetic C interop fixture for the P5 layout proof.
 *
 * This header is invented for this project's own interop vertical slice
 * (specs/blocks/compiler.md §12). It names and depends on no external
 * project, library, or platform API; every identifier uses a synthetic
 * `Sub` prefix. It contains only C structs, enums, opaque-handle
 * typedefs, and function-pointer typedefs — no unions and no bitfields
 * (§12.1): the C-ABI layout-identity guarantee (design invariant 1) is
 * about C structs / enums / pointers / function-pointers /
 * opaque-handles only.
 *
 * It exercises, one construct per plan §4 interop pattern:
 *   1. an intrusive extension chain (embedded header + two extensions);
 *   2. a (pointer, count) array-pair descriptor;
 *   3. a length-carrying string view (no NUL assumption);
 *   4. a callback-info struct (function pointer + userdata);
 *   5. an opaque handle with create / retain / release.
 *
 * The `offsetof` proof (§12.3) mirrors every struct here that is
 * expressible as a language `@ValueType class` and asserts byte-identical
 * layout against the platform C compiler. Function declarations carry no
 * layout and exist only so P5.2/P5.3 can build the mirror generator and
 * the linked callee on top of this fixture.
 */

#ifndef SUBSCRIPT_INTEROP_H
#define SUBSCRIPT_INTEROP_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* Clang enables whole-header nullability-completeness warnings as soon as
 * one explicit qualifier appears. This fixture intentionally qualifies only
 * the §31 handle fields and §35 handle parameter under test; all older pointer
 * positions retain their established contract and mirror, so suppress that
 * completeness warning. */
#if defined(__clang__)
#pragma clang diagnostic ignored "-Wnullability-completeness"
#endif

/* Binary16 storage spelling. The gate compiler is clang (§11), where
 * `_Float16` has an unambiguous IEEE binary16 representation. Do not
 * substitute an integer fallback: bindgen must fail loud on targets
 * without a real half-width float instead of emitting a wrong mirror.
 * No fixture code performs arithmetic on this type. */
typedef _Float16 SubFloat16;

/* ---- Pattern 1: intrusive extension chain -------------------------- */

/* Type tag identifying the concrete struct behind a chain header. */
typedef enum SubChainKind {
    SUB_CHAIN_KIND_BASE = 0,
    SUB_CHAIN_KIND_EXT_A = 1,
    SUB_CHAIN_KIND_EXT_B = 2
} SubChainKind;

/* Common header embedded as the first field of every chainable struct.
 * A reader walks `next`, switching on `sType`. */
typedef struct SubChainHeader {
    SubChainKind sType;
    struct SubChainHeader *next;
} SubChainHeader;

/* Extension whose first field is the common header (structurally an
 * "is-a" chain node), followed by extra scalar payload. */
typedef struct SubChainExtA {
    SubChainHeader header;
    float intensity;
    uint32_t flags;
} SubChainExtA;

/* A second, differently sized extension: proves the chain admits more
 * than one concrete follower. */
typedef struct SubChainExtB {
    SubChainHeader header;
    double scale;
    int32_t level;
} SubChainExtB;

/* Walks a chain and folds the payload scalars of tagged ExtA and ExtB
 * nodes in field order. A tagged node must address the matching
 * extension's embedded header; unsigned accumulation defines wrapping,
 * and casting each float to int32_t before folding makes the payload
 * read-back an exact observable. */
int32_t subChainPayloadValue(SubChainHeader *chain);

/* ---- Pattern 2: (pointer, count) array-pair descriptor ------------- */

/* Borrowed view over a contiguous run of elements; the callee reads
 * `count` items starting at `items` and does not take ownership. */
typedef struct SubBufferView {
    const uint32_t *items;
    size_t count;
} SubBufferView;

/* ---- Pattern 3: length-carrying string view ------------------------ */

/* UTF-8 bytes plus an explicit length; no terminating NUL is assumed. */
typedef struct SubStringView {
    const char *data;
    size_t len;
} SubStringView;

/* ---- Pattern 4: callback info (function pointer + userdata) --------- */

/* Callback receiving a string view by value plus TWO opaque userdata
 * pointers supplied at registration time (§14.4): the common
 * two-userdata callback shape a production async C API uses. */
typedef void (*SubLogCallback)(SubStringView message, void *userdata1, void *userdata2);

/* Registration record: the callback plus two independent userdata
 * slots (a primary sink and an auxiliary context). */
typedef struct SubCallbackInfo {
    SubLogCallback callback;
    void *userdata;
    void *userparam;
} SubCallbackInfo;

/* ---- Alignment-exercising payload structs -------------------------- */
/* These are not one of the five patterns; they exist so the mirrored
 * set includes a fixed C array and non-trivial interior padding, making
 * the offsetof proof discriminating (§12.1, §12.3). */

/* Fixed C array (mirrors FixedArray<f32, 16>) followed by mixed scalars
 * that force interior and trailing padding. */
typedef struct SubTransform {
    float basis[16];
    int32_t bone;
    double weight;
    bool visible;
} SubTransform;

/* A minimal mixed-alignment struct: bool then f64 forces 7 bytes of
 * padding, exercising the worst-case leading gap. */
typedef struct SubSample {
    bool a;
    double b;
    int32_t c;
    float d;
} SubSample;

/* ---- Pattern 5: opaque handle with create / retain / release ------- */

/* Handle to an incomplete type: callers hold the pointer, never the
 * layout. Not mirrorable as a value class (no visible fields); it lowers
 * to a pointer-sized handle at the language boundary (P5.2). */
typedef struct SubDevice_T *SubDevice;

/* Lifecycle declarations only; a minimal implementation is P5.3's
 * concern and is not needed for the layout proof. */
SubDevice subDeviceCreate(SubChainHeader *chain);
void subDeviceRetain(SubDevice device);
void subDeviceRelease(SubDevice device);

/* Representative uses of the pattern structs, so the mirror generator
 * (P5.2) has foreign functions to bind. Declarations only. */
void subDeviceSubmit(SubDevice device, SubBufferView commands);
void subDeviceSetLogger(SubDevice device, SubCallbackInfo logger);
void subDeviceSetLabel(SubDevice device, SubStringView label);

/* Q34 deterministic foreign poll: returns ready after two pending
 * attempts. The caller supplies its attempt number, so repeated test runs
 * share no hidden fixture state. */
int32_t subDevicePoll(int32_t attempt);

/* ---- Pattern 2 (cont.): typed slice descriptors, multiple element ----
 *      types.
 *
 * The (pointer, count) descriptor generalizes across primitive element
 * types: each `SubSlice*` borrows a contiguous run of one element type,
 * and the matching `subSliceChecksum*` reads all `count` elements from
 * `items` — the borrow is zero-copy, the callee reading the caller's own
 * array storage directly. This is the generic "typed descriptor →
 * (array, count) converted host-side" facade that lets a caller hand a
 * primitive array to a C API with no copy, for any element type, not
 * just the u32 case (SubBufferView above; no specific external API is
 * named). Each checksum is an order-sensitive, i32-wrapping rolling hash
 * `h = h*31 + (int32_t)items[i]`, computed in unsigned arithmetic so the
 * wrap is well-defined; float elements are cast to int32_t first, so the
 * result is exact and independent of floating-point format. Deterministic
 * and headless. */

typedef struct SubSliceF32 {
    const float *items;
    size_t count;
} SubSliceF32;

typedef struct SubSliceI32 {
    const int32_t *items;
    size_t count;
} SubSliceI32;

typedef struct SubSliceF64 {
    const double *items;
    size_t count;
} SubSliceF64;

typedef struct SubSliceI64 {
    const int64_t *items;
    size_t count;
} SubSliceI64;

typedef struct SubSliceU8 {
    const uint8_t *items;
    size_t count;
} SubSliceU8;

typedef struct SubSliceI8 {
    const int8_t *items;
    size_t count;
} SubSliceI8;

typedef struct SubSliceU16 {
    const uint16_t *items;
    size_t count;
} SubSliceU16;

typedef struct SubSliceI16 {
    const int16_t *items;
    size_t count;
} SubSliceI16;

typedef struct SubSliceF16 {
    const SubFloat16 *items;
    size_t count;
} SubSliceF16;

int32_t subSliceChecksumF32(SubSliceF32 data);
int32_t subSliceChecksumI32(SubSliceI32 data);
int32_t subSliceChecksumF64(SubSliceF64 data);
int32_t subSliceChecksumI64(SubSliceI64 data);
int32_t subSliceChecksumU8(SubSliceU8 data);
int32_t subSliceChecksumI8(SubSliceI8 data);
int32_t subSliceChecksumU16(SubSliceU16 data);
int32_t subSliceChecksumI16(SubSliceI16 data);
int32_t subSliceChecksumF16(SubSliceF16 data);

/* ==== P6.2 production-C binding shapes (compiler.md §13.2) ============= */

/* ---- Flag typedef end-to-end ---------------------------------------- *
 *
 * A `uintN` alias plus `static const` members combinable with `|` (Q18).
 * The mirror maps the alias to the sized integer type of its C type (here
 * `u64`) and declares each member as `declare const NAME: SubAccess & V;` (bindgen reads the value
 * from the C `static const`, compiler.md §364). subAccessMatches reports
 * whether every bit in `required` is set in `mask`: the bit test. */

typedef uint64_t SubAccess;
static const SubAccess SUB_ACCESS_NONE = 0x0;
static const SubAccess SUB_ACCESS_READ = 0x1;
static const SubAccess SUB_ACCESS_WRITE = 0x2;
static const SubAccess SUB_ACCESS_EXEC = 0x4;

int32_t subAccessMatches(SubAccess mask, SubAccess required);

/* ---- Descriptor-embedded (count, pointer) array --------------------- *
 *
 * Production headers place an array as adjacent count+pointer fields
 * inside a larger struct, not as a standalone descriptor. The mirror
 * recognizes the `size_t <n>Count; const T* <n>;` pair by name, maps the
 * pointer field to `T[]`, and elides the count; the lowering reconstructs
 * the pair count-first from the one array (zero-copy). `layer` makes this
 * a genuinely larger struct (>16 bytes, exercising the by-reference ABI
 * path). subDrawListTotal sums `layer + every draw`. */

typedef struct SubDrawList {
    uint32_t layer;
    size_t drawsCount;
    const uint32_t *draws;
} SubDrawList;

int32_t subDrawListTotal(SubDrawList list);

/* ---- Untyped bulk-data facade --------------------------------------- *
 *
 * A `const void* data, size_t size` (byte-size) API, plus a thin typed C
 * facade taking a typed slice descriptor (as SubSliceF32) that computes
 * `size = count * sizeof(T)` and forwards to the untyped API zero-copy.
 * The subscript program passes an `f32[]` to the facade (bound as `T[]`);
 * the untyped API records the byte size in its checksum. The documented
 * path for `void*`+byte-size APIs. */

int32_t subBulkConsume(const void *data, size_t size);
int32_t subBulkConsumeF32(SubSliceF32 data);

/* ==== P6.3 async callback model (compiler.md §13.3) =================== *
 *
 * Production callbacks register a callback-info NOW and fire it LATER,
 * host-driven, unlike P5's synchronous single fire (a28 / subDeviceSetLogger,
 * which fires inside the registering call). subDeviceOnComplete STORES the
 * callback + userdata in the device and returns without firing;
 * subDevicePump is the host driver that fires the stored callback AFTER the
 * registering call returned. The userdata-lifetime rule (Q13: userdata must
 * outlive the registration) is what makes the deferred fire correct — the
 * runtime's callback binding is Context-held (lives for the whole run), so
 * the binding stored at registration is still valid when a later pump reads
 * it back. The message pump fires carries a length derived from the device's
 * accumulated work (subDeviceSubmit's running sum plus chain depth), so the
 * callback observes work that happened BETWEEN registration and fire. */

typedef struct SubCompletionInfo {
    SubLogCallback callback;
    void *userdata;
} SubCompletionInfo;

void subDeviceOnComplete(SubDevice device, SubCompletionInfo info);
void subDevicePump(SubDevice device);

/* ==== P6.3 production-scale layout fixture (compiler.md §13.4) ======== *
 *
 * The P5 offsetof proof (§12.3) covered ~8 structs. These carry it to
 * production scale/complexity — dozens of structs mixing varied
 * scalar/padding layouts, nested by-value structs, flag-typedef fields,
 * intrusive chains, and descriptor-embedded arrays — so the offsetof suite
 * proves the C-ABI layout identity (invariant 1) holds at that scale. All
 * neutral and `Sub`-prefixed; no external API is named. Only C
 * structs/enums/pointers here (no unions, no bitfields — §12.1). The
 * two-field `{ const T*; size_t }` slice descriptors above (SubSlice*) are
 * also layout-proven; the offsetof suite mirrors them by their raw pair
 * layout. */

/* Varied scalar / padding layouts. */
typedef struct SubVec2 {
    float x;
    float y;
} SubVec2;

typedef struct SubVec3 {
    float x;
    float y;
    float z;
} SubVec3;

typedef struct SubVec4 {
    float x;
    float y;
    float z;
    float w;
} SubVec4;

typedef struct SubRect {
    int32_t x;
    int32_t y;
    uint32_t width;
    uint32_t height;
} SubRect;

typedef struct SubRange {
    uint64_t offset;
    uint64_t size;
} SubRange;

typedef struct SubColor {
    float r;
    float g;
    float b;
    float a;
} SubColor;

/* f64/f64/i32 forces trailing padding to an 8-byte size multiple. */
typedef struct SubTimings {
    double cpu;
    double gpu;
    int32_t frame;
} SubTimings;

/* bool/i64/bool/f32 forces two interior leading gaps. */
typedef struct SubMixed {
    bool enabled;
    int64_t id;
    bool visible;
    float ratio;
} SubMixed;

/* i32/bool/f64: a bool between a 4- and an 8-aligned field. */
typedef struct SubPadB {
    int32_t head;
    bool mid;
    double tail;
} SubPadB;

/* Production-shaped narrow payload: byte/short/binary16 fields mixed
 * with established 32- and 64-bit scalars. This is the P14 bindgen and
 * offsetof proof fixture. */
typedef struct SubNarrowPacket {
    uint8_t kind;
    int16_t delta;
    SubFloat16 weight;
    uint64_t serial;
    int8_t bias;
    uint16_t count;
    float scale;
} SubNarrowPacket;

/* Nested by-value structs. */
typedef struct SubExtent {
    uint32_t width;
    uint32_t height;
    uint32_t depth;
} SubExtent;

/* Nested struct + a flag-typedef field (SubAccess is the §13.2 uint64 flag
 * alias declared above). The 12-byte extent then a u32 then an 8-aligned
 * flag field exercises interior padding around a nested aggregate. */
typedef struct SubImageInfo {
    SubExtent extent;
    uint32_t mipLevels;
    SubAccess usage;
} SubImageInfo;

typedef struct SubBounds {
    SubVec3 min;
    SubVec3 max;
} SubBounds;

typedef struct SubViewport {
    SubRect rect;
    SubRange depth;
} SubViewport;

/* Two levels of nesting: SubNodeInfo -> SubBounds -> SubVec3. */
typedef struct SubNodeInfo {
    SubBounds bounds;
    uint32_t id;
    SubColor tint;
} SubNodeInfo;

/* Intrusive-chain extensions: the common SubChainHeader embedded first,
 * followed by differently sized/aligned payloads (adds to SubChainExtA/B). */
typedef struct SubChainExtC {
    SubChainHeader header;
    SubVec3 offset;
    uint32_t flags;
} SubChainExtC;

typedef struct SubChainExtD {
    SubChainHeader header;
    double scale;
    int64_t level;
    bool active;
} SubChainExtD;

/* A second, independent intrusive chain with its own header type. */
typedef struct SubEventHeader {
    int32_t kind;
    struct SubEventHeader *next;
} SubEventHeader;

typedef struct SubEventKey {
    SubEventHeader header;
    uint32_t code;
    bool pressed;
} SubEventKey;

typedef struct SubEventMove {
    SubEventHeader header;
    float dx;
    float dy;
} SubEventMove;

/* Flag-typedef fields leading a struct (SubAccess is 8-aligned). */
typedef struct SubPassInfo {
    SubAccess access;
    uint32_t width;
    uint32_t height;
} SubPassInfo;

typedef struct SubResourceDesc {
    SubAccess usage;
    SubRange range;
    uint32_t count;
} SubResourceDesc;

/* Descriptor-embedded (count, pointer) array inside a larger struct: the
 * mirror collapses `commandsCount`+`commands` to `u32[]`, but the raw C
 * layout (three fields) is what both tiers marshal, so the offsetof suite
 * proves that raw layout is what the language computes (as it does for
 * SubDrawList above). */
typedef struct SubCommandBuffer {
    uint32_t queue;
    size_t commandsCount;
    const uint32_t *commands;
} SubCommandBuffer;

int32_t subCommandBufferTotal(SubCommandBuffer buf);

/* ==== P7.1 incremental async/Future interop shapes (compiler.md §14) === */

/* ---- §14.1 Chained (two-level) flag alias --------------------------- *
 *
 * A production flag typedef spelled as TWO typedef levels: SubStageFlags is
 * a typedef of SubStageBits, itself a typedef of uint64_t. The mirror
 * follows the chain to the underlying integer (`type SubStageFlags = u64`),
 * emits each `static const` member as `declare const NAME: SubStageFlags
 * & V;` (compiler.md §364), and the members combine with `|` (Q18) and
 * cross to a foreign bit test as the one-level SubAccess flag (a33) does.
 * subStageMatches reports whether every bit of `required` is set in
 * `mask`. */

typedef uint64_t SubStageBits;
typedef SubStageBits SubStageFlags;
static const SubStageFlags SUB_STAGE_NONE = 0x0;
static const SubStageFlags SUB_STAGE_VERTEX = 0x1;
static const SubStageFlags SUB_STAGE_FRAGMENT = 0x2;
static const SubStageFlags SUB_STAGE_COMPUTE = 0x4;

int32_t subStageMatches(SubStageFlags mask, SubStageFlags required);

/* ---- §14.2 By-value boundary-struct return -------------------------- *
 *
 * A foreign function returns a boundary value class BY VALUE. The dev JIT
 * marshals the C-ABI struct return (small structs in registers, larger via
 * sret), subject to the §12.3a by-value-aggregate arch-gate; the ship tier
 * gets the direct C return. SubFuture is the small (register-returned,
 * 8-byte) async-future shape the production model uses; SubStats is the
 * larger (sret-returned, 24-byte) case, so one corpus entry proves both ABI
 * return paths. The returned value class is an ordinary in-language value
 * afterward (read its fields). */

typedef struct SubFuture {
    uint64_t id;
} SubFuture;

typedef struct SubStats {
    uint64_t submitted;
    uint64_t completed;
    uint64_t pending;
} SubStats;

/* Deterministic, no host state: id = request*3 + 1. */
SubFuture subFutureMake(uint32_t request);
/* Deterministic, no host state: (base, base*2, base*3). */
SubStats subStatsMake(uint32_t base);

/* ---- §14.3 Out field written by the callee -------------------------- *
 *
 * A caller-provided boundary struct passed BY REFERENCE (the `Struct | null`
 * boundary form): the callee WRITES its fields and the script reads them
 * back after the call. There is no copy-back — the callee wrote the caller's
 * own storage, because both tiers pass the address of the language struct's
 * storage (layout-identical to the C struct, invariant 1). This is the
 * out-field spelling of §14.3 ("or writes a struct out-field"); SubQueryStatus
 * is exactly the per-future status record the P7.2 out-array capstone fills
 * many of. subDeviceQuery writes status->future (derived from `request` plus
 * the device chain depth) and status->completed = 1. */

typedef struct SubQueryStatus {
    uint64_t future;
    int32_t completed;
} SubQueryStatus;

void subDeviceQuery(SubDevice device, uint32_t request, SubQueryStatus *status);

/* ==== P7.2 composed Future-shape async capstone (compiler.md §14.4/§14.5) ==
 *
 * The whole common main-thread-driven async model, composed: an async op
 * returns a future BY VALUE (§14.2) while taking a two-userdata callback-
 * info (§14.4) and storing it without firing (the a35 deferred model); a
 * host wait/process-events call takes an OUT-ARRAY of per-future status
 * records the callee writes (§14.3, the out-array generalization of a38's
 * out field) and fires the registered callback on the calling thread
 * (§14.6 main-thread model) delivering BOTH userdata. */

/* Per-future status the wait/process-events call writes: the future plus a
 * callee-written completed flag. The array element the out-array fills
 * many of; the same record shape as a38's SubQueryStatus. */
typedef struct SubWaitEntry {
    SubFuture future;
    int32_t completed;
} SubWaitEntry;

/* Mutable (pointer, count) descriptor over SubWaitEntry: the callee WRITES
 * each entry's `completed` through `entries` — the caller's own array
 * storage, layout-identical (invariant 1), so the writes are observed
 * after the call with no copy-back. The non-const pointer marks the
 * out/mutable array (§14.3), distinct from the const borrow of
 * SubBufferView / SubSlice*. The mirror absorbs it into `SubWaitEntry[]`. */
typedef struct SubWaitList {
    SubWaitEntry *entries;
    size_t count;
} SubWaitList;

/* Async op: registers the two-userdata callback-info, returns a future BY
 * VALUE (§14.2), and does NOT fire (deferred, like subDeviceOnComplete).
 * The future id is deterministic: request*3 + 1 (as subFutureMake). */
SubFuture subDeviceKickAsync(SubDevice device, uint32_t request, SubCallbackInfo info);

/* Host driver: writes each wait entry's `completed` flag, then fires the
 * registered async callback ON THE CALLING THREAD (§14.6) delivering both
 * userdata. The fired message length reports the number of entries
 * completed plus the device chain depth, so the callback observes the
 * wait. A no-op when nothing is registered. */
void subDeviceWait(SubDevice device, SubWaitList waits);

/* ==== R5 scalar array-pairs at parameter position (compiler.md §27) =====
 *
 * These functions use adjacent count-first scalar parameters directly,
 * rather than wrapping them in a descriptor struct. The mirror collapses
 * each pair to one language array. A const pointer reads the caller's bytes;
 * mutable pointers fill exactly the supplied array length in place. */

uint32_t subDeviceSumBytes(size_t dataCount, const uint8_t *data);
void subDeviceFillBytes(size_t dataCount, uint8_t *data);
void subDeviceFillShorts(size_t dataCount, uint16_t *data);

/* ==== R6 string-view fields in boundary structs (compiler.md §28) =======
 *
 * Keep the downstream descriptor spelling verbatim: `SGPUStringView label`
 * is the first field, followed by uint64_t/bool scalars. The language mirror
 * absorbs SGPUStringView into `string`; pointer-passed crossings marshal a
 * temporary SubBoundaryStringRecord in the C layout below. */

typedef struct SGPUStringView {
    const char *data;
    size_t len;
} SGPUStringView;

typedef struct SubBoundaryStringRecord {
    SGPUStringView label;
    uint64_t handle;
    bool enabled;
    uint64_t serial;
    uint64_t generation;
} SubBoundaryStringRecord;

/* Selector-based checker keeps every observation in one deterministic C
 * entry: 0 = byte sum, 1 = handle, 2 = enabled, 3 = serial. */
uint64_t subBoundaryStringCheck(const SubBoundaryStringRecord *record, uint32_t selector);

/* C -> script direction. `emptyLabel` writes an all-zero view; otherwise
 * the record receives a stable fixture message view. */
void subBoundaryStringFill(SubBoundaryStringRecord *record, bool emptyLabel);

/* ==== R7 nested aggregates + struct enum pairs (compiler.md §30) =======
 *
 * This is the downstream SGPUProbeTextureDescriptor evidence shape:
 * a string-view label, an embedded all-scalar extent aggregate, an adjacent
 * count-first enum-element pair, then trailing scalar fields. The mirror
 * must expose one `viewFormats: SGPUProbeFormat[]` field and no count. */

typedef enum SGPUProbeFormat {
    SGPU_PROBE_FORMAT_RGBA8 = 11,
    SGPU_PROBE_FORMAT_BGRA8 = 29,
    SGPU_PROBE_FORMAT_DEPTH24 = 47
} SGPUProbeFormat;

typedef struct SGPUProbeExtent3D {
    uint32_t width;
    uint32_t height;
    uint32_t depthOrArrayLayers;
} SGPUProbeExtent3D;

typedef struct SGPUProbeTextureDescriptor {
    SGPUStringView label;
    SGPUProbeExtent3D extent;
    size_t viewFormatsCount;
    const SGPUProbeFormat *viewFormats;
    SGPUProbeFormat format;
    uint32_t mipLevelCount;
    uint32_t sampleCount;
    uint32_t dimension;
    uint32_t usage;
} SGPUProbeTextureDescriptor;

/* Selector-based checker returns every component deterministically:
 * label sum/length, extent members, pair count/elements, then trailing
 * scalars. Out-of-range pair selectors return UINT64_MAX. */
uint64_t subProbeTextureDescriptorCheck(
    const SGPUProbeTextureDescriptor *descriptor,
    uint32_t selector);

/* Read-direction pin: replaces the view, embedded extent, and trailing
 * scalars. It intentionally leaves the borrowed pair intact. */
void subProbeTextureDescriptorFill(SGPUProbeTextureDescriptor *descriptor);

/* ==== R8 opaque handles in aggregate positions (compiler.md §31) =======
 *
 * The pipeline-layout-shaped record reuses the fixture's existing
 * registered SubDevice opaque handle. The adjacent const handle pair must
 * mirror as one `SubDevice[]` field and cross as the array's pointer-sized
 * backing elements. */

typedef struct SubProbePipelineLayoutDescriptor {
    SGPUStringView label;
    size_t bindGroupLayoutsCount;
    const SubDevice *bindGroupLayouts;
} SubProbePipelineLayoutDescriptor;

/* Selector 0/1 reports the label byte sum/length, selector 2 the collapsed
 * pair count, and selector 3+i the one-based index of element i's first
 * pointer-identical occurrence. */
uint64_t subProbePipelineLayoutCheck(
    const SubProbePipelineLayoutDescriptor *descriptor,
    uint32_t selector);

/* A bind-group-entry-shaped record: exactly one resource handle is normally
 * set. Both accepted `_Nullable` placements are kept in the fixture so the
 * committed mirror exercises libclang's prefix and suffix spellings. */
typedef struct SubProbeBindGroupEntry {
    uint32_t binding;
    _Nullable SubDevice buffer;
    SubDevice _Nullable sampler;
    SubDevice _Nullable textureView;
} SubProbeBindGroupEntry;

/* Returns bit 0/1/2 for non-NULL buffer/sampler/textureView respectively. */
uint32_t subProbeBindGroupEntryCheck(const SubProbeBindGroupEntry *entry);

/* C -> script direction: clears all three fields, writes `handle` into the
 * selected slot (0/1/2), and records `900 + selected` in binding. */
void subProbeBindGroupEntryFill(
    SubProbeBindGroupEntry *entry,
    uint32_t selected,
    SubDevice handle);

/* ==== R9 recursive lowering at embedded positions (compiler.md §32) === */

/* Case 1: compute descriptor -> embedded compute state -> string view. */
typedef struct SGPUProbeComputeState {
    SGPUStringView entryPoint;
    uint32_t workgroupX;
    uint32_t workgroupY;
    uint64_t constantSeed;
} SGPUProbeComputeState;

typedef struct SGPUProbeComputePipelineDescriptor {
    SGPUStringView label;
    SGPUProbeComputeState compute;
    uint32_t flags;
} SGPUProbeComputePipelineDescriptor;

uint64_t subProbeComputePipelineCheck(
    const SGPUProbeComputePipelineDescriptor *descriptor,
    uint32_t selector);

/* Case 2: render descriptor -> embedded vertex state -> buffer-layout pair
 * -> recursively rebuilt buffer-layout elements -> scalar attribute pair. */
typedef struct SGPUProbeVertexAttribute {
    uint32_t shaderLocation;
    uint32_t format;
    uint64_t offset;
} SGPUProbeVertexAttribute;

typedef struct SGPUProbeVertexBufferLayout {
    uint64_t arrayStride;
    uint32_t stepMode;
    size_t attributesCount;
    const SGPUProbeVertexAttribute *attributes;
} SGPUProbeVertexBufferLayout;

typedef struct SGPUProbeVertexState {
    uint32_t moduleId;
    size_t buffersCount;
    const SGPUProbeVertexBufferLayout *buffers;
} SGPUProbeVertexState;

typedef struct SGPUProbeRenderPipelineDescriptor {
    SGPUStringView label;
    SGPUProbeVertexState vertex;
    uint32_t primitive;
} SGPUProbeRenderPipelineDescriptor;

uint64_t subProbeRenderPipelineCheck(
    const SGPUProbeRenderPipelineDescriptor *descriptor,
    uint32_t selector);

/* Case 3: collapsed pair elements expand their own string views. */
typedef struct SGPUProbeConstantEntry {
    SGPUStringView key;
    double value;
} SGPUProbeConstantEntry;

typedef struct SGPUProbeProgrammableStage {
    size_t constantsCount;
    const SGPUProbeConstantEntry *constants;
    uint32_t stage;
} SGPUProbeProgrammableStage;

uint64_t subProbeProgrammableStageCheck(
    const SGPUProbeProgrammableStage *stage,
    uint32_t selector);

/* ==== R10 lowering through struct-pointer members (compiler.md §33) ===
 *
 * The fragment half of the downstream render-pipeline composition:
 * descriptor -> nullable fragment pointer -> entry-point string + constants
 * pair + color-target pair -> nullable blend pointer. Both pointed-to
 * structs must be rebuilt recursively while their C pointers remain valid
 * for the whole foreign call. */

typedef struct SGPUProbeBlendState {
    uint32_t colorOperation;
    uint32_t alphaOperation;
} SGPUProbeBlendState;

typedef struct SGPUProbeColorTargetState {
    uint32_t format;
    const SGPUProbeBlendState * _Nullable blend;
    uint32_t writeMask;
} SGPUProbeColorTargetState;

typedef struct SGPUProbeFragmentState {
    SGPUStringView entryPoint;
    size_t constantsCount;
    const SGPUProbeConstantEntry *constants;
    size_t targetsCount;
    const SGPUProbeColorTargetState *targets;
} SGPUProbeFragmentState;

typedef struct SGPUProbeFullRenderPipelineDescriptor {
    SGPUStringView label;
    const SGPUProbeFragmentState * _Nullable fragment;
} SGPUProbeFullRenderPipelineDescriptor;

/* Selector-based evidence covers every level. A null fragment returns
 * 7000 + selector behind the pointer; a missing target returns 8000 +
 * selector; a null blend returns 6000 + selector for its member selectors. */
uint64_t subProbeFullRenderPipelineCheck(
    const SGPUProbeFullRenderPipelineDescriptor *descriptor,
    uint32_t selector);

/* ==== OBS-3 handle beside arrays through a nullable member (§44) =====
 *
 * This is the missing downstream composition kept separate from the R10
 * fixture above so its established shape and golden remain unchanged:
 * descriptor -> nullable fragment pointer -> scalar nullable opaque handle
 * + entry-point string + two collapsed array pairs. */

typedef struct SGPUProbeHandleFragmentState {
    SubDevice _Nullable module;
    SGPUStringView entryPoint;
    size_t constantsCount;
    const SGPUProbeConstantEntry *constants;
    size_t targetsCount;
    const SGPUProbeColorTargetState *targets;
} SGPUProbeHandleFragmentState;

typedef struct SGPUProbeHandleRenderPipelineDescriptor {
    SGPUStringView label;
    const SGPUProbeHandleFragmentState * _Nullable fragment;
} SGPUProbeHandleRenderPipelineDescriptor;

/* Selector-based evidence covers the outer descriptor, fragment presence,
 * handle presence, string view, both pairs, and the nested target/blend
 * pointers. A null fragment returns 9000 + selector behind the pointer. */
uint64_t subProbeFullRenderPipelineWithHandleCheck(
    const SGPUProbeHandleRenderPipelineDescriptor *descriptor,
    uint32_t selector);

/* ==== OBS-3 nested structs behind an element pointer (§44.5) =========
 *
 * The final downstream composition is kept separate from both established
 * fixtures above: descriptor -> nullable fragment pointer -> scalar nullable
 * opaque handle + string + pairs -> target element -> nullable blend pointer
 * -> blend aggregate -> two embedded component aggregates. */

typedef struct SGPUProbeNestedBlendComponent {
    uint32_t operation;
    uint32_t srcFactor;
    uint32_t dstFactor;
} SGPUProbeNestedBlendComponent;

typedef struct SGPUProbeNestedBlendState {
    SGPUProbeNestedBlendComponent color;
    SGPUProbeNestedBlendComponent alpha;
} SGPUProbeNestedBlendState;

typedef struct SGPUProbeNestedColorTargetState {
    uint32_t format;
    const SGPUProbeNestedBlendState * _Nullable blend;
    uint32_t writeMask;
} SGPUProbeNestedColorTargetState;

typedef struct SGPUProbeNestedFragmentState {
    SubDevice _Nullable module;
    SGPUStringView entryPoint;
    size_t constantsCount;
    const SGPUProbeConstantEntry *constants;
    size_t targetsCount;
    const SGPUProbeNestedColorTargetState *targets;
} SGPUProbeNestedFragmentState;

typedef struct SGPUProbeNestedRenderPipelineDescriptor {
    SGPUStringView label;
    const SGPUProbeNestedFragmentState * _Nullable fragment;
} SGPUProbeNestedRenderPipelineDescriptor;

/* Selector-based evidence covers every aggregate and field in the chain.
 * A null fragment returns 10000 + selector behind the pointer; a missing
 * target returns 8000 + selector; a null blend returns 6000 + selector for
 * each nested component-field selector. */
uint64_t subProbeFullRenderPipelineWithNestedBlendCheck(
    const SGPUProbeNestedRenderPipelineDescriptor *descriptor,
    uint32_t selector);

/* ==== OBS-3 unmarked reach-through pointer (§44.6) ==================
 *
 * The downstream spelling differs from the established fixtures above in
 * exactly one place: the count-less struct pointer inside each target is
 * plain, with no `_Nullable` annotation. Its element layout is the measured
 * downstream layout: a four-byte C enum, the alignment hole before a pointer
 * at +8, and a uint64_t typedef at +16, for 24 bytes total. The path remains
 * descriptor -> nullable fragment pointer -> two adjacent count/pointer
 * pairs -> target element -> unmarked blend pointer. */

typedef enum SGPUProbeUnmarkedTextureFormat {
    SGPU_PROBE_UNMARKED_TEXTURE_FORMAT_RGBA8 = 101,
    SGPU_PROBE_UNMARKED_TEXTURE_FORMAT_BGRA8 = 202
} SGPUProbeUnmarkedTextureFormat;

typedef uint64_t SGPUProbeUnmarkedColorWriteMask;

typedef struct SGPUProbeUnmarkedBlendState {
    uint32_t colorOperation;
    uint32_t alphaOperation;
} SGPUProbeUnmarkedBlendState;

typedef struct SGPUProbeUnmarkedColorTargetState {
    SGPUProbeUnmarkedTextureFormat format;
    const SGPUProbeUnmarkedBlendState *blend;
    SGPUProbeUnmarkedColorWriteMask writeMask;
} SGPUProbeUnmarkedColorTargetState;

typedef struct SGPUProbeUnmarkedFragmentState {
    SubDevice _Nullable module;
    SGPUStringView entryPoint;
    size_t constantsCount;
    const SGPUProbeConstantEntry *constants;
    size_t targetsCount;
    const SGPUProbeUnmarkedColorTargetState *targets;
} SGPUProbeUnmarkedFragmentState;

typedef struct SGPUProbeUnmarkedRenderPipelineDescriptor {
    SGPUStringView label;
    const SGPUProbeUnmarkedFragmentState * _Nullable fragment;
} SGPUProbeUnmarkedRenderPipelineDescriptor;

/* Selector evidence covers fragment presence, both adjacent pairs, both
 * element kinds in one target array, and every field behind the unmarked
 * pointer. A null fragment returns 11000 + selector behind the pointer; a
 * missing pair element returns 8000 + selector; a null blend returns 6000 +
 * selector for its member selectors. */
uint64_t subProbeFullRenderPipelineWithUnmarkedBlendCheck(
    const SGPUProbeUnmarkedRenderPipelineDescriptor *descriptor,
    uint32_t selector);

/* ==== OBS-3 two simultaneously-present pointer members (§44.7) =====
 *
 * The breadth shape deliberately adds new types rather than modifying any
 * established fixture. The outer descriptor has two independent count-less
 * struct-pointer members. Each target combines an embedded aggregate with a
 * collapsed count/pointer pair, and the two pointers straddle a by-value
 * aggregate whose two fields model the downstream primitive-state axis. */

typedef struct SGPUProbeBreadthNestedState {
    uint32_t first;
    uint32_t second;
} SGPUProbeBreadthNestedState;

typedef struct SGPUProbeBreadthDepthStencilState {
    SGPUProbeBreadthNestedState limits;
    size_t biasesCount;
    const uint32_t *biases;
} SGPUProbeBreadthDepthStencilState;

typedef struct SGPUProbeBreadthFragmentState {
    SGPUProbeBreadthNestedState stage;
    size_t constantsCount;
    const uint32_t *constants;
} SGPUProbeBreadthFragmentState;

typedef struct SGPUProbeBreadthPrimitiveState {
    uint32_t topology;
    uint32_t stripIndexFormat;
} SGPUProbeBreadthPrimitiveState;

typedef struct SGPUProbeBreadthRenderPipelineDescriptor {
    SGPUStringView label;
    const SGPUProbeBreadthDepthStencilState * _Nullable depthStencil;
    SGPUProbeBreadthPrimitiveState primitive;
    const SGPUProbeBreadthFragmentState * _Nullable fragment;
} SGPUProbeBreadthRenderPipelineDescriptor;

/* Selector evidence covers both pointer-presence bits, both fields of the
 * by-value member, and every nested/array field behind each pointer. An
 * absent depthStencil returns 12000 + selector for selectors 6..10; an
 * absent fragment returns 13000 + selector for selectors 11..15. */
uint64_t subProbeBreadthRenderPipelineCheck(
    const SGPUProbeBreadthRenderPipelineDescriptor *descriptor,
    uint32_t selector);

/* ==== OBS-3 wide render-pipeline descriptor (§44.8) =================
 *
 * This fixture composes the downstream profile in one descriptor without
 * changing any established type above. The top level carries a string, a
 * nullable handle, a nested by-value vertex state whose array elements own
 * array pairs, two further by-value states, and two simultaneously-present
 * count-less struct pointers. Both pointer targets hold array pairs whose
 * elements contain another count-less pointer to a pair-bearing payload. */

typedef struct SGPUProbeWidePairEntry {
    SGPUStringView key;
    size_t valuesCount;
    const uint32_t *values;
} SGPUProbeWidePairEntry;

typedef struct SGPUProbeWideVertexState {
    SGPUStringView entryPoint;
    size_t buffersCount;
    const SGPUProbeWidePairEntry *buffers;
} SGPUProbeWideVertexState;

typedef struct SGPUProbeWidePrimitiveState {
    uint32_t topology;
    uint32_t stripIndexFormat;
} SGPUProbeWidePrimitiveState;

typedef struct SGPUProbeWideMultisampleState {
    uint32_t count;
    uint32_t mask;
    uint32_t alphaToCoverage;
} SGPUProbeWideMultisampleState;

typedef struct SGPUProbeWidePayload {
    SGPUStringView label;
    size_t valuesCount;
    const uint32_t *values;
} SGPUProbeWidePayload;

typedef struct SGPUProbeWidePointerElement {
    uint32_t kind;
    const SGPUProbeWidePayload *payload;
} SGPUProbeWidePointerElement;

typedef struct SGPUProbeWideDepthStencilState {
    size_t constantsCount;
    const SGPUProbeWidePairEntry *constants;
    size_t elementsCount;
    const SGPUProbeWidePointerElement *elements;
} SGPUProbeWideDepthStencilState;

typedef struct SGPUProbeWideFragmentState {
    SubDevice _Nullable module;
    SGPUStringView entryPoint;
    size_t constantsCount;
    const SGPUProbeWidePairEntry *constants;
    size_t elementsCount;
    const SGPUProbeWidePointerElement *elements;
} SGPUProbeWideFragmentState;

typedef struct SGPUProbeWideRenderPipelineDescriptor {
    SGPUStringView label;
    SubDevice _Nullable layout;
    SGPUProbeWideVertexState vertex;
    SGPUProbeWidePrimitiveState primitive;
    const SGPUProbeWideDepthStencilState *depthStencil;
    SGPUProbeWideMultisampleState multisample;
    const SGPUProbeWideFragmentState *fragment;
} SGPUProbeWideRenderPipelineDescriptor;

/* Selectors 0..77 provide deterministic evidence for every outer field,
 * every pair, both elements of each pair, and every pointer-reachable level. */
uint64_t subProbeWideRenderPipelineCheck(
    const SGPUProbeWideRenderPipelineDescriptor *descriptor,
    uint32_t selector);

/* ==== R11 handle pairs at parameter position (compiler.md §34) ========
 *
 * Queue-submit shape: a leading opaque handle followed by the adjacent
 * count-first const handle pair. The mirror must expose `queue`, one
 * `commands: SubDevice[]`, and `selector`, with no count or nullable-value
 * pointer parameter. */

/* Selector 0 reports the collapsed pair count. Selector 1+i reports zero
 * when command i is pointer-identical to `queue`; otherwise it reports the
 * one-based first occurrence of that command in the submitted array. */
uint64_t subProbeQueueSubmitCheck(
    SubDevice queue,
    size_t commandsCount,
    const SubDevice *commands,
    uint32_t selector);

/* ==== R12 nullable handles at parameter position (compiler.md §35) ===
 *
 * Set-bind-group shape: a leading non-null encoder handle followed by a
 * nullable bind-group handle. The result identifies NULL as 0, the leading
 * encoder handle as 1, and a distinct live handle as 2. */
uint32_t subProbeSetBindGroupCheck(
    SubDevice encoder,
    SubDevice _Nullable group);

/* ==== OBS-4 by-value register-image packing (compiler.md §47) ========
 *
 * These records isolate the AAPCS64 argument classes: small non-HFA
 * composites whose fields must be packed at their C offsets into one or
 * two general-register eightbytes, homogeneous float aggregates that stay
 * component-wise in float registers, and a composite larger than 16 bytes
 * that is passed by reference to a caller copy. Each callee copies every
 * field it received into the caller-provided report record. */

typedef struct SubByValueI32One {
    int32_t a;
} SubByValueI32One;

typedef struct SubByValueI32Pair {
    int32_t x;
    int32_t y;
} SubByValueI32Pair;

typedef struct SubByValueI32Triple {
    int32_t a;
    int32_t b;
    int32_t c;
} SubByValueI32Triple;

typedef struct SubByValueI16I16I32 {
    int16_t a;
    int16_t b;
    int32_t c;
} SubByValueI16I16I32;

typedef struct SubByValueU8Four {
    uint8_t a;
    uint8_t b;
    uint8_t c;
    uint8_t d;
} SubByValueU8Four;

typedef struct SubByValueI64Pair {
    int64_t a;
    int64_t b;
} SubByValueI64Pair;

typedef struct SubByValueF32Hfa2 {
    float a;
    float b;
} SubByValueF32Hfa2;

typedef struct SubByValueF32Hfa4 {
    float a;
    float b;
    float c;
    float d;
} SubByValueF32Hfa4;

typedef struct SubByValueI32F32 {
    int32_t a;
    float b;
} SubByValueI32F32;

typedef struct SubByValueI32I64 {
    int32_t a;
    int64_t b;
} SubByValueI32I64;

typedef struct SubByValueI64Triple {
    int64_t a;
    int64_t b;
    int64_t c;
} SubByValueI64Triple;

void subByValueI32OneReport(
    SubByValueI32One *report,
    SubByValueI32One value);
void subByValueI32PairReport(
    SubByValueI32Pair *report,
    SubByValueI32Pair value);
void subByValueI32TripleReport(
    SubByValueI32Triple *report,
    SubByValueI32Triple value);
void subByValueI16I16I32Report(
    SubByValueI16I16I32 *report,
    SubByValueI16I16I32 value);
void subByValueU8FourReport(
    SubByValueU8Four *report,
    SubByValueU8Four value);
void subByValueI64PairReport(
    SubByValueI64Pair *report,
    SubByValueI64Pair value);
void subByValueF32Hfa2Report(
    SubByValueF32Hfa2 *report,
    SubByValueF32Hfa2 value);
void subByValueF32Hfa4Report(
    SubByValueF32Hfa4 *report,
    SubByValueF32Hfa4 value);
void subByValueI32F32Report(
    SubByValueI32F32 *report,
    SubByValueI32F32 value);
void subByValueI32I64Report(
    SubByValueI32I64 *report,
    SubByValueI32I64 value);
void subByValueI64TripleReport(
    SubByValueI64Triple *report,
    SubByValueI64Triple value);

/* ==== R21 host-owned state (compiler.md §49) ========================
 *
 * The host creates and destroys this opaque object. Script code can only
 * borrow the current object and advance its deterministic counter; it has
 * no ownership-transfer operation. The AOT fixture's pre-entry/post-run
 * adapters call the explicit create/destroy pair around the script run. */

typedef struct SubHostOwnedState_T *SubHostOwnedState;

#if defined(SUBSCRIPT_INTEROP_HOST)
SubHostOwnedState subHostOwnedStateCreate(void);
void subHostOwnedStateDestroy(SubHostOwnedState state);
#endif
SubHostOwnedState subHostOwnedStateBorrow(void);
int32_t subHostOwnedStateAdvance(SubHostOwnedState state);

/* ==== §111 a callback registration with an explicit end =============
 *
 * SubRequestInfo has the field shape of SubCallbackInfo and is a
 * distinct C type, so the binder selects this one aggregate for the
 * explicit callback lifetime and leaves SubCallbackInfo unchanged
 * (compiler.md §111 rule 1).
 *
 * The functions below are the host adapter of §111.2. The adapter reads
 * the Context of the registration at the crossing, stores it with its
 * own record, and ends each registration one time at the point where it
 * knows that no later call can occur. A start that completes inside the
 * call uses the same release path as one that completes at a pump.
 *
 * A device holds a small fixed table of pending one-shots and one
 * subscription. A callback can therefore start the next request while
 * its own call runs. A crossing that meets a full table, or a second
 * subscription, is refused: the adapter ends the registration it
 * received at once and answers -1. A null device answers 0. */

typedef struct SubRequestInfo {
    SubLogCallback callback;
    void *userdata;
    void *userparam;
} SubRequestInfo;

/* One-shot start. A non-zero `immediate` completes the request inside
 * this call; 0 queues the completion for the next subRequestPump. Each
 * path fires the callback one time and then ends the registration one
 * time. The message length is `payload`, so the callback observes the
 * request it belongs to. A callback can call this to start the next
 * request; the new request fires at the next pump. Returns the request
 * number, counting from 1 for each device, and -1 when the table of
 * pending one-shots is full. */
int32_t subRequestStart(
    SubDevice device,
    uint32_t payload,
    int32_t immediate,
    SubRequestInfo info);

/* Subscription. subRequestNotify queues one notification and
 * subRequestPump fires what is queued. subRequestUnsubscribe requests
 * the removal and ends nothing: a notification that is already queued
 * still fires, and the registration ends when the pump drains the
 * queue. Returns the subscription number, counting from 1 for each
 * device, and -1 when a subscription is already live. */
int32_t subRequestSubscribe(SubDevice device, SubRequestInfo info);
void subRequestNotify(SubDevice device, uint32_t payload);
void subRequestUnsubscribe(SubDevice device);

/* Driver: fires what is queued when the drain starts, in order, and ends
 * every registration whose work is complete. Work that a callback adds
 * during the drain waits for the next pump: a one-shot that a callback
 * starts, and a notification that a callback queues, both stay pending
 * and the drain overwrites neither. */
void subRequestPump(SubDevice device);

/* Ends the one-shot registration of the innermost call that runs now. A
 * script callback calls it to release from inside its own callback,
 * which §111.2 states is legal: the userdata stays rooted until the last
 * active call returns. It does nothing when no one-shot call runs. */
void subRequestReleaseActive(SubDevice device);

/* The number of registrations this device ended. The adapter counts one
 * for each release the runtime answered with 1, so the count is the
 * observable of §111 rule 5. */
int32_t subRequestReleaseCount(SubDevice device);

/* Records the Context live bytes the device reads through the Context
 * of its last registration. subRequestLiveBytesFellBy compares against it. */
void subRequestMarkLiveBytes(SubDevice device);

/* Answers 1 when the Context live bytes are `atLeast` bytes or more
 * under the value subRequestMarkLiveBytes recorded, and 0 otherwise. The
 * comparison is stable on every target, where the byte counts are not.
 * Answers 0 when no mark was recorded. */
int32_t subRequestLiveBytesFellBy(SubDevice device, uint32_t atLeast);

/* A deliberate violation of the host guarantee (§111 rule 14, the
 * certain case). A script callback calls this while its own call runs:
 * the adapter ends the innermost registration and fires it one more time.
 * The active call keeps the closed record, so the second fire finds it
 * and traps. Nothing else in this fixture calls it. */
void subRequestReleaseAndRefire(SubDevice device);

/* ---- §187: struct fields with no read lowering ----
 * These structs hold a member that has a script-to-C lowering and no
 * C-to-script lowering. The script can pass them to C. A struct that C
 * writes and the script reads must not hold one, so no function here
 * returns them. The reject corpus declares such results in a second
 * mirror (compiler.md §48, §187 rule 3). */
typedef struct SubDescReadLay {
    int32_t tag;
    size_t itemsCount;
    const uint32_t *items;
} SubDescReadLay;

typedef struct SubDescReadOuter {
    int32_t kind;
    SubDescReadLay inner;
} SubDescReadOuter;

typedef struct SubDescReadHolder {
    int32_t kind;
    const SubDescReadLay *inner;
} SubDescReadHolder;

typedef struct SubDescReadStr {
    SubStringView label;
    int32_t n;
} SubDescReadStr;

typedef struct SubDescReadStrHolder {
    int32_t kind;
    const SubDescReadStr *inner;
} SubDescReadStrHolder;

/* C can write through `inner`: the pointer is not `const`. The mirror
 * records that fact for a mirror that names this struct as external
 * (compiler.md §187 rule 3). The target holds a string view, which has
 * no read lowering behind a pointer (§187 rule 2); a pair has a read
 * lowering at every reach (§187 rule 11). */
typedef struct SubDescReadMutHolder {
    int32_t kind;
    SubDescReadStr *inner;
} SubDescReadMutHolder;

/* Answers `tag` plus the sum of the items. */
int32_t subDescReadLayTotal(SubDescReadLay lay);

/* Answers `n` plus the label length. */
int32_t subDescReadStrTotal(const SubDescReadStr *value);

/* compiler.md §323: read borrowed storage across a synchronous callback. */
int32_t subBorrowArray(SubSliceI32 values, SubCallbackInfo info);
int32_t subBorrowString(SubStringView value, SubCallbackInfo info);
int32_t subBorrowMember(SubDrawList value, SubCallbackInfo info);
int32_t subBorrowPointer(const SubByValueI32One *value, SubCallbackInfo info);
int32_t subBorrowMemberPointer(const SubDrawList *value, SubCallbackInfo info);
int32_t subBorrowMemberString(const SubDescReadStr *value, SubCallbackInfo info);
typedef struct SubBorrowDrawLists {
    uint32_t tag;
    size_t valuesCount;
    const SubDrawList *values;
} SubBorrowDrawLists;
int32_t subBorrowScratchArray(SubBorrowDrawLists value, SubCallbackInfo info);

/* compiler.md §324: C array parameters share the caller's storage. */
void subFixedInts(int32_t values[4]);
int32_t subFixedReadInts(const int32_t values[4]);
void subFixedBytes(SubByValueI32One values[2]);
void subFixedLays(SubDescReadLay values[2]);
void subFixedHandles(SubDevice values[2]);
void subFixedStrings(SubDescReadStr values[2]);
int32_t subFixedSum(int32_t values[4]);
int32_t subFixedReadLays(const SubDescReadLay values[2]);
void subFixedTwoLays(SubDescReadLay first[2], SubDescReadLay second[2]);
void subFixedLayPointer(SubDescReadLay first[2], SubDescReadLay *second);

/* compiler.md §325: receive replaced pairs and diagnose replaced pointers. */
typedef struct Sub325List { int32_t tag; size_t itemsCount; int32_t *items; } Sub325List;
typedef struct Sub325First { int32_t tag; const int32_t *items; size_t itemsCount; } Sub325First;
typedef struct Sub325Holder { Sub325List *list; } Sub325Holder;
typedef struct Sub325Leaf { int32_t value; } Sub325Leaf;
typedef struct Sub325Link { int32_t tag; const Sub325Leaf *leaf; } Sub325Link;
typedef struct Sub325Scratch { size_t itemsCount; const int32_t *items; Sub325Leaf *leaf; } Sub325Scratch;
typedef struct Sub325Text { SubStringView label; int32_t value; } Sub325Text;
typedef struct Sub325Texts { int32_t tag; size_t itemsCount; const Sub325Text *items; } Sub325Texts;
typedef struct Sub325Links { int32_t tag; size_t itemsCount; const Sub325Link *items; } Sub325Links;
void sub325Replace(Sub325List *out);
void sub325First(Sub325First *out);
void sub325Indirect(Sub325Holder *out);
void sub325Texts(Sub325Texts *out);
void sub325Write(Sub325List *out);
void sub325Empty(Sub325List *out);
void sub325Null(Sub325Scratch *out);
void sub325Pointer(Sub325Scratch *out);
void sub325Bytes(Sub325Link *out);
void sub325Userdata(SubCallbackInfo *out);
void sub325Callback(SubCallbackInfo *out);
void sub325BadPair(Sub325List *out);
void sub325Received(Sub325Links *out);
void sub325ReceivedNull(Sub325Links *out);
int32_t sub325Read(const Sub325List *out);
void sub325Unchanged(Sub325List *out);
typedef struct Sub325Descriptor { const int32_t *items; size_t count; } Sub325Descriptor;
typedef struct Sub325TextLink { SubStringView label; const Sub325Leaf *leaf; } Sub325TextLink;
typedef struct Sub325TextLinks { int32_t tag; size_t itemsCount; const Sub325TextLink *items; } Sub325TextLinks;
typedef struct Sub325Embedded { SubStringView label; Sub325Link inner; } Sub325Embedded;
typedef struct Sub325LinkExtension { Sub325Link header; int32_t value; } Sub325LinkExtension;
typedef struct Sub325Graph { Sub325Link *link; } Sub325Graph;
void sub325Descriptor(Sub325Descriptor *out);
void sub325ReceivedScratch(Sub325TextLinks *out);
void sub325ReceivedScratchNull(Sub325TextLinks *out);
void sub325Embedded(Sub325Embedded *out);
void sub325Graph(const Sub325Graph *out);
typedef struct Sub325MutableLinks { size_t itemsCount; Sub325Link *items; } Sub325MutableLinks;
typedef struct Sub325Nested { size_t groupsCount; const Sub325MutableLinks *groups; } Sub325Nested;
void sub325Nested(const Sub325Nested *out);
void sub325NestedReceive(Sub325Nested *out);

void sub325WatchEight(Sub325MutableLinks *out, int32_t replace);
typedef struct Sub325Recursive { int32_t value; struct Sub325Recursive *next; void *userdata; } Sub325Recursive;
typedef struct Sub325RecursiveExtension { Sub325Recursive header; int32_t extra; } Sub325RecursiveExtension;
void sub325Recursive(Sub325Recursive *out, int32_t replace);

typedef struct Sub325WatchGroup { SubStringView label; size_t itemsCount; Sub325Link *items; } Sub325WatchGroup;
typedef struct Sub325WatchGroups { int32_t tag; size_t groupsCount; const Sub325WatchGroup *groups; } Sub325WatchGroups;
void sub325WatchNested(const Sub325WatchGroups *out, int32_t replace);

void sub325Shrink(Sub325Links *out);
void sub325ShrinkMutable(Sub325MutableLinks *out, int32_t mode);
void sub325ShrinkScratch(Sub325TextLinks *out);
typedef struct Sub325Callbacks { int32_t tag; size_t itemsCount; const SubCallbackInfo *items; } Sub325Callbacks;
void sub325ShrinkCallbacks(Sub325Callbacks *out);
void sub325ShrinkGroups(Sub325WatchGroups *out);

typedef struct Sub325Reentrant { size_t itemsCount; const Sub325Link *items; SubCallbackInfo info; } Sub325Reentrant;
typedef struct Sub325ReentrantHolder { Sub325Reentrant *out; } Sub325ReentrantHolder;
void sub325ShrinkReentrant(Sub325Reentrant *out);
void sub325ShrinkIndirect(Sub325ReentrantHolder *holder);

typedef struct Sub325ReentrantGroups { size_t groupsCount; const Sub325WatchGroup *groups; SubCallbackInfo info; } Sub325ReentrantGroups;
void sub325ShrinkReentrantGroups(Sub325ReentrantGroups *out);

/* compiler.md §326: fixed struct arrays inside scratch structs. */
typedef struct Sub326Pairs { int32_t k; SubDescReadLay qs[2]; } Sub326Pairs;
typedef struct Sub326Strings { int32_t k; SubDescReadStr ss[2]; } Sub326Strings;
typedef struct Sub326Bytes { int32_t k; SubByValueI32One ps[2]; SubStringView name; } Sub326Bytes;
void sub326Pairs(Sub326Pairs *out);
int32_t sub326Read(const Sub326Pairs *out);
void sub326Strings(Sub326Strings *out);
void sub326Bytes(Sub326Bytes *out);

typedef struct Sub326Nested { Sub326Pairs groups[2]; } Sub326Nested;
typedef struct Sub326Links { Sub325Link links[2]; SubStringView name; } Sub326Links;
void sub326Nested(Sub326Nested *out, int32_t bad);
void sub326Links(Sub326Links *out);

typedef struct Sub326Point { int32_t x; int32_t y; } Sub326Point;
typedef struct Sub326ByteCompare { Sub326Point ps[2]; SubStringView name; } Sub326ByteCompare;
void sub326ByteCompare(Sub326ByteCompare *out, SubCallbackInfo info);

/* compiler.md §327 rule 1: C bytes decode at each string entry. */
void sub327Fill(SubDescReadStr *out, int32_t sequence);
void sub327Callback(SubCallbackInfo info, int32_t sequence);
void sub327Registration(SubRequestInfo info, int32_t sequence);
void sub327Receive(Sub325Texts *out, int32_t sequence);
void sub327Keep(SubDescReadStr *out);

/* compiler.md §328 rule 2: host callback identity includes its userdata. */
int32_t sub328SameCallbacks(SubCallbackInfo first, SubCallbackInfo second);

/* compiler.md §364: each integer constant has the type of its C
 * declaration in the mirror (a515). A member of a scalar alias is
 * `declare const NAME: Alias & V;`, and a constant of a plain sized
 * integer type is `declare const NAME: T & V;`. No function reads them. */
typedef uint32_t SubTypedMask;
static const SubTypedMask SUB_TYPED_MASK_A = 0x1;
static const SubTypedMask SUB_TYPED_MASK_B = 0x2;
static const SubTypedMask SUB_TYPED_MASK_C = 0x10;
typedef int32_t SubTypedLevel;
static const SubTypedLevel SUB_TYPED_LEVEL_LOW = -3;
static const uint32_t SUB_TYPED_LIMIT = 5;
static const int32_t SUB_TYPED_OFFSET = -40;
static const uint8_t SUB_TYPED_BYTE = 200;
static const uint64_t SUB_TYPED_ALL = ~(uint64_t)0;

/* compiler.md §365: `bind` emits each object-like macro whose expression
 * `(NAME)` is an integer constant as `declare const NAME: T & V;` (a516).
 * clang gives the C type and the value, and `T` is the type of that C type
 * in a function signature: `int` is `i32`, and `unsigned int` is `u32`.
 * The include guard of this header has no replacement and is not in the
 * mirror. No function reads them. */
#define SUB_MACRO_COUNT 6
#define SUB_MACRO_BIT (1u << 4)
#define SUB_MACRO_NEG -12

/* compiler.md §368: a `float` or a `double` constant, and a macro whose
 * expression is a floating constant, are `declare const NAME: T & V;`
 * with `f32` or `f64` (a520). `V` is the shortest decimal text that reads
 * back to the same value of the type, so `0.1f` is `0.1`. No function
 * reads them. */
static const float SUB_FLOAT_SCALE = 0.1f;
static const double SUB_FLOAT_TOLERANCE = -0.001;
#define SUB_MACRO_PI 3.14159265358979323846

#endif /* SUBSCRIPT_INTEROP_H */
