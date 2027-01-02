//! Hardcoded ambient prelude surface: sized-numeric aliases, `print`,
//! `unreachable`, and `Context.collect`/`Context.free`.
//!
//! `prelude/lang.d.ts` is the `tsc`-facing reference for these
//! declarations; the checker does not parse it.

use crate::diag::RuleCode;
use crate::divergence::Divergence;
mod lib_names;
#[cfg(test)]
mod nullable_result_tests;
mod rejection_id;

/// True for a global value name in the pinned lib surface.
pub(crate) fn lib_value_name(name: &str) -> bool {
    name == "globalThis" || lib_names::VALUES.binary_search(&name).is_ok()
}

/// True for a global callable name in the pinned lib surface.
pub(crate) fn lib_callable_name(name: &str) -> bool {
    lib_names::CALLS.binary_search(&name).is_ok()
}

/// True for a global type name in the pinned lib surface.
pub(crate) fn lib_type_name(name: &str) -> bool {
    lib_names::TYPES.binary_search(&name).is_ok()
}

use crate::hir::RegexFn;
use crate::hir::{AmbientFn, ArrFn, ContextBytesFn, DateFn, MapFn, MathFn, NumFn, SetFn, StrFn};
use crate::types::Type;
pub(crate) use rejection_id::ApiRejectionId;

/// One accepted checker-owned API entry rendered by the generated
/// reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ApiItem {
    /// Receiver or namespace heading.
    pub group: &'static str,
    /// Source-level subscript signature.
    pub signature: String,
    /// Human-readable behavior summary, colocated with the checker table.
    pub summary: &'static str,
}

/// One named standard-library rejection consulted by the checker and
/// rendered by the generated reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ApiRejection {
    /// Closed identity for the total witness table.
    pub id: ApiRejectionId,
    /// The rejection site supplies the code and divergence class.
    pub site: crate::check::rejection::RejectionSite,
    /// Receiver, namespace, or source-form heading.
    pub group: &'static str,
    /// Rejected spelling or call shape.
    pub surface: &'static str,
    /// Collision-register rule.
    pub q_rule: &'static str,
    /// Accepted replacement, when the checker contract names one.
    pub replacement: Option<&'static str>,
    /// Human-readable reason.
    pub summary: &'static str,
    /// Reject-corpus entry pinning the code, when one exists.
    pub corpus: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
struct NamedF64 {
    name: &'static str,
    value: f64,
    summary: &'static str,
}

const MATH_CONSTS: &[NamedF64] = &[
    NamedF64 {
        name: "E",
        value: std::f64::consts::E,
        summary: "Euler's number.",
    },
    NamedF64 {
        name: "LN2",
        value: std::f64::consts::LN_2,
        summary: "Natural logarithm of 2.",
    },
    NamedF64 {
        name: "LN10",
        value: std::f64::consts::LN_10,
        summary: "Natural logarithm of 10.",
    },
    NamedF64 {
        name: "LOG2E",
        value: std::f64::consts::LOG2_E,
        summary: "Base-2 logarithm of E.",
    },
    NamedF64 {
        name: "LOG10E",
        value: std::f64::consts::LOG10_E,
        summary: "Base-10 logarithm of E.",
    },
    NamedF64 {
        name: "PI",
        value: std::f64::consts::PI,
        summary: "Ratio of a circle's circumference to its diameter.",
    },
    NamedF64 {
        name: "SQRT1_2",
        value: std::f64::consts::FRAC_1_SQRT_2,
        summary: "Square root of one half.",
    },
    NamedF64 {
        name: "SQRT2",
        value: std::f64::consts::SQRT_2,
        summary: "Square root of 2.",
    },
];

const NUMBER_CONSTS: &[NamedF64] = &[
    NamedF64 {
        name: "MAX_SAFE_INTEGER",
        value: 9_007_199_254_740_991.0,
        summary: "Largest exactly representable safe integer.",
    },
    NamedF64 {
        name: "MIN_SAFE_INTEGER",
        value: -9_007_199_254_740_991.0,
        summary: "Smallest exactly representable safe integer.",
    },
    NamedF64 {
        name: "EPSILON",
        value: f64::EPSILON,
        summary: "Difference between 1 and the next `f64`.",
    },
    NamedF64 {
        name: "MAX_VALUE",
        value: f64::MAX,
        summary: "Largest finite `f64`.",
    },
    NamedF64 {
        name: "MIN_VALUE",
        value: f64::from_bits(1),
        summary: "Smallest positive nonzero `f64`.",
    },
    NamedF64 {
        name: "POSITIVE_INFINITY",
        value: f64::INFINITY,
        summary: "Positive infinity.",
    },
    NamedF64 {
        name: "NEGATIVE_INFINITY",
        value: f64::NEG_INFINITY,
        summary: "Negative infinity.",
    },
    NamedF64 {
        name: "NaN",
        value: f64::NAN,
        summary: "The `f64` not-a-number value.",
    },
];

const STRING_REJECTIONS: &[ApiRejection] = &[
    rejection(
        (
            ApiRejectionId::StringLocaleCompare,
            Divergence::LocaleSensitiveString,
        ),
        "string",
        "localeCompare",
        "Q21",
        None,
        "Locale-dependent collation is unavailable.",
        Some("r26-string-localecompare.ts"),
    ),
    rejection(
        (
            ApiRejectionId::StringToLocaleUpperCase,
            Divergence::LocaleSensitiveString,
        ),
        "string",
        "toLocaleUpperCase",
        "Q21",
        Some("toUpperCase"),
        "Locale-sensitive case conversion is unavailable.",
        Some("r28-string-tolocaleupper.ts"),
    ),
    rejection(
        (
            ApiRejectionId::StringToLocaleLowerCase,
            Divergence::LocaleSensitiveString,
        ),
        "string",
        "toLocaleLowerCase",
        "Q21",
        Some("toLowerCase"),
        "Locale-sensitive case conversion is unavailable.",
        None,
    ),
    rejection(
        (
            ApiRejectionId::StringNormalize,
            Divergence::UnicodeNormalization,
        ),
        "string",
        "normalize",
        "Q21",
        Some("normalize(\"NFC\")"),
        "The form must be omitted or the literal \"NFC\"; NFD, NFKC, and NFKD are not available.",
        Some("r419-normalize-nfd.ts"),
    ),
];

const REGEX_STRING_REJECTIONS: &[ApiRejection] = &[
    rejection((ApiRejectionId::RegexStringMatch, Divergence::MatchOptionalIndex),
        "string",
        "match",
        "Q31",
        None,
        "The match result requires an optional numeric index, but the language requires a definite `i32` index.",
        Some("r27-string-match.ts"),
    ),
    rejection((ApiRejectionId::RegexStringMatchAll, Divergence::RegExpSubset),
        "string",
        "matchAll",
        "Q31/Q30",
        None,
        "It needs a Q30 fusion decision and each iteration step still yields an object.",
        Some("r81-regex-match-all.ts"),
    ),
];

const ARRAY_REJECTIONS: &[ApiRejection] = &[
    rejection(
        (ApiRejectionId::ArrayFind, Divergence::ArrayMethodDefaults),
        "T[]",
        "find",
        "Q22",
        Some("findIndex"),
        "The element type has no `| undefined` form, so a miss has no value.",
        Some("r30-array-find.ts"),
    ),
    rejection(
        (
            ApiRejectionId::ArrayFindLast,
            Divergence::ArrayMethodDefaults,
        ),
        "T[]",
        "findLast",
        "Q22",
        Some("findIndex"),
        "The element type has no `| undefined` form, so a miss has no value.",
        None,
    ),
    rejection(
        (ApiRejectionId::ArrayFlat, Divergence::ArrayFlattenDepth),
        "T[]",
        "flat",
        "Q22",
        None,
        "Runtime flattening depth cannot determine a static result type.",
        None,
    ),
    rejection(
        (ApiRejectionId::ArrayFlatMap, Divergence::MethodTypeDomain),
        "T[]",
        "flatMap",
        "Q22",
        None,
        "The callback must return an array.",
        None,
    ),
    rejection(
        (ApiRejectionId::ArrayEntries, Divergence::NoTupleType),
        "T[]",
        "entries",
        "Q30",
        None,
        "`entries()` yields a pair, but the language has no tuple type.",
        None,
    ),
    rejection(
        (ApiRejectionId::ArrayKeys, Divergence::IteratorTemporary),
        "T[]",
        "keys",
        "Q30",
        None,
        "`keys()` is accepted only as the direct subject of `for…of`; a held view \
         needs a view type the language does not have (stdlib.md §14.3).",
        None,
    ),
    rejection(
        (ApiRejectionId::ArrayValues, Divergence::IteratorTemporary),
        "T[]",
        "values",
        "Q30",
        None,
        "`values()` is accepted only as the direct subject of `for…of`; a held view \
         needs a view type the language does not have (stdlib.md §14.3).",
        None,
    ),
];

const DATE_LOCAL_REJECTIONS: &[ApiRejection] = &[
    rejection(
        (ApiRejectionId::DateLocalGetFullYear, Divergence::DateSubset),
        "Date",
        "getFullYear",
        "Q20",
        Some("getUTCFullYear"),
        "Local-time accessors are unavailable.",
        Some("r19-date-local-accessor.ts"),
    ),
    rejection(
        (ApiRejectionId::DateLocalGetMonth, Divergence::DateSubset),
        "Date",
        "getMonth",
        "Q20",
        Some("getUTCMonth"),
        "Local-time accessors are unavailable.",
        None,
    ),
    rejection(
        (ApiRejectionId::DateLocalGetDate, Divergence::DateSubset),
        "Date",
        "getDate",
        "Q20",
        Some("getUTCDate"),
        "Local-time accessors are unavailable.",
        None,
    ),
    rejection(
        (ApiRejectionId::DateLocalGetDay, Divergence::DateSubset),
        "Date",
        "getDay",
        "Q20",
        Some("getUTCDay"),
        "Local-time accessors are unavailable.",
        None,
    ),
    rejection(
        (ApiRejectionId::DateLocalGetHours, Divergence::DateSubset),
        "Date",
        "getHours",
        "Q20",
        Some("getUTCHours"),
        "Local-time accessors are unavailable.",
        None,
    ),
    rejection(
        (ApiRejectionId::DateLocalGetMinutes, Divergence::DateSubset),
        "Date",
        "getMinutes",
        "Q20",
        Some("getUTCMinutes"),
        "Local-time accessors are unavailable.",
        None,
    ),
    rejection(
        (ApiRejectionId::DateLocalGetSeconds, Divergence::DateSubset),
        "Date",
        "getSeconds",
        "Q20",
        Some("getUTCSeconds"),
        "Local-time accessors are unavailable.",
        None,
    ),
    rejection(
        (
            ApiRejectionId::DateLocalGetMilliseconds,
            Divergence::DateSubset,
        ),
        "Date",
        "getMilliseconds",
        "Q20",
        Some("getUTCMilliseconds"),
        "Local-time accessors are unavailable.",
        None,
    ),
    rejection(
        (
            ApiRejectionId::DateLocalGetTimezoneOffset,
            Divergence::DateSubset,
        ),
        "Date",
        "getTimezoneOffset",
        "Q20",
        None,
        "The runtime has no timezone database.",
        None,
    ),
    rejection(
        (ApiRejectionId::DateLocalGetYear, Divergence::DateSubset),
        "Date",
        "getYear",
        "Q20",
        Some("getUTCFullYear"),
        "Local-time accessors are unavailable.",
        None,
    ),
];

const DATE_STRING_REJECTIONS: &[ApiRejection] = &[
    rejection(
        (ApiRejectionId::DateStringToString, Divergence::DateSubset),
        "Date",
        "toString",
        "Q20",
        Some("toISOString"),
        "Local-time formatting is unavailable.",
        None,
    ),
    rejection(
        (
            ApiRejectionId::DateStringToDateString,
            Divergence::DateSubset,
        ),
        "Date",
        "toDateString",
        "Q20",
        Some("toISOString"),
        "Local-time formatting is unavailable.",
        None,
    ),
    rejection(
        (
            ApiRejectionId::DateStringToTimeString,
            Divergence::DateSubset,
        ),
        "Date",
        "toTimeString",
        "Q20",
        Some("toISOString"),
        "Local-time formatting is unavailable.",
        None,
    ),
    rejection(
        (
            ApiRejectionId::DateStringToLocaleString,
            Divergence::DateSubset,
        ),
        "Date",
        "toLocaleString",
        "Q20",
        Some("toISOString"),
        "Locale and timezone formatting is unavailable.",
        None,
    ),
    rejection(
        (
            ApiRejectionId::DateStringToLocaleDateString,
            Divergence::DateSubset,
        ),
        "Date",
        "toLocaleDateString",
        "Q20",
        Some("toISOString"),
        "Locale and timezone formatting is unavailable.",
        None,
    ),
    rejection(
        (
            ApiRejectionId::DateStringToLocaleTimeString,
            Divergence::DateSubset,
        ),
        "Date",
        "toLocaleTimeString",
        "Q20",
        Some("toISOString"),
        "Locale and timezone formatting is unavailable.",
        None,
    ),
];

const MAP_REJECTIONS: &[ApiRejection] = &[
    rejection(
        (ApiRejectionId::MapKeys, Divergence::IteratorTemporary),
        "Map<K, V>",
        "keys",
        "Q30",
        Some("use directly as a for…of subject"),
        "`keys()` is accepted only as the direct subject of `for…of`; a held view \
         needs a view type the language does not have (stdlib.md §14.3).",
        Some("r42-map-iterator-member.ts"),
    ),
    rejection(
        (ApiRejectionId::MapValues, Divergence::IteratorTemporary),
        "Map<K, V>",
        "values",
        "Q30",
        Some("use directly as a for…of subject"),
        "`values()` is accepted only as the direct subject of `for…of`; a held view \
         needs a view type the language does not have (stdlib.md §14.3).",
        None,
    ),
    rejection(
        (ApiRejectionId::MapEntries, Divergence::NoTupleType),
        "Map<K, V>",
        "entries",
        "Q30",
        None,
        "`entries()` yields a pair, but the language has no tuple type.",
        Some("r79-assign-entries.ts"),
    ),
];

const SET_REJECTIONS: &[ApiRejection] = &[
    rejection(
        (ApiRejectionId::SetKeys, Divergence::IteratorTemporary),
        "Set<K>",
        "keys",
        "Q30",
        Some("use directly as a for…of subject"),
        "`keys()` is accepted only as the direct subject of `for…of`; a held view \
         needs a view type the language does not have (stdlib.md §14.3).",
        None,
    ),
    rejection(
        (ApiRejectionId::SetValues, Divergence::IteratorTemporary),
        "Set<K>",
        "values",
        "Q30",
        Some("use directly as a for…of subject"),
        "`values()` is accepted only as the direct subject of `for…of`; a held view \
         needs a view type the language does not have (stdlib.md §14.3).",
        None,
    ),
    rejection(
        (ApiRejectionId::SetEntries, Divergence::NoTupleType),
        "Set<K>",
        "entries",
        "Q30",
        None,
        "`entries()` yields a pair, but the language has no tuple type.",
        None,
    ),
];

const JSON_REJECTIONS: &[ApiRejection] = &[
    rejection(
        (ApiRejectionId::JsonStringifyMapKV, Divergence::JsonSubset),
        "JSON",
        "stringify(Map<K, V>)",
        "Q28",
        None,
        "Map is rejected rather than silently serialized as an empty object.",
        Some("r56-json-stringify-map.ts"),
    ),
    rejection(
        (ApiRejectionId::JsonStringifySetK, Divergence::JsonSubset),
        "JSON",
        "stringify(Set<K>)",
        "Q28",
        None,
        "Set is rejected rather than silently serialized as an empty object.",
        Some("r57-json-stringify-set.ts"),
    ),
    rejection(
        (ApiRejectionId::JsonStringifyObject, Divergence::JsonSubset),
        "JSON",
        "stringify(object)",
        "Q28",
        None,
        "The boundary-opaque object type has no static field shape to serialize.",
        Some("r58-json-stringify-object.ts"),
    ),
    rejection(
        (
            ApiRejectionId::JsonStringifyFunction,
            Divergence::JsonSubset,
        ),
        "JSON",
        "stringify(function)",
        "Q28",
        None,
        "Function values are not JSON data.",
        Some("r59-json-stringify-function.ts"),
    ),
    rejection(
        (ApiRejectionId::JsonStringifyF16, Divergence::JsonSubset),
        "JSON",
        "stringify(f16)",
        "Q28",
        None,
        "f16 is a storage-only type with no arithmetic/formatting domain.",
        None,
    ),
    rejection(
        (ApiRejectionId::JsonParseDateText, Divergence::JsonSubset),
        "JSON",
        "parse<Date>(text)",
        "Q28",
        None,
        "An untagged ISO string cannot identify a Date, so the target could never match.",
        Some("r61-json-parse-date.ts"),
    ),
];

const NUMBER_CONVERSIONS: &str = "`parseFloat(value)` for a string, `value as f64` for a number, `value ? 1.0 : 0.0` for a boolean, or `(value as i32) as f64` for an integer enum";

const FORM_REJECTIONS: &[ApiRejection] = &[
    rejection((ApiRejectionId::FormParseIntValue, Divergence::NumberCoercionAndArguments), "global", "parseInt(value)", "Q25", Some("parseInt(value, radix)"), "The radix is a required `i32` argument.", Some("r50-parse-int-no-radix.ts")),
    rejection((ApiRejectionId::FormNumberValue, Divergence::NumberCoercionAndArguments), "Number", "Number(value)", "Q25", Some(NUMBER_CONVERSIONS), "Numeric coercion is not part of the language.", Some("r47-number-coercion.ts")),
    rejection((ApiRejectionId::FormNewNumberValue, Divergence::NumberCoercionAndArguments), "Number", "new Number(value)", "Q25", Some(NUMBER_CONVERSIONS), "Boxed numbers and numeric coercion are unavailable.", None),
    rejection((ApiRejectionId::FormToLocaleString, Divergence::LocaleNumberFormatting), "f32 / f64", "toLocaleString", "Q25", None, "Locale-sensitive number formatting is unavailable.", None),
    rejection((ApiRejectionId::FormToString, Divergence::NumberCoercionAndArguments), "f32 / f64", "toString()", "Q26", Some("toString(radix)"), "An explicit radix is required.", Some("r49-number-to-string-radix.ts")),
    rejection((ApiRejectionId::FormToPrecision, Divergence::NumberCoercionAndArguments), "f32 / f64", "toPrecision()", "Q26", Some("toPrecision(digits)"), "An explicit digit count is required.", Some("r48-number-to-precision.ts")),
    rejection((ApiRejectionId::FormToFixedToStringToExponentialToPrecision, Divergence::MethodTypeDomain), "sized integers", "toFixed/toString/toExponential/toPrecision", "Q25/Q26", Some("convert to f32 or f64 first"), "Number formatting methods are accepted only on floating-point receivers.", None),
    rejection((ApiRejectionId::FormHypotWithMoreThanTwoArguments, Divergence::MathSubset), "Math", "hypot with more than two arguments", "Q19", None, "Three or more arguments need the N-argument form, and a fold of `Math.hypot` rounds differently from it (compiler.md §201).", Some("r16-math-variadic-max.ts")),
    rejection((ApiRejectionId::FormMathUsedAsAValue, Divergence::MathSubset), "Math", "Math used as a value", "Q19", Some("Math.<member>"), "Math is a compiler-owned namespace.", Some("r18-math-value.ts")),
    rejection((ApiRejectionId::FormDateParse, Divergence::DateSubset), "Date", "Date.parse", "Q20", Some("Date.UTC"), "Parsing depends on timezone rules the runtime does not provide.", None),
    rejection((ApiRejectionId::FormNewDate, Divergence::DateSubset), "Date", "new Date()", "Q20", Some("new Date(Date.now())"), "The zero-argument constructor reads nondeterministic current time.", Some("r23-date-zero-arg-ctor.ts")),
    rejection((ApiRejectionId::FormNewDateYearMonth, Divergence::DateSubset), "Date", "new Date(year, month, ...)", "Q20", Some("new Date(Date.UTC(...))"), "The multi-argument constructor uses local time.", Some("r21-date-multiarg-ctor.ts")),
    rejection((ApiRejectionId::FormTemplateInterpolation, Divergence::DateSubset), "Date", "template interpolation", "Q20", Some("toISOString"), "Date has no implicit local-time string form.", Some("r22-date-template.ts")),
    rejection((ApiRejectionId::FormDirectComparison, Divergence::DateSubset), "Date", "direct comparison", "Q20", Some("compare getTime() values"), "Date values do not compare implicitly.", Some("r24-date-compare.ts")),
    rejection((ApiRejectionId::FormSet, Divergence::DateSubset), "Date", "set*", "Q20", Some("construct a new Date"), "Date is an immutable value.", Some("r20-date-setter.ts")),
    rejection((ApiRejectionId::FormSort, Divergence::ArrayMethodDefaults), "T[]", "sort()", "Q22", Some("sort(comparator)"), "The no-argument overload coerces elements to strings.", Some("r29-array-sort-noarg.ts")),
    rejection((ApiRejectionId::FormReduceCallback, Divergence::ArrayMethodDefaults), "T[]", "reduce(callback)", "Q22", Some("reduce(callback, init)"), "An explicit initial accumulator is required.", Some("r31-array-reduce-noinit.ts")),
    rejection((ApiRejectionId::FormReduceRightCallback, Divergence::ArrayMethodDefaults), "T[]", "reduceRight(callback)", "Q27", Some("reduceRight(callback, init)"), "An explicit initial accumulator is required.", None),
    rejection((ApiRejectionId::FormCallbackValueIndexArray, Divergence::EscapingCapture), "T[]", "callback(value, index, array)", "Q27", Some("callback(value, index)"), "Passing the iterated container reference to its callback violates C5's non-escaping-by-construction rule.", Some("r55-array-callback-container.ts")),
    rejection((ApiRejectionId::FormSpliceStartDeleteCountItems, Divergence::VariadicArguments), "T[]", "splice(start, deleteCount, ...items)", "Q27", None, "Variadic parameters are the missing prerequisite for insertion through `splice`.", Some("r32-array-splice.ts")),
    rejection((ApiRejectionId::FormUnshiftValueValues, Divergence::VariadicArguments), "T[]", "unshift(value, ...values)", "Q27", None, "Variadic parameters are the missing prerequisite for prepending multiple elements.", Some("r51-array-unshift-variadic.ts")),
    rejection((ApiRejectionId::FormNonCallbackTMethods, Divergence::FixedArrayMethods), "FixedArray<T, N>", "non-callback T[] methods", "Q22/Q27", None, "Q27 accepts the closure-taking callback family; the other checker-owned Array methods remain dynamic-array-only.", None),
    rejection((ApiRejectionId::MapScalarGet, Divergence::MapScalarGet), "Map<K, scalar V>", "get(key)", "Q24", Some("getOr"), "A scalar value type has no null miss value.", Some("r41-map-scalar-get.ts")),
    rejection((ApiRejectionId::MapNonNullableGet, Divergence::MapNonNullableGet), "Map<K, V with no shared nullable-pointer form>", "get(key)", "Q24", Some("getOr"), "`Map.get` requires a shared nullable-pointer representation.", Some("r250-map-generator-get.ts")),
    rejection((ApiRejectionId::MapNullableGet, Divergence::NullableElementSearch), "Map<K, V | null>", "get(key)", "Q24", Some("`has(key)` and `getOr`, or `Map<K, V | undefined>`"), "On a nullable value, the result needs both `null` and `undefined`, and a miss and a stored `null` have one representation (compiler.md §459.1 rule 4).", Some("r435-map-get-nullable-value.ts")),
    rejection((ApiRejectionId::ArrayNullableFind, Divergence::NullableElementSearch), "(T | null)[]", "find", "Q22", Some("`findIndex` or `(T | undefined)[]`"), "On a nullable element, the result needs both `null` and `undefined`, and a miss and a stored `null` have one representation (compiler.md §459.1 rule 4).", None),
    rejection((ApiRejectionId::ArrayNullableFindLast, Divergence::NullableElementSearch), "(T | null)[]", "findLast", "Q22", Some("`findLastIndex` or `(T | undefined)[]`"), "On a nullable element, the result needs both `null` and `undefined`, and a miss and a stored `null` have one representation (compiler.md §459.1 rule 4).", None),
    rejection((ApiRejectionId::FormNewMapIterable, Divergence::NoTupleType), "Map", "new Map(iterable)", "Q30", Some("construct empty, then set"), "`new Map([[k, v]])` requires a pair element, but the language has no tuple type.", Some("r43-map-iterable-constructor.ts")),
    rejection((ApiRejectionId::FormNewSetMap, Divergence::NoTupleType), "Set", "new Set(Map)", "Q30", Some("pass a T[], FixedArray<T, N>, Set<T>, or string"), "A Map yields a key-value pair, but the language has no tuple type to represent that pair (invariant 5).", None),
    rejection((ApiRejectionId::FormNewSetGeneratorT, Divergence::GeneratorSingleUse), "Set", "new Set(Generator<T>)", "Q30", Some("collect the generator with for…of, then add"), "A generator is single-use, and construction is a value expression (stdlib.md §14.4).", Some("r199-set-source-generator.ts")),
    rejection((ApiRejectionId::FormArrayUsedAsAValue, Divergence::CompilerOwnedValue), "Array", "Array used as a value", "Q22", Some("Array.from(source)"), "Array is a compiler-owned namespace.", None),
    rejection((ApiRejectionId::FormArrayFromSourceMapFn, Divergence::ArrayFromMapper), "Array", "Array.from(source, mapFn)", "Q22", Some("Array.from(source), then a for…of loop that pushes the mapped value"), "The mapper overload needs callback typing and traversal work, and that cost is not measured (compiler.md §105.2).", Some("r209-array-from-mapper.ts")),
    rejection((ApiRejectionId::FormArrayFromMap, Divergence::BareMapToArray), "Array", "Array.from(Map)", "Q22", Some("push map.keys() or map.values() into an array with a for…of loop"), "Map traversal binds `K`; a `[K, V]` pair has no tuple representation in the language (compiler.md §104.1).", Some("r206-array-from-bare-map.ts")),
    rejection((ApiRejectionId::FormArrayFromGeneratorT, Divergence::GeneratorSingleUse), "Array", "Array.from(Generator<T>)", "Q22", Some("collect the generator with for…of, then push"), "A generator is single-use, and `Array.from` is a value expression (stdlib.md §14.4).", Some("r207-array-from-generator.ts")),
    rejection((ApiRejectionId::FormIsArrayValue, Divergence::ArrayIsArray), "Array", "isArray(value)", "Q22", None, "A declared type answers this statically. A boundary-opaque value needs a runtime test, and the runtime classification that test reads is not inspected (compiler.md §105.3).", Some("r210-array-is-array.ts")),
    rejection((ApiRejectionId::FormOfValue, Divergence::ArrayOfArity), "Array", "of(...values)", "Q22", Some("an array literal"), "Variable arity needs the variadic-parameter prerequisite (compiler.md §105.3).", None),
    rejection((ApiRejectionId::FormNewArrayLength, Divergence::ArrayHoleConstruction), "Array", "new Array(length)", "Q22", Some("an array literal, or push in a loop"), "The language has no array hole and no missing-element value (compiler.md §105.3).", Some("r212-new-array-length.ts")),
    rejection((ApiRejectionId::FormGroupBy, Divergence::DynamicObjectModel), "Object", "groupBy", "Q27", None, "It returns a null-prototype object, and the language has no such type.", None),
    rejection((ApiRejectionId::FormAlgebraNonSet, Divergence::SetAlgebraDomain), "Set<K>", "algebra(non-Set)", "Q27", Some("pass a Set<K>"), "The language has no set-like protocol.", None),
];

const fn rejection(
    site: (ApiRejectionId, Divergence),
    group: &'static str,
    surface: &'static str,
    q_rule: &'static str,
    replacement: Option<&'static str>,
    summary: &'static str,
    corpus: Option<&'static str>,
) -> ApiRejection {
    ApiRejection {
        id: site.0,
        site: crate::check::rejection::RejectionSite::Api(site.0, site.1),
        group,
        surface,
        q_rule,
        replacement,
        summary,
        corpus,
    }
}

impl ApiRejection {
    /// Formats typed alternatives as prose and single forms as source code.
    pub(crate) fn replacement_markdown(self) -> Option<String> {
        self.replacement.map(|replacement| {
            if matches!(
                self.id,
                ApiRejectionId::FormNumberValue
                    | ApiRejectionId::FormNewNumberValue
                    | ApiRejectionId::MapNullableGet
                    | ApiRejectionId::ArrayNullableFind
                    | ApiRejectionId::ArrayNullableFindLast
            ) {
                replacement.to_owned()
            } else {
                format!("`{replacement}`")
            }
        })
    }

    /// The stable code that the named site supplies.
    pub(crate) fn code(self) -> RuleCode {
        self.site.class().0
    }
}

/// One builtin member whose checked result is nullable, with the absence
/// spelling of its declared result (compiler.md §195.5 rule 2).
#[derive(Debug, Clone, Copy)]
pub(crate) struct NullableResult {
    /// The declaring interface or class.
    pub(crate) declaration: &'static str,
    /// The member name.
    pub(crate) member: &'static str,
    /// The absence spelling of the checked result.
    pub(crate) absence: crate::types::Absence,
}

/// The builtin members whose checked result is nullable (§195.5 rule 2).
pub(crate) const NULLABLE_RESULTS: &[NullableResult] = &[
    NullableResult {
        declaration: "Map",
        member: "get",
        absence: crate::types::Absence::Undefined,
    },
    NullableResult {
        declaration: "Array",
        member: "find",
        absence: crate::types::Absence::Undefined,
    },
    NullableResult {
        declaration: "Array",
        member: "findLast",
        absence: crate::types::Absence::Undefined,
    },
    NullableResult {
        declaration: "Array",
        member: "pop",
        absence: crate::types::Absence::Undefined,
    },
    NullableResult {
        declaration: "Array",
        member: "shift",
        absence: crate::types::Absence::Undefined,
    },
    NullableResult {
        declaration: "Worker",
        member: "poll",
        absence: crate::types::Absence::Null,
    },
    NullableResult {
        declaration: "Inbox",
        member: "wait",
        absence: crate::types::Absence::Null,
    },
    NullableResult {
        declaration: "Inbox",
        member: "poll",
        absence: crate::types::Absence::Null,
    },
];

/// The absence spelling of a builtin member's nullable result
/// (§195.5 rule 2). A member outside the table has the `null` spelling.
pub(crate) fn nullable_result(declaration: &str, member: &str) -> crate::types::Absence {
    NULLABLE_RESULTS
        .iter()
        .find(|row| row.declaration == declaration && row.member == member)
        .map_or(crate::types::Absence::Null, |row| row.absence)
}

/// Maps a sized-numeric alias name to its type.
pub(crate) fn sized_alias(name: &str) -> Option<Type> {
    match name {
        "i8" => Some(Type::I8),
        "u8" => Some(Type::U8),
        "i16" => Some(Type::I16),
        "u16" => Some(Type::U16),
        "i32" => Some(Type::I32),
        "u32" => Some(Type::U32),
        "i64" => Some(Type::I64),
        "u64" => Some(Type::U64),
        "f32" => Some(Type::F32),
        "f64" => Some(Type::F64),
        "f16" => Some(Type::F16),
        _ => None,
    }
}

/// Maps an ambient function name to its identity.
pub(crate) fn ambient_fn(name: &str) -> Option<AmbientFn> {
    AmbientFn::ALL
        .iter()
        .copied()
        .filter(|function| matches!(function, AmbientFn::Print | AmbientFn::Unreachable))
        .find(|function| function.name() == name)
}

/// Maps a `Context` namespace member name to its identity.
pub(crate) fn context_fn(name: &str) -> Option<AmbientFn> {
    AmbientFn::ALL
        .iter()
        .copied()
        .filter(|function| matches!(function, AmbientFn::Collect | AmbientFn::UnsafeDelete))
        .find(|function| function.name() == name)
}

/// Maps a typed `Context` byte member name to its operation.
pub(crate) fn context_bytes_fn(name: &str) -> Option<ContextBytesFn> {
    ContextBytesFn::ALL
        .iter()
        .copied()
        .find(|function| function.name() == name)
}

/// Parameter types of an ambient function (all return `void`).
pub(crate) fn ambient_params(f: AmbientFn) -> &'static [Type] {
    match f {
        AmbientFn::Print => &[Type::Str],
        AmbientFn::Unreachable => &[],
        AmbientFn::Collect => &[],
        AmbientFn::UnsafeDelete => &[Type::Object],
    }
}

/// Maps a `Math` member name to its intrinsic function (stdlib.md §1).
pub(crate) fn math_fn(name: &str) -> Option<MathFn> {
    MathFn::ALL.iter().copied().find(|f| f.name() == name)
}

/// Folded `f64` value of a `Math` constant member (stdlib.md §1): the
/// exact IEEE bit patterns of the Rust `std::f64::consts` doubles.
pub(crate) fn math_const(name: &str) -> Option<f64> {
    MATH_CONSTS.iter().find(|c| c.name == name).map(|c| c.value)
}

/// Folded `f64` value of a `Number` constant (stdlib.md §11.1).
pub(crate) fn number_const(name: &str) -> Option<f64> {
    NUMBER_CONSTS
        .iter()
        .find(|c| c.name == name)
        .map(|c| c.value)
}

/// Accepted `Number` namespace call. The parser variants are the same
/// [`NumFn`] identities as the globals, so checker and runtime
/// implementations cannot fork.
pub(crate) fn number_static(name: &str) -> Option<NumFn> {
    Some(match name {
        "isNaN" => NumFn::IsNaN,
        "isFinite" => NumFn::IsFinite,
        "isInteger" => NumFn::IsInteger,
        "isSafeInteger" => NumFn::IsSafeInteger,
        "parseInt" => NumFn::ParseInt,
        "parseFloat" => NumFn::ParseFloat,
        _ => return None,
    })
}

/// Accepted global parser name.
pub(crate) fn number_global(name: &str) -> Option<NumFn> {
    Some(match name {
        "parseInt" => NumFn::ParseInt,
        "parseFloat" => NumFn::ParseFloat,
        _ => return None,
    })
}

/// Maps UTC accessors and formatting methods to Date intrinsics (stdlib.md §3.1).
/// `getTime` and `valueOf` fold to the receiver at check time.
/// The checker resolves `UTC` and `now` on the Date namespace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DateMethod {
    GetUtcFullYear,
    GetUtcMonth,
    GetUtcDate,
    GetUtcDay,
    GetUtcHours,
    GetUtcMinutes,
    GetUtcSeconds,
    GetUtcMilliseconds,
    ToIso,
    ToUtcString,
}

impl DateMethod {
    const ALL: [Self; 10] = [
        Self::GetUtcFullYear,
        Self::GetUtcMonth,
        Self::GetUtcDate,
        Self::GetUtcDay,
        Self::GetUtcHours,
        Self::GetUtcMinutes,
        Self::GetUtcSeconds,
        Self::GetUtcMilliseconds,
        Self::ToIso,
        Self::ToUtcString,
    ];

    pub(crate) fn operation(self) -> DateFn {
        match self {
            Self::GetUtcFullYear => DateFn::GetUtcFullYear,
            Self::GetUtcMonth => DateFn::GetUtcMonth,
            Self::GetUtcDate => DateFn::GetUtcDate,
            Self::GetUtcDay => DateFn::GetUtcDay,
            Self::GetUtcHours => DateFn::GetUtcHours,
            Self::GetUtcMinutes => DateFn::GetUtcMinutes,
            Self::GetUtcSeconds => DateFn::GetUtcSeconds,
            Self::GetUtcMilliseconds => DateFn::GetUtcMilliseconds,
            Self::ToIso => DateFn::ToIso,
            Self::ToUtcString => DateFn::ToUtcString,
        }
    }
}

pub(crate) fn date_method(name: &str) -> Option<DateMethod> {
    let name = if name == "toJSON" {
        "toISOString"
    } else {
        name
    };
    DateMethod::ALL
        .iter()
        .copied()
        .find(|method| method.operation().name() == name)
}

/// Maps a `String` method name to its intrinsic (stdlib.md §8, Q21).
/// The out-of-subset members resolve to nothing.
pub(crate) fn str_method(name: &str) -> Option<StrFn> {
    let name = match name {
        "trimLeft" => "trimStart",
        "trimRight" => "trimEnd",
        other => other,
    };
    StrFn::ALL
        .iter()
        .copied()
        .find(|f| f.is_method() && f.name() == name)
}

/// Maps an `Array` method name to its intrinsic (stdlib.md §9, Q22).
/// `push`/`pop` are not here; they stay on the `Callee::Method` path.
/// The out-of-subset members resolve to nothing.
pub(crate) fn arr_method(name: &str) -> Option<ArrFn> {
    let name = if name == "toString" { "join" } else { name };
    ArrFn::ALL.iter().copied().find(|f| f.name() == name)
}

/// Maps a `Map` method name to the intrinsic table the checker lowers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MapMethod {
    Get,
    GetOr,
    Set,
    Has,
    Delete,
    Clear,
    ForEach,
}

impl MapMethod {
    const ALL: [Self; 7] = [
        Self::Get,
        Self::GetOr,
        Self::Set,
        Self::Has,
        Self::Delete,
        Self::Clear,
        Self::ForEach,
    ];

    pub(crate) fn operation(self) -> MapFn {
        match self {
            Self::Get => MapFn::Get,
            Self::GetOr => MapFn::GetOr,
            Self::Set => MapFn::Set,
            Self::Has => MapFn::Has,
            Self::Delete => MapFn::Delete,
            Self::Clear => MapFn::Clear,
            Self::ForEach => MapFn::ForEach,
        }
    }
}

pub(crate) fn map_method(name: &str) -> Option<MapMethod> {
    MapMethod::ALL
        .iter()
        .copied()
        .find(|method| method.operation().name() == name)
}

/// Maps a `Set` method name to the intrinsic table the checker lowers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetMethod {
    Add,
    Has,
    Delete,
    Clear,
    ForEach,
    Union,
    Intersection,
    Difference,
    SymmetricDifference,
    IsSubsetOf,
    IsSupersetOf,
    IsDisjointFrom,
}

impl SetMethod {
    const ALL: [Self; 12] = [
        Self::Add,
        Self::Has,
        Self::Delete,
        Self::Clear,
        Self::ForEach,
        Self::Union,
        Self::Intersection,
        Self::Difference,
        Self::SymmetricDifference,
        Self::IsSubsetOf,
        Self::IsSupersetOf,
        Self::IsDisjointFrom,
    ];

    pub(crate) fn operation(self) -> SetFn {
        match self {
            Self::Add => SetFn::Add,
            Self::Has => SetFn::Has,
            Self::Delete => SetFn::Delete,
            Self::Clear => SetFn::Clear,
            Self::ForEach => SetFn::ForEach,
            Self::Union => SetFn::Union,
            Self::Intersection => SetFn::Intersection,
            Self::Difference => SetFn::Difference,
            Self::SymmetricDifference => SetFn::SymmetricDifference,
            Self::IsSubsetOf => SetFn::IsSubsetOf,
            Self::IsSupersetOf => SetFn::IsSupersetOf,
            Self::IsDisjointFrom => SetFn::IsDisjointFrom,
        }
    }
}

pub(crate) fn set_method(name: &str) -> Option<SetMethod> {
    SetMethod::ALL
        .iter()
        .copied()
        .find(|method| method.operation().name() == name)
}

/// The `new Set<K>(source)` surface (compiler.md §103.1). It is not a
/// [`SetFn`] variant, because the lowering is one instruction over the
/// array-literal spread traversal, not a Set method call.
const SET_SOURCE_SIGNATURE: &str =
    "new Set<K>(source: K[] | FixedArray<K, N> | Set<K> | string): Set<K>";

/// The behaviour rendered beside [`SET_SOURCE_SIGNATURE`].
const SET_SOURCE_SUMMARY: &str = "Constructs a set from one source in first-occurrence order; \
     duplicates collapse under SameValueZero, as `add` does. A `string` source yields one code \
     point per element.";

/// Checker-owned accepted API projection used by the Markdown
/// generator.
pub(crate) fn accepted_api() -> Vec<ApiItem> {
    let mut out = Vec::new();
    for name in crate::check::exception::ERROR_CLASSES {
        out.push(ApiItem {
            group: "Error constructors",
            signature: format!("new {name}(message?: string): Error"),
            summary: "Constructs an Error-family object with a class tag, name, and message.",
        });
    }
    out.push(ApiItem {
        group: "Error instance",
        signature: "toString(): string".to_string(),
        summary: "Formats the current name and message with the uncaught-report rule.",
    });
    for name in [
        "encodeURI",
        "encodeURIComponent",
        "decodeURI",
        "decodeURIComponent",
    ] {
        out.push(ApiItem {
            group: "Global",
            signature: format!("{name}(value: string): string"),
            summary: "Transforms UTF-8 URI text; malformed decode input raises URIError.",
        });
    }
    for f in [AmbientFn::Print, AmbientFn::Unreachable] {
        out.push(ApiItem {
            group: "Global",
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
    }
    out.push(ApiItem {
        group: "Global",
        signature: "NaN: f64".to_string(),
        summary: "Ambient NaN literal used by floating-point APIs.",
    });
    out.push(ApiItem {
        group: "Global",
        signature: "Infinity: f64".to_string(),
        summary: "Positive infinity as an f64 constant.",
    });
    for f in [NumFn::ParseInt, NumFn::ParseFloat] {
        out.push(ApiItem {
            group: "Global",
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
    }
    for f in [AmbientFn::Collect, AmbientFn::UnsafeDelete] {
        out.push(ApiItem {
            group: "Context",
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
    }
    for function in ContextBytesFn::ALL {
        out.push(ApiItem {
            group: "Context",
            signature: function.api_signature().to_string(),
            summary: function.api_summary(),
        });
    }
    for c in MATH_CONSTS {
        out.push(ApiItem {
            group: "Math",
            signature: format!("{}: f64", c.name),
            summary: c.summary,
        });
    }
    for f in MathFn::ALL {
        out.push(ApiItem {
            group: "Math",
            signature: f.api_signature(),
            summary: f.api_summary(),
        });
    }
    for c in NUMBER_CONSTS {
        out.push(ApiItem {
            group: "Number",
            signature: format!("{}: f64", c.name),
            summary: c.summary,
        });
    }
    for f in [
        NumFn::IsNaN,
        NumFn::IsFinite,
        NumFn::IsInteger,
        NumFn::IsSafeInteger,
        NumFn::ParseInt,
        NumFn::ParseFloat,
    ] {
        out.push(ApiItem {
            group: "Number",
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
    }
    for f in DateFn::ALL {
        let group = match f {
            DateFn::New => "Date constructor",
            DateFn::Utc | DateFn::Now => "Date",
            _ => "Date instance",
        };
        out.push(ApiItem {
            group,
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
        if f == DateFn::New {
            out.push(ApiItem {
                group,
                signature: "new Date(value: Date): Date".to_string(),
                summary: "Copies an immutable Date value.",
            });
        }
    }
    out.push(ApiItem {
        group: "Date instance",
        signature: "getTime(): i64".to_string(),
        summary: "Returns epoch milliseconds.",
    });
    for (group, signature, summary) in [
        (
            "Date instance",
            "valueOf(): i64",
            "Returns epoch milliseconds.",
        ),
        (
            "Date instance",
            "toJSON(): string",
            "Formats years 0000 through 9999 as UTC ISO text.",
        ),
    ] {
        out.push(ApiItem {
            group,
            signature: signature.to_string(),
            summary,
        });
    }
    for (group, f) in [
        ("f32", NumFn::ToFixed),
        ("f32", NumFn::ToStringF32),
        ("f32", NumFn::ToExponential),
        ("f32", NumFn::ToPrecision),
        ("f64", NumFn::ToFixed),
        ("f64", NumFn::ToStringF64),
        ("f64", NumFn::ToExponential),
        ("f64", NumFn::ToPrecision),
    ] {
        out.push(ApiItem {
            group,
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
    }
    out.push(ApiItem {
        group: "string",
        signature: "length: i32".to_string(),
        summary: "Returns the UTF-8 byte length.",
    });
    for (group, signature, summary) in [
        ("string", "trimLeft(): string", "Alias of trimStart()."),
        ("string", "trimRight(): string", "Alias of trimEnd()."),
    ] {
        out.push(ApiItem {
            group,
            signature: signature.to_string(),
            summary,
        });
    }
    for f in StrFn::ALL.into_iter().filter(|f| f.is_method()) {
        out.push(ApiItem {
            group: "string",
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
    }
    for f in RegexFn::ALL.into_iter().filter(|f| {
        matches!(
            f,
            RegexFn::Search | RegexFn::Replace | RegexFn::ReplaceAll | RegexFn::Split
        )
    }) {
        out.push(ApiItem {
            group: "string",
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
    }
    // The `subscript:text` module functions (compiler.md §193).
    for f in StrFn::ALL.into_iter().filter(|f| !f.is_method()) {
        out.push(ApiItem {
            group: "subscript:text",
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
    }
    out.push(ApiItem {
        group: "RegExp",
        signature: "/pattern/flags: RegExp".to_string(),
        summary: "Compiles a checker-validated literal through the Context pattern cache.",
    });
    for f in RegexFn::ALL.into_iter().filter(|f| {
        !matches!(
            f,
            RegexFn::Literal
                | RegexFn::Search
                | RegexFn::Replace
                | RegexFn::ReplaceAll
                | RegexFn::Split
        )
    }) {
        out.push(ApiItem {
            group: "RegExp",
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
    }
    for (signature, summary) in [
        ("length: i32", "Returns the element count."),
        (
            "push(value: T): i32",
            "Appends one element and returns the new length.",
        ),
        (
            "pop(): T | undefined",
            "Removes the last element. On an empty array, gives `undefined` for a non-nullable `T` in the `Map.get` set or an `X | undefined` owning no counted value (§459). The null spelling, scalars, and a plain value class element trap.",
        ),
    ] {
        out.push(ApiItem {
            group: "T[]",
            signature: signature.to_string(),
            summary,
        });
    }
    out.push(ApiItem {
        group: "T[]",
        signature: "toString(): string".to_string(),
        summary: "Joins interpolatable elements with a comma.",
    });
    for f in ArrFn::ALL {
        out.push(ApiItem {
            group: "T[]",
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
    }
    out.push(ApiItem {
        group: "FixedArray<T, N>",
        signature: "length: i32".to_string(),
        summary: "Returns the compile-time fixed element count.",
    });
    for f in ArrFn::ALL.into_iter().filter(|f| f.on_fixed_array()) {
        out.push(ApiItem {
            group: "FixedArray<T, N>",
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
    }
    for f in MapFn::ALL {
        out.push(ApiItem {
            group: match f {
                MapFn::New => "Map constructor",
                MapFn::GroupBy => "Map",
                _ => "Map<K, V>",
            },
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
        if f == MapFn::New {
            out.push(ApiItem {
                group: "Map constructor",
                signature: "new Map<K, V>(source: Map<K, V>): Map<K, V>".to_string(),
                summary: "Copies entries in insertion order into a fresh map; reference values retain their identity.",
            });
        }
    }
    for f in SetFn::ALL {
        out.push(ApiItem {
            group: if f == SetFn::New {
                "Set constructor"
            } else {
                "Set<K>"
            },
            signature: f.api_signature().to_string(),
            summary: f.api_summary(),
        });
        if f == SetFn::New {
            out.push(ApiItem {
                group: "Set constructor",
                signature: SET_SOURCE_SIGNATURE.to_string(),
                summary: SET_SOURCE_SUMMARY,
            });
        }
    }
    for signature in ["of<T>(): T[]", "of<T>(value: T): T[]"] {
        out.push(ApiItem {
            group: "Array namespace",
            signature: signature.to_string(),
            summary: "Constructs the equivalent array literal (stdlib.md §9.11).",
        });
    }
    out.push(ApiItem {
        group: "Array namespace",
        signature: "from<T>(source: T[] | FixedArray<T, N> | Set<T> | string): T[]".to_string(),
        summary: "Collects a source over the array-literal spread traversal into a fresh T[]; a string source yields one code point per element.",
    });
    out.push(ApiItem {
        group: "JSON",
        signature: "stringify<T>(value: T): string".to_string(),
        summary: "Serializes one statically known P13 type; cycle tracking is emitted only when its reference-class field graph can cycle.",
    });
    out.push(ApiItem {
        group: "JSON",
        signature: "parse<T>(text: string): T".to_string(),
        summary: "Parses and validates one statically known P13 type; malformed or over-128-depth text raises SyntaxError with the byte offset, and a document that does not match T raises TypeError.",
    });
    out.extend([
        ApiItem {
            group: "Generator<T>",
            signature: "next(): IteratorResult<T>".to_string(),
            summary: "Resumes a coroutine and returns its step result.",
        },
        ApiItem {
            group: "IteratorResult<T>",
            signature: "done: boolean".to_string(),
            summary: "Reports whether the coroutine has completed.",
        },
        ApiItem {
            group: "IteratorResult<T>",
            signature: "value: T".to_string(),
            summary: "Carries the yielded value, or the zero-initialized value when done.",
        },
    ]);
    out
}

/// Every checker-owned named rejection rendered by the generated
/// reference.
pub(crate) fn rejected_api() -> Vec<ApiRejection> {
    let out: Vec<ApiRejection> = [
        STRING_REJECTIONS,
        REGEX_STRING_REJECTIONS,
        ARRAY_REJECTIONS,
        DATE_LOCAL_REJECTIONS,
        DATE_STRING_REJECTIONS,
        MAP_REJECTIONS,
        SET_REJECTIONS,
        JSON_REJECTIONS,
        FORM_REJECTIONS,
    ]
    .into_iter()
    .flatten()
    .copied()
    .collect();
    out
}

/// Named String rejection, if the checker gives the member an S014
/// subset diagnostic rather than the generic S100 surface diagnostic.
pub(crate) fn string_rejection(name: &str) -> Option<ApiRejection> {
    STRING_REJECTIONS
        .iter()
        .chain(REGEX_STRING_REJECTIONS)
        .copied()
        .find(|r| r.surface == name)
}

/// Named Array rejection, if the checker gives the member an S014
/// subset diagnostic rather than the generic S100 surface diagnostic.
pub(crate) fn array_rejection(name: &str) -> Option<ApiRejection> {
    ARRAY_REJECTIONS.iter().copied().find(|r| r.surface == name)
}

/// Named Date instance rejection. Setter spellings share the generated
/// `set*` row.
pub(crate) fn date_rejection(name: &str) -> Option<ApiRejection> {
    DATE_LOCAL_REJECTIONS
        .iter()
        .chain(DATE_STRING_REJECTIONS)
        .copied()
        .find(|r| r.surface == name)
        .or_else(|| {
            name.starts_with("set").then_some(()).and_then(|()| {
                FORM_REJECTIONS
                    .iter()
                    .copied()
                    .find(|r| r.group == "Date" && r.surface == "set*")
            })
        })
}

/// Named Map rejection.
pub(crate) fn map_rejection(name: &str) -> Option<ApiRejection> {
    MAP_REJECTIONS.iter().copied().find(|r| r.surface == name)
}

/// Named Set rejection.
pub(crate) fn set_rejection(name: &str) -> Option<ApiRejection> {
    SET_REJECTIONS.iter().copied().find(|r| r.surface == name)
}

/// Named JSON.stringify rejection selected from the checked static type.
pub(crate) fn json_rejection(ty: &Type) -> Option<ApiRejection> {
    let surface = match ty {
        Type::Map(..) => "stringify(Map<K, V>)",
        Type::Set(_) => "stringify(Set<K>)",
        Type::Object => "stringify(object)",
        Type::Func(_) => "stringify(function)",
        Type::F16 => "stringify(f16)",
        _ => return None,
    };
    JSON_REJECTIONS
        .iter()
        .copied()
        .find(|rejection| rejection.surface == surface)
}

/// The named rejection for a JSON.parse target containing Date.
pub(crate) fn json_parse_date_rejection() -> ApiRejection {
    JSON_REJECTIONS
        .iter()
        .copied()
        .find(|rejection| rejection.surface == "parse<Date>(text)")
        .expect("JSON.parse<Date> rejection metadata")
}

/// Checker-owned rejection for a non-member call or source form.
pub(crate) fn form_rejection(group: &str, surface: &str) -> Option<ApiRejection> {
    FORM_REJECTIONS
        .iter()
        .copied()
        .find(|rejection| rejection.group == group && rejection.surface == surface)
}

/// Formats the diagnostic shared by a named checker rejection and the
/// generated API-reference row.
pub(crate) fn rejection_message(rejection: ApiRejection, actual: &str) -> String {
    match rejection.replacement_markdown() {
        // The summary is a sentence, and the replacement clause
        // continues it, so the sentence's final stop goes.
        Some(replacement) => format!(
            "`{actual}` is rejected: {}; use {replacement} ({})",
            rejection.summary.trim_end_matches('.'),
            rejection.q_rule
        ),
        None => format!(
            "`{actual}` is rejected: {} ({})",
            rejection.summary, rejection.q_rule
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aliases_cover_all_sized_numerics() {
        assert_eq!(sized_alias("i8"), Some(Type::I8));
        assert_eq!(sized_alias("u16"), Some(Type::U16));
        assert_eq!(sized_alias("i32"), Some(Type::I32));
        assert_eq!(sized_alias("u64"), Some(Type::U64));
        assert_eq!(sized_alias("f32"), Some(Type::F32));
        assert_eq!(sized_alias("f16"), Some(Type::F16));
        assert_eq!(sized_alias("number"), None);
    }

    #[test]
    fn math_fn_lookup_covers_the_subset_and_nothing_else() {
        assert_eq!(math_fn("floor"), Some(MathFn::Floor));
        assert_eq!(math_fn("atan2"), Some(MathFn::Atan2));
        assert_eq!(math_fn("random"), Some(MathFn::Random));
        assert_eq!(math_fn("clz32"), Some(MathFn::Clz32));
        assert_eq!(math_fn("imul"), Some(MathFn::Imul));
        assert_eq!(math_fn("fround"), Some(MathFn::Fround));
        assert_eq!(math_fn("f32ToBits"), Some(MathFn::F32ToBits));
        assert_eq!(math_fn("f32FromBits"), Some(MathFn::F32FromBits));
        // Constants are not functions.
        assert_eq!(math_fn("PI"), None);
        // Every declared function round-trips through its name.
        for f in MathFn::ALL {
            assert_eq!(math_fn(f.name()), Some(f));
        }
    }

    #[test]
    fn math_consts_have_the_rust_f64_consts_bit_patterns() {
        use std::f64::consts;
        let cases: &[(&str, f64)] = &[
            ("E", consts::E),
            ("LN2", consts::LN_2),
            ("LN10", consts::LN_10),
            ("LOG2E", consts::LOG2_E),
            ("LOG10E", consts::LOG10_E),
            ("PI", consts::PI),
            ("SQRT1_2", consts::FRAC_1_SQRT_2),
            ("SQRT2", consts::SQRT_2),
        ];
        for (name, expected) in cases {
            let got = math_const(name).unwrap_or_else(|| panic!("missing const {name}"));
            assert_eq!(got.to_bits(), expected.to_bits(), "bits of Math.{name}");
        }
        assert_eq!(math_const("EPSILON"), None);
        assert_eq!(math_const("floor"), None);
    }

    #[test]
    fn number_surface_lookups_cover_q25() {
        assert_eq!(
            number_const("MAX_SAFE_INTEGER"),
            Some(9_007_199_254_740_991.0)
        );
        assert_eq!(number_const("MIN_VALUE").map(f64::to_bits), Some(1));
        assert!(number_const("NaN").is_some_and(f64::is_nan));
        assert_eq!(number_static("isNaN"), Some(NumFn::IsNaN));
        assert_eq!(number_static("isSafeInteger"), Some(NumFn::IsSafeInteger));
        assert_eq!(number_static("parseInt"), Some(NumFn::ParseInt));
        assert_eq!(number_static("parseFloat"), Some(NumFn::ParseFloat));
        assert_eq!(number_global("parseInt"), Some(NumFn::ParseInt));
        assert_eq!(number_global("parseFloat"), Some(NumFn::ParseFloat));
        assert_eq!(number_global("isNaN"), None);
    }

    #[test]
    fn date_method_lookup_covers_the_subset_and_nothing_else() {
        assert_eq!(
            date_method("getUTCFullYear"),
            Some(DateMethod::GetUtcFullYear)
        );
        assert_eq!(date_method("getUTCDay"), Some(DateMethod::GetUtcDay));
        assert_eq!(date_method("toISOString"), Some(DateMethod::ToIso));
        assert_eq!(date_method("toJSON"), Some(DateMethod::ToIso));
        assert_eq!(date_method("toUTCString"), Some(DateMethod::ToUtcString));
        // getTime folds at check time; it is not an intrinsic lookup.
        assert_eq!(date_method("getTime"), None);
        // Out-of-subset members resolve to nothing (Q20).
        assert_eq!(date_method("getFullYear"), None);
        assert_eq!(date_method("setTime"), None);
        assert_eq!(date_method("toString"), None);
        // Statics are namespace members, not instance methods.
        assert_eq!(date_method("UTC"), None);
        assert_eq!(date_method("now"), None);
    }

    #[test]
    fn str_method_lookup_covers_the_subset_and_nothing_else() {
        assert_eq!(str_method("indexOf"), Some(StrFn::IndexOf));
        assert_eq!(str_method("charCodeAt"), Some(StrFn::CharCodeAt));
        assert_eq!(str_method("replaceAll"), Some(StrFn::ReplaceAll));
        // Every declared method round-trips through its name.
        for f in StrFn::ALL {
            let expected = f.is_method().then_some(f);
            assert_eq!(str_method(f.name()), expected);
        }
        assert_eq!(str_method("normalize"), Some(StrFn::Normalize));
        assert_eq!(str_method("graphemeLength"), None);
        assert_eq!(str_method("slice"), Some(StrFn::Slice));
        assert_eq!(str_method("substring"), Some(StrFn::Substring));
        assert_eq!(str_method("substr"), Some(StrFn::Substr));
        assert_eq!(str_method("charAt"), Some(StrFn::CharAt));
        assert_eq!(str_method("codePointAt"), Some(StrFn::CodePointAt));
        assert_eq!(str_method("concat"), Some(StrFn::Concat));
        // Out-of-subset members resolve to nothing (Q21/Q27).
        assert_eq!(str_method("localeCompare"), None);
        assert_eq!(str_method("match"), None);
        assert_eq!(str_method("toLocaleUpperCase"), None);
    }

    #[test]
    fn arr_method_lookup_covers_the_subset_and_nothing_else() {
        assert_eq!(arr_method("indexOf"), Some(ArrFn::IndexOf));
        assert_eq!(arr_method("findIndex"), Some(ArrFn::FindIndex));
        assert_eq!(arr_method("sort"), Some(ArrFn::Sort));
        // Every declared method round-trips through its name.
        for f in ArrFn::ALL {
            assert_eq!(arr_method(f.name()), Some(f));
        }
        // `push`/`pop` stay on the standing Callee::Method path.
        assert_eq!(arr_method("push"), None);
        assert_eq!(arr_method("pop"), None);
        // Q27 stage 3 additions are checker-owned intrinsics.
        assert_eq!(arr_method("reduceRight"), Some(ArrFn::ReduceRight));
        assert_eq!(arr_method("splice"), Some(ArrFn::Splice));
        assert_eq!(arr_method("shift"), Some(ArrFn::Shift));
        assert_eq!(arr_method("unshift"), Some(ArrFn::Unshift));
        assert_eq!(arr_method("copyWithin"), Some(ArrFn::CopyWithin));
        // Out-of-subset members resolve to nothing (Q22/Q27).
        assert_eq!(arr_method("find"), Some(ArrFn::Find));
        assert_eq!(arr_method("flatMap"), Some(ArrFn::FlatMap));
    }

    #[test]
    fn map_set_method_lookups_cover_q27_stage_four() {
        assert_eq!(map_method("get"), Some(MapMethod::Get));
        assert_eq!(map_method("groupBy"), None);
        for method in [
            SetMethod::Union,
            SetMethod::Intersection,
            SetMethod::Difference,
            SetMethod::SymmetricDifference,
            SetMethod::IsSubsetOf,
            SetMethod::IsSupersetOf,
            SetMethod::IsDisjointFrom,
        ] {
            assert_eq!(set_method(method.operation().name()), Some(method));
        }
        assert_eq!(set_rejection("union"), None);
    }

    #[test]
    fn ambient_functions_have_expected_shapes() {
        assert_eq!(ambient_fn("print"), Some(AmbientFn::Print));
        assert_eq!(ambient_fn("unreachable"), Some(AmbientFn::Unreachable));
        assert_eq!(ambient_params(AmbientFn::Print), &[Type::Str]);
        assert!(ambient_params(AmbientFn::Unreachable).is_empty());
        assert!(ambient_params(AmbientFn::Collect).is_empty());
        assert_eq!(ambient_params(AmbientFn::UnsafeDelete), &[Type::Object]);
        assert_eq!(context_fn("collect"), Some(AmbientFn::Collect));
        assert_eq!(context_fn("free"), Some(AmbientFn::UnsafeDelete));
        assert_eq!(context_bytes_fn("bytesOf"), Some(ContextBytesFn::BytesOf));
        assert_eq!(
            context_bytes_fn("bytesInto"),
            Some(ContextBytesFn::BytesInto)
        );
        assert_eq!(
            context_bytes_fn("fromBytes"),
            Some(ContextBytesFn::FromBytes)
        );
        assert_eq!(context_fn("delete"), None);
        assert_eq!(ambient_fn("collect"), None);
        assert_eq!(ambient_fn("free"), None);
        assert_eq!(ambient_fn("eval"), None);
    }

    #[test]
    fn accepted_api_rows_are_exactly_the_checker_tables() {
        let rows = accepted_api();
        let has = |group: &str, signature: &str| {
            rows.iter()
                .any(|item| item.group == group && item.signature == signature)
        };

        for f in AmbientFn::ALL {
            let group = if matches!(f, AmbientFn::Print | AmbientFn::Unreachable) {
                "Global"
            } else {
                "Context"
            };
            assert!(
                has(group, f.api_signature()),
                "ambient {}",
                f.api_signature()
            );
        }
        for function in ContextBytesFn::ALL {
            assert!(
                has("Context", function.api_signature()),
                "Context.{}",
                function.name()
            );
        }
        for c in MATH_CONSTS {
            assert!(has("Math", &format!("{}: f64", c.name)), "Math.{}", c.name);
        }
        for f in MathFn::ALL {
            assert!(has("Math", &f.api_signature()), "Math.{}", f.name());
        }
        for c in NUMBER_CONSTS {
            assert!(
                has("Number", &format!("{}: f64", c.name)),
                "Number.{}",
                c.name
            );
        }
        for f in [NumFn::ParseInt, NumFn::ParseFloat] {
            assert!(has("Global", f.api_signature()), "global {}", f.name());
        }
        for f in [
            NumFn::IsNaN,
            NumFn::IsFinite,
            NumFn::IsInteger,
            NumFn::IsSafeInteger,
            NumFn::ParseInt,
            NumFn::ParseFloat,
        ] {
            assert!(has("Number", f.api_signature()), "Number.{}", f.name());
        }
        for (group, f) in [
            ("f32", NumFn::ToFixed),
            ("f32", NumFn::ToStringF32),
            ("f32", NumFn::ToExponential),
            ("f32", NumFn::ToPrecision),
            ("f64", NumFn::ToFixed),
            ("f64", NumFn::ToStringF64),
            ("f64", NumFn::ToExponential),
            ("f64", NumFn::ToPrecision),
        ] {
            assert!(has(group, f.api_signature()), "{group}.{}", f.name());
        }
        for f in DateFn::ALL {
            let group = match f {
                DateFn::New => "Date constructor",
                DateFn::Utc | DateFn::Now => "Date",
                _ => "Date instance",
            };
            assert!(has(group, f.api_signature()), "Date.{}", f.name());
        }
        for f in StrFn::ALL {
            let group = if f.is_method() {
                "string"
            } else {
                "subscript:text"
            };
            assert!(has(group, f.api_signature()), "{group}.{}", f.name());
        }
        for f in ArrFn::ALL {
            assert!(has("T[]", f.api_signature()), "T[].{}", f.name());
            if f.on_fixed_array() {
                assert!(
                    has("FixedArray<T, N>", f.api_signature()),
                    "FixedArray.{}",
                    f.name()
                );
            }
        }
        for f in MapFn::ALL {
            let group = match f {
                MapFn::New => "Map constructor",
                MapFn::GroupBy => "Map",
                _ => "Map<K, V>",
            };
            assert!(has(group, f.api_signature()), "Map.{}", f.name());
        }
        for f in SetFn::ALL {
            let group = if f == SetFn::New {
                "Set constructor"
            } else {
                "Set<K>"
            };
            assert!(has(group, f.api_signature()), "Set.{}", f.name());
        }
        for (group, signature) in [
            ("Global", "NaN: f64"),
            ("Global", "Infinity: f64"),
            ("Date constructor", "new Date(value: Date): Date"),
            ("Date instance", "valueOf(): i64"),
            ("Date instance", "toJSON(): string"),
            ("Date instance", "getTime(): i64"),
            ("string", "length: i32"),
            ("T[]", "length: i32"),
            ("T[]", "push(value: T): i32"),
            ("T[]", "pop(): T | undefined"),
            ("FixedArray<T, N>", "length: i32"),
            ("JSON", "stringify<T>(value: T): string"),
            ("JSON", "parse<T>(text: string): T"),
            ("Generator<T>", "next(): IteratorResult<T>"),
            ("IteratorResult<T>", "done: boolean"),
            ("IteratorResult<T>", "value: T"),
            ("Set constructor", SET_SOURCE_SIGNATURE),
            (
                "Array namespace",
                "from<T>(source: T[] | FixedArray<T, N> | Set<T> | string): T[]",
            ),
        ] {
            assert!(has(group, signature), "{group} {signature}");
        }

        let regex_rows = RegexFn::ALL.len();
        let expected = 12 + 7 + AmbientFn::ALL.len()
            + ContextBytesFn::ALL.len()
            + 1
            + 2
            + MATH_CONSTS.len()
            + MathFn::ALL.len()
            + NUMBER_CONSTS.len()
            + 6
            + DateFn::ALL.len()
            + 1
            + 8
            + 1
            + StrFn::ALL.len()
            + 3
            + ArrFn::ALL.len()
            + 1
            + ArrFn::ALL
                .into_iter()
                .filter(|f| f.on_fixed_array())
                .count()
            + MapFn::ALL.len()
            // The Map copy row and the two Array.of rows (stdlib.md §10.9 and §9.11).
            + 3
            + SetFn::ALL.len()
            // The `new Set<K>(source)` row (compiler.md §103.1).
            + 1
            // The `Array.from(source)` row (compiler.md §105.2).
            + 1
            + regex_rows
            + 5;
        assert_eq!(
            rows.len(),
            expected,
            "generated accepted rows and checker tables disagree"
        );
    }
}
