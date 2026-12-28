//! Typed intrinsic operations use the standard library contracts and opaque runtime symbols.
#[cfg(doc)]
use super::{ArrElemKind, ExprKind};

/// Both tiers lower `Math` intrinsic calls (stdlib.md §1) to opaque
/// runtime symbols. These calls never use the foreign-call path or emit
/// direct libm calls (stdlib.md §0.2). The checker folds each constant
/// member read to an [`ExprKind::Float`] literal at check time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MathFn {
    /// `Math.abs(x)`.
    Abs,
    /// `Math.acos(x)`.
    Acos,
    /// `Math.acosh(x)`.
    Acosh,
    /// `Math.asin(x)`.
    Asin,
    /// `Math.asinh(x)`.
    Asinh,
    /// `Math.atan(x)`.
    Atan,
    /// `Math.atanh(x)`.
    Atanh,
    /// `Math.cbrt(x)`.
    Cbrt,
    /// `Math.ceil(x)`.
    Ceil,
    /// `Math.cos(x)`.
    Cos,
    /// `Math.cosh(x)`.
    Cosh,
    /// `Math.exp(x)`.
    Exp,
    /// `Math.expm1(x)`.
    Expm1,
    /// `Math.floor(x)`.
    Floor,
    /// `Math.log(x)`.
    Log,
    /// `Math.log1p(x)`.
    Log1p,
    /// `Math.log10(x)`.
    Log10,
    /// `Math.log2(x)`.
    Log2,
    /// `Math.round(x)` (ECMA half-toward-+∞).
    Round,
    /// `Math.sign(x)` (±0/±1/NaN).
    Sign,
    /// `Math.sin(x)`.
    Sin,
    /// `Math.sinh(x)`.
    Sinh,
    /// `Math.sqrt(x)`.
    Sqrt,
    /// `Math.tan(x)`.
    Tan,
    /// `Math.tanh(x)`.
    Tanh,
    /// `Math.trunc(x)`.
    Trunc,
    /// `Math.atan2(y, x)`.
    Atan2,
    /// `Math.hypot(a, b)` (exactly two arguments, Q19).
    Hypot,
    /// `Math.pow(base, exp)`.
    Pow,
    /// `Math.max(a, b)` (exactly two arguments, Q19).
    Max,
    /// `Math.min(a, b)` (exactly two arguments, Q19).
    Min,
    /// `Math.random()` (stdlib.md §2: Context-seeded deterministic).
    Random,
    /// `Math.clz32(x)` with a `u32` argument and `i32` result.
    Clz32,
    /// `Math.imul(a, b)` with `i32` arguments and wrapping `i32` result.
    Imul,
    /// `Math.fround(x)` with an `f64` argument and `f32`-rounded `f64`
    /// result.
    Fround,
    /// `Math.f32ToBits(value)` with an `f64` argument and `u32` result.
    F32ToBits,
    /// `Math.f32FromBits(bits)` with a `u32` argument and `f64` result.
    F32FromBits,
}

/// `Number` and parsing intrinsics (stdlib.md §11, Q25/Q26).
/// Constants fold to [`ExprKind::Float`] at check time; every operation
/// represented here calls one opaque `subscript_rt_num_*` runtime symbol on
/// both execution tiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NumFn {
    /// `Number.isNaN(value)`.
    IsNaN,
    /// `Number.isFinite(value)`.
    IsFinite,
    /// `Number.isInteger(value)`.
    IsInteger,
    /// `Number.isSafeInteger(value)`.
    IsSafeInteger,
    /// Global `parseInt(s, radix)`; the radix is required.
    ParseInt,
    /// Global `parseFloat(s)`.
    ParseFloat,
    /// `value.toFixed(digits)` after an `f32` receiver is widened
    /// exactly to `f64` by the checker.
    ToFixed,
    /// `f32_value.toString(radix)`; kept at `f32` so radix 10 is
    /// exactly the Q14 `f32` form.
    ToStringF32,
    /// `f64_value.toString(radix)`.
    ToStringF64,
    /// `value.toExponential(digits?)`; omission is normalized to a
    /// `-1` digit sentinel by the checker.
    ToExponential,
    /// `value.toPrecision(digits)`.
    ToPrecision,
}

/// Internal operations used by the checker-generated, monomorphized
/// `JSON.stringify<T>` serializers and `JSON.parse<T>` deserializers
/// (stdlib.md §13, Q28). These are not independently callable source
/// members: the checker expands one accepted call into ordinary typed
/// helper functions whose only special leaves are these opaque runtime
/// calls. Both execution tiers therefore lower the same finite HIR graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum JsonFn {
    /// Starts an output builder with no cycle-tracking state.
    Begin,
    /// Starts an output builder and its active-reference set.
    BeginTracked,
    /// Completes a builder and returns the immutable string.
    Finish,
    /// Appends an already-JSON-shaped string's bytes.
    Raw,
    /// Appends one language string with JSON quoting and escaping.
    Str,
    /// Appends a signed 32-bit integer.
    I32,
    /// Appends an unsigned 32-bit integer.
    U32,
    /// Appends a signed 64-bit integer.
    I64,
    /// Appends an unsigned 64-bit integer.
    U64,
    /// Appends a finite `f32`, trapping on NaN or infinity.
    F32,
    /// Appends a finite `f64`, trapping on NaN or infinity.
    F64,
    /// Appends a boolean.
    Bool,
    /// Appends a Date as a quoted ISO string.
    Date,
    /// Appends JSON `null`.
    Null,
    /// Inserts a reference in the active-path set; false means a cycle
    /// was found and a trap was recorded.
    Visit,
    /// Removes a reference from the active-path set.
    Leave,
    /// Parses complete text into a transient syntax tree; zero means
    /// malformed input, and the runtime records the failure.
    ParseBegin,
    /// Removes a transient parsed syntax tree.
    ParseEnd,
    /// Returns the root node handle.
    ParseRoot,
    /// Tests a node's JSON kind tag.
    ParseIsKind,
    /// Tests whether a number fits one exact sized numeric target.
    ParseNumberFits,
    /// Reads a validated number as `f64`.
    ParseNumber,
    /// Reads a validated sized integer exactly from its JSON token text.
    ParseInteger,
    /// Reads a validated boolean.
    ParseBool,
    /// Allocates a language string from a validated string node.
    ParseString,
    /// Compares a parsed string with constant member text (§432).
    ParseStringEquals,
    /// Stores or reads a validated alias discriminant (§432).
    ParseAliasValue,
    /// Returns a validated array node's length.
    ParseArrayLen,
    /// Returns an array element node.
    ParseArrayGet,
    /// Returns the last occurrence of an object field, or zero if absent.
    ParseObjectGet,
    /// Allocates the `SyntaxError` message of the failed `ParseBegin`
    /// (`compiler.md` §115.7 rules 3 and 4).
    ParseFailure,
    /// Records the leaf mismatch and its declared type.
    ParseRecord,
    /// Adds a field segment to the mismatch path.
    ParseField,
    /// Adds an index segment to the mismatch path.
    ParseIndex,
    /// Relabels a mismatch at the nullable validator node.
    ParseRelabel,
    /// Allocates the complete mismatch message before document release.
    ParseMismatch,
}

/// `Date` intrinsic operations (stdlib.md §3): the accepted
/// UTC-deterministic subset, lowered by both tiers to the opaque
/// `subscript_rt_date_*` runtime symbols. A `Date` value is `i64` epoch
/// milliseconds in generated code ([`crate::types::Type::Date`] erases
/// to `i64`); `getTime()` has no variant here — it is the identity on
/// the representation and folds to the receiver at check time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DateFn {
    /// `new Date(ms)` → `subscript_rt_date_new` (TimeClip range check; out of
    /// range traps, Q20 — no Invalid-Date value).
    New,
    /// `Date.UTC(y, m0, d, h, min, s, ms)` → `subscript_rt_date_utc`. The
    /// checker normalizes missing trailing arguments to their defaults
    /// (day 1, time components 0), so the call is always 7-argument.
    Utc,
    /// `Date.now()` → `subscript_rt_date_now` (the Context clock; pinnable
    /// via `subscript_rt_ctx_set_now`).
    Now,
    /// `getUTCFullYear()` → `subscript_rt_date_get` field 0.
    GetUtcFullYear,
    /// `getUTCMonth()` (0-based) → `subscript_rt_date_get` field 1.
    GetUtcMonth,
    /// `getUTCDate()` → `subscript_rt_date_get` field 2.
    GetUtcDate,
    /// `getUTCDay()` (0 = Sunday) → `subscript_rt_date_get` field 3.
    GetUtcDay,
    /// `getUTCHours()` → `subscript_rt_date_get` field 4.
    GetUtcHours,
    /// `getUTCMinutes()` → `subscript_rt_date_get` field 5.
    GetUtcMinutes,
    /// `getUTCSeconds()` → `subscript_rt_date_get` field 6.
    GetUtcSeconds,
    /// `getUTCMilliseconds()` → `subscript_rt_date_get` field 7.
    GetUtcMilliseconds,
    /// `toISOString()` → `subscript_rt_date_to_iso` (years 0000–9999, else a
    /// trap, Q20).
    ToIso,
    /// `toUTCString()` formats every TimeClip year as UTC text (stdlib.md §3.1).
    ToUtcString,
}

/// `String` intrinsic methods (stdlib.md §8): the accepted Q21/Q27 subset,
/// lowered by both tiers to opaque `subscript_rt_str_*` runtime symbols. Every
/// index, length, and code unit is a **byte** measure (Q21); case
/// mapping uses Unicode Default Case Conversion and trimming uses ECMA
/// whitespace; range and argument errors trap. The receiver is always
/// the call's first argument. The checker normalizes the optional
/// arguments (positions → their ECMA defaults, `pad` → `" "`) at check
/// time, so every runtime symbol has a fixed arity (the Date.UTC
/// technique, §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StrFn {
    /// `slice(start, end)` — JS negative/clamp rules over UTF-8 byte
    /// offsets; off-boundary indices trap.
    Slice,
    /// `indexOf(needle, from)` — byte index or −1; `from` clamped to
    /// `[0, length]`; an empty needle returns the clamped `from`.
    IndexOf,
    /// `lastIndexOf(needle)` — last byte index or −1; an empty needle
    /// returns the length.
    LastIndexOf,
    /// `includes(needle, from)`.
    Includes,
    /// `startsWith(needle, position)` with a byte position.
    StartsWith,
    /// `endsWith(needle, endPosition)` with a byte position.
    EndsWith,
    /// `charCodeAt(i)` — the byte value 0–255; out of range traps.
    CharCodeAt,
    /// `split(sep)` — `string[]`; an empty separator splits UTF-8 code points.
    Split,
    /// `trim()` — ECMA WhiteSpace + LineTerminator code points.
    Trim,
    /// `trimStart()`.
    TrimStart,
    /// `trimEnd()`.
    TrimEnd,
    /// `repeat(n)` — `n < 0` traps; `repeat(0)` is `""`.
    Repeat,
    /// `padStart(len, pad)` — an empty `pad` returns unchanged bytes.
    PadStart,
    /// `padEnd(len, pad)` — same empty-pad rule as `padStart`.
    PadEnd,
    /// `toUpperCase()` — Unicode Default Case Conversion.
    ToUpperCase,
    /// `toLowerCase()` — Unicode Default Case Conversion.
    ToLowerCase,
    /// `replace(pat, repl)` — first occurrence with ECMA string-pattern
    /// `$` substitutions (Q27).
    Replace,
    /// `replaceAll(pat, repl)` — all occurrences with ECMA
    /// string-pattern `$` substitutions; an empty `pat` matches each code-point boundary.
    ReplaceAll,
    /// `substring(start, end)` — negative offsets clamp to zero and a
    /// reversed pair is swapped; byte boundaries are required.
    Substring,
    /// `substr(start, length)` — a negative start counts from the end;
    /// byte boundaries are required.
    Substr,
    /// `charAt(i)` — the code point beginning at byte `i`, or `""`
    /// when out of range; an off-boundary index traps.
    CharAt,
    /// `codePointAt(i)` — the code point beginning at byte `i`; an
    /// out-of-range or off-boundary index traps.
    CodePointAt,
    /// `concat(other)` — exactly one string argument.
    Concat,
    /// `at(i)` — a code point at a signed byte index; invalid indices trap.
    At,
    /// `normalize()` and `normalize("NFC")` — the NFC form (compiler.md
    /// §193 rule 3).
    Normalize,
    /// `graphemeLength(s)` from `subscript:text` — the number of
    /// extended grapheme clusters (compiler.md §193 rule 2).
    GraphemeLength,
    /// `sliceGraphemes(s, start, end?)` from `subscript:text` — a slice
    /// by grapheme-cluster positions (compiler.md §193 rule 2).
    SliceGraphemes,
}

/// Regular-expression intrinsics (stdlib.md §15, Q31).
///
/// Every value crossing this ABI is scalar: Context, string, array, and
/// RegExp values are handles and capture indices are `i32`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RegexFn {
    /// `new RegExp(pattern, flags)`.
    New,
    /// `re.test(subject)`.
    Test,
    /// `re.source`.
    Source,
    /// `re.flags`.
    Flags,
    /// `subject.search(re)`.
    Search,
    /// `subject.replace(re, replacement)`.
    Replace,
    /// `subject.replaceAll(re, replacement)`.
    ReplaceAll,
    /// `subject.split(re)`.
    Split,
    /// `re.matchStart(group)`.
    MatchStart,
    /// `re.matchEnd(group)`.
    MatchEnd,
    /// `re.global`.
    Global,
    /// `re.ignoreCase`.
    IgnoreCase,
    /// `re.multiline`.
    Multiline,
    /// `re.dotAll`.
    DotAll,
    /// `re.unicode`.
    Unicode,
    /// `re.hasIndices`.
    HasIndices,
    /// `re.sticky`.
    Sticky,
    /// `re.toString()`.
    ToString,
    /// Makes a regex value that lives for the Context lifetime.
    Literal,
}

/// Argument spelling of one [`StrFn`] parameter after the receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StrParam {
    /// A string handle.
    Str,
    /// An `i32` byte index / count / length.
    I32,
}

/// Result spelling of a [`StrFn`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum StrRet {
    /// `i32` (byte index or byte value).
    I32,
    /// `boolean` (the runtime symbol returns `i32` 0/1).
    Bool,
    /// A freshly allocated string handle.
    Str,
    /// A freshly allocated `string[]` handle.
    StrArray,
}

/// `Array` intrinsic methods (stdlib.md §9, Q22): the accepted subset
/// on `T[]`, lowered by both tiers to opaque `subscript_rt_arr_*` runtime
/// symbols. The receiver handle is the call's first argument. Element
/// values the runtime *receives* (search needles, `fill` values,
/// `reduce`'s accumulator) travel by pointer, so every symbol has one
/// fixed C signature; values the runtime *passes to a script callback*
/// travel by value under the language calling convention
/// `(ctx, env, args…)`, dispatched inside the runtime from an
/// [`ArrElemKind`] tag plus the element byte width.
///
/// The checker normalizes optional arguments at check time (the
/// `Date.UTC` technique): `join`'s separator defaults `","`; `slice`'s
/// and `fill`'s missing `start` is `0` and missing `end` is the
/// [`ArrFn::END_SENTINEL`] (clamped to the length at runtime, so it
/// means "to the end").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ArrFn {
    /// `indexOf(x)` — first index by per-kind `===` equality, or −1.
    IndexOf,
    /// `lastIndexOf(x)` — last index or −1.
    LastIndexOf,
    /// `includes(x)` — per-kind SameValueZero equality (so float NaNs
    /// are found, unlike `indexOf`/`lastIndexOf`, Q22).
    Includes,
    /// `join(sep)` — Q14 formatting per element; `sep` defaults `","`.
    Join,
    /// `slice(start, end)` — JS negative/clamp rules; fresh array.
    Slice,
    /// `fill(x, start, end)` — in place; the expression's value is the
    /// receiver.
    Fill,
    /// `reverse()` — in place; the expression's value is the receiver.
    Reverse,
    /// `concat(other)` — exactly one array argument; fresh array.
    Concat,
    /// `forEach(f)` — `f: (v: T) => void` or
    /// `f: (v: T, i: i32) => void`.
    ForEach,
    /// `map(f)` — `f: (v: T) => U` or
    /// `f: (v: T, i: i32) => U`; `U` inferred from the callback.
    Map,
    /// `filter(f)` — `f: (v: T) => boolean` or
    /// `f: (v: T, i: i32) => boolean`; fresh array.
    Filter,
    /// `reduce(f, init)` — `f: (acc: U, v: T) => U` or
    /// `f: (acc: U, v: T, i: i32) => U`; `init` required (Q22). The
    /// accumulator travels by pointer (in/out).
    Reduce,
    /// `some(f)` — short-circuits on the first `true`.
    Some,
    /// `every(f)` — short-circuits on the first `false`.
    Every,
    /// `findIndex(f)` — first index where `f` is `true`, or −1.
    FindIndex,
    /// `sort(cmp)` — comparator required (Q22); stable merge sort; in
    /// place; the expression's value is the receiver.
    Sort,
    /// `reduceRight(f, init)` — `reduce` from right to left; `init` is
    /// required (Q27). The accumulator travels by pointer (in/out).
    ReduceRight,
    /// `splice(start, deleteCount)` — delete-only; returns the removed
    /// elements as a fresh array and mutates the receiver in place.
    Splice,
    /// `shift()` — removes and returns the first element; an empty
    /// receiver traps.
    Shift,
    /// `unshift(x)` — prepends exactly one element and returns the new
    /// length.
    Unshift,
    /// `copyWithin(target, start, end)` — JS negative/clamp rules; in
    /// place; the expression's value is the receiver.
    CopyWithin,
    /// Reads an element at a signed index; an out-of-range index traps.
    At,
    /// Finds the first matching nullable-capable element, or null.
    Find,
    /// Finds the last matching nullable-capable element, or null.
    FindLast,
    /// Finds the last matching index, or minus one.
    FindLastIndex,
    /// Concatenates callback arrays at depth one.
    FlatMap,
}

/// The hash/equality kind of a monomorphized `Map` / `Set` key (Q24).
///
/// The stable codes are an ABI contract with
/// `runtime::assocops::KeyKind`; concrete byte width is supplied
/// separately by each codegen tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AssocKeyKind {
    /// Sized integer, boolean, enum, or `Date` bits.
    Bits,
    /// IEEE `f32` (`===`; `NaN` never matches).
    F32,
    /// IEEE `f64` (`===`; `NaN` never matches).
    F64,
    /// String content over UTF-8 bytes.
    Str,
    /// Reference-class identity.
    Ref,
}

/// `Map<K, V>` intrinsic operations (stdlib.md §10, Q24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MapFn {
    /// `new Map<K, V>()`.
    New,
    /// `size`.
    Size,
    /// `get(k)`.
    Get,
    /// `getOr(k, fallback)`.
    GetOr,
    /// `set(k, v)`.
    Set,
    /// `has(k)`.
    Has,
    /// `delete(k)`.
    Delete,
    /// `clear()`.
    Clear,
    /// `forEach(f)`.
    ForEach,
    /// `Map.groupBy(items, f)`.
    GroupBy,
}

/// `Set<K>` intrinsic operations (stdlib.md §10, Q24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SetFn {
    /// `new Set<K>()`.
    New,
    /// `size`.
    Size,
    /// `add(k)`.
    Add,
    /// `has(k)`.
    Has,
    /// `delete(k)`.
    Delete,
    /// `clear()`.
    Clear,
    /// `forEach(f)`.
    ForEach,
    /// `union(other)`.
    Union,
    /// `intersection(other)`.
    Intersection,
    /// `difference(other)`.
    Difference,
    /// `symmetricDifference(other)`.
    SymmetricDifference,
    /// `isSubsetOf(other)`.
    IsSubsetOf,
    /// `isSupersetOf(other)`.
    IsSupersetOf,
    /// `isDisjointFrom(other)`.
    IsDisjointFrom,
}
