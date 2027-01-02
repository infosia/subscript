//! Typed high-level IR produced by a successful check.
//!
//! Every expression node carries its resolved [`Type`] and a TS [`Pos`].
//! Generic declarations are monomorphized here: the module contains one
//! function/class per instantiation (e.g. `identity<i32>`), never a
//! generic template. A discovery HIR can contain [`Type::Error`] and one
//! or more [`PoisonedImport`] records.

mod declared_signatures;
mod standard_host;
pub use standard_host::StandardHostOperation;
mod names;
pub(crate) mod nullable_alias;
pub(crate) mod nullable_alias_flow;
pub(crate) mod value_box;
pub use names::{declaration_label, source_name, Symbol, INSTANCE_IDENTITY_PREFIX};

mod builtin_functions;
pub use builtin_functions::{
    ArrFn, AssocKeyKind, DateFn, JsonFn, MapFn, MathFn, NumFn, RegexFn, SetFn, StrFn, StrParam,
    StrRet,
};

mod allocation;
mod collections;
mod counted_arrays;
pub use counted_arrays::CountedArrayMethod;
mod definitions;
mod host_entry;
pub use host_entry::{HostEntry, HostSignature};
mod effects;
mod expression;
mod spread_effect;
pub(crate) use effects::{LoopValueSources, NarrowingEffects, StoreTypes};
mod intrinsics;
mod shared;
mod sites;
pub use sites::FunctionLookup;
pub(crate) mod spelling;
mod text;
pub use crate::lifetime::LifetimeOperand;

pub use text::TextFn;

use crate::diag::Pos;
use crate::types::{CallbackLifetime, ClassId, EnumId, HandleClass, HandleKind, IterKind, Type};

mod function;
pub(crate) mod lambda_index;
mod parameter;
pub use parameter::{EscapeKind, Param};

mod statement;
pub use statement::{ForOfKind, Stmt, SwitchCase};
mod using;
pub use using::UsingBinding;

/// Names the synchronous disposal hook after the checker lowers `[Symbol.dispose]`.
pub const DISPOSE_METHOD_NAME: &str = "[[Symbol.dispose]]";

/// Names the hidden `u32` kind tag that precedes the two fields of the
/// Error class (`compiler.md` §115.1 rule 3). No source spelling reaches it.
pub const ERROR_KIND_FIELD: &str = "[[kind]]";

/// A lambda unit identity for the initializer scan (compiler.md §137 rule 5b).
/// The checker assigns a separate identity to each generic body instance.
#[derive(Debug, Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct LambdaId(pub usize);

/// A checked program: all source files merged into one module.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Module {
    /// Host API resolved from the explicitly named entry module.
    pub host_entries: Vec<HostEntry>,
    /// Stable diagnostic position of the program entry module.
    pub entry_pos: Pos,
    /// Imports that refer to absent modules during a discovery check.
    pub poisoned_imports: Vec<PoisonedImport>,
    /// Class definitions (value and reference), indexed by [`ClassId`].
    pub classes: Vec<ClassDef>,
    /// Enum definitions, indexed by [`EnumId`].
    pub enums: Vec<EnumDef>,
    /// Nominal string-literal union aliases, indexed by
    /// [`crate::types::StringAliasId`].
    pub string_aliases: Vec<StringAliasDef>,
    /// Module-level variables.
    pub globals: Vec<Global>,
    /// Free functions, including monomorphized generic instances.
    /// Constructors and methods live on their [`ClassDef`].
    pub functions: Vec<Function>,
    /// Declaration symbols of synthesized helper functions.
    pub synthesized_helpers: std::collections::HashSet<Symbol>,
    /// Q35 worker-entry adapters required by `Worker.spawn` call sites,
    /// deduplicated by function declaration symbol and message-class pair.
    pub worker_entries: Vec<WorkerEntry>,
    /// Checker-derived signatures for intrinsic and built-in calls.
    pub operation_signatures: Vec<OperationSignature>,
    /// Foreign (C-ABI) functions declared by an ingested ambient mirror
    /// (`declare function` in a `.d.ts`, §12.2). They carry a signature
    /// but no body; a call to one lowers to an imported C symbol.
    pub foreign_fns: Vec<ForeignFn>,
    /// Ambient mirrors that contribute foreign functions, with the exact
    /// C header include spelling recovered from generated provenance.
    pub foreign_mirrors: Vec<ForeignMirror>,
    /// Checked top-level statements in module run order, with source order inside each module.
    pub top_level: Vec<Stmt>,
    /// Source module identities in run order, including modules with no initializer work.
    pub initializer_modules: Vec<String>,
    /// Indices of regex literal globals that initialize before all module work.
    pub regex_literal_globals: Vec<usize>,
    /// Checker-derived initializer segments, one per identity in `initializer_modules`.
    pub initializer_segments: Vec<InitializerSegment>,
    /// Whether the regex initializers and module segments can leave an exception pending (compiler.md §115.6 rule 3).
    pub initializer_can_raise: bool,
    /// Total bytes of the source texts the check read for this module.
    /// The dev JIT derives one module's one memory reservation from
    /// this number (`specs/blocks/compiler.md` §110 rule 3).
    pub source_bytes: usize,
}

/// The initializer work that one source module owns.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct InitializerSegment {
    /// The range of top-level statements in this source module.
    pub top_level: std::ops::Range<usize>,
    /// Indices into the module's globals vector, in source order.
    pub globals: Vec<usize>,
}

impl InitializerSegment {
    /// Builds the checked ownership of one module initializer.
    pub fn new(top_level: std::ops::Range<usize>, globals: Vec<usize>) -> Self {
        Self { top_level, globals }
    }
}

/// One root that owns expressions in a checked module.
/// This enum must stay exhaustive so cross-crate matches stay total.
pub enum ExpressionOwner<'a> {
    /// One initializer or parameter default.
    Expr(&'a Expr),
    /// One function, method, constructor, or module body.
    Body {
        /// Statements in the body.
        statements: &'a [Stmt],
        /// Function metadata, or `None` for the module body.
        function: Option<&'a Function>,
    },
}

/// One mutable root that owns expressions in a checked module.
pub enum ExpressionOwnerMut<'a> {
    /// One initializer or parameter default.
    Expr(&'a mut Expr),
    /// One function, method, constructor, or module body.
    Body(&'a mut [Stmt]),
}

/// One checker-derived intrinsic or built-in call signature.
#[derive(Debug, Clone, PartialEq)]
pub struct OperationSignature {
    /// Semantic operation identity.
    pub target: OperationSignatureTarget,
    /// Normalized operand types in execution order.
    pub parameter_types: Vec<Type>,
    /// Result type, absent for a void operation.
    pub return_type: Option<Type>,
}

/// An intrinsic or built-in operation identity from the checker.
#[derive(Debug, Clone, PartialEq)]
pub enum OperationSignatureTarget {
    /// A standard host operation (§83).
    Standard(StandardHostOperation),
    /// An ambient prelude function.
    Ambient(AmbientFn),
    /// A typed Context storage-byte operation.
    ContextBytes(ContextBytesFn, Type),
    /// A Math operation.
    Math(MathFn),
    /// A Number operation.
    Num(NumFn),
    /// A Date operation.
    Date(DateFn),
    /// A JSON operation.
    Json(JsonFn),
    /// Error formatting and URI text operations (stdlib.md §19).
    Text(TextFn),
    /// A String operation.
    Str(StrFn),
    /// A regular-expression operation.
    Regex(RegexFn),
    /// An Array operation.
    Arr(ArrFn),
    /// A Map operation.
    Map(MapFn),
    /// A Set operation.
    Set(SetFn),
    /// A worker or channel-endpoint operation.
    Worker(WorkerFn),
    /// A built-in receiver method.
    BuiltinMethod(BuiltinMethod),
}

/// Checker-selected empty removal behavior (§459.1 rule 1b).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmptyRemoval {
    /// Report the empty-pop trap.
    Trap,
    /// Return the absent value.
    Absent,
}

/// A built-in receiver method whose signature the checker declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinMethod {
    /// `Array.push`.
    ArrayPush,
    /// `Array.pop`.
    ArrayPop,
    /// Clears a dynamic array for a zero length store.
    ArrayClear,
    /// `String.slice`.
    StringSlice,
    /// `Generator.next`.
    GeneratorNext,
}

/// One import statement of an absent module, accepted during a discovery check.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PoisonedImport {
    /// The specifier as written in the import.
    pub module: String,
    /// Named-import `(imported, local)` pairs in source order.
    pub names: Vec<(String, String)>,
    /// The namespace local for an `import * as` statement, if present.
    pub namespace: Option<String>,
    /// Source position of the module specifier string.
    pub pos: Pos,
}

/// One monomorphized Q35 runtime-to-script worker entry adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct WorkerEntry {
    /// Checker-assigned declaration symbol of a module-level script function.
    pub function: Symbol,
    /// Parent-to-worker message class.
    pub input: ClassId,
    /// Worker-to-parent message class.
    pub output: ClassId,
}

/// Stable index into [`Module::foreign_mirrors`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ForeignMirrorId(pub usize);

/// One ingested C-header mirror that contributes foreign functions.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ForeignMirror {
    /// Ambient source name used in diagnostics.
    pub source_name: String,
    /// Basename written by the host in a C `#include`.
    pub include: String,
}

/// Typed C spelling attached directly to the boundary type occurrence that
/// absorbed it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ForeignTypeProvenance {
    /// The adjacent halves of a struct pair (compiler.md §325 rule 8).
    PairOrder {
        /// True when the pointer precedes its count.
        pointer_first: bool,
        /// True when C cannot write the elements.
        element_const: bool,
    },
    /// A by-value C `(pointer, count)` descriptor mapped to a language array.
    Descriptor {
        /// C descriptor struct name used by a compound literal.
        aggregate: String,
        /// C element type name used by a mutable element-pointer cast.
        element: String,
        /// True when the descriptor's element pointer is const.
        element_const: bool,
    },
    /// Two adjacent C parameters `size_t <n>Count, [const] E* <n>` mapped
    /// to one language array parameter (§27/§34).
    ScalarPair {
        /// C element spelling used for the emitted-C pointer cast.
        element: String,
        /// True when the C element pointer is const (input direction).
        element_const: bool,
    },
    /// A by-value length-carrying C string view mapped to `string`.
    StringView {
        /// C string-view struct name used by a compound literal.
        aggregate: String,
    },
    /// A C function-pointer typedef attached to a mirrored struct field.
    Callback {
        /// C typedef name used to cast the runtime callback trampoline.
        typedef_name: String,
        /// Host string-view spelling (§298 rule 1).
        host_view: String,
        /// Host pointer and length member names (§298 rule 2).
        view_members: [String; 2],
    },
    /// The C pointer of a struct-pointer parameter, of a struct-pointer
    /// member, or of the elements of a pair member of structs is `const`
    /// (the `@subscript-c-parameter` and `@subscript-c-member` records,
    /// `specs/blocks/compiler.md` §187 rule 7): C only reads the target, so
    /// the call does not write its scratch copy back. A pointer with no
    /// record is not `const`.
    ConstPointer,
}

/// A foreign function declared by an ambient C-header mirror
/// (`declare function`, §12.2). It is neither a script [`Function`] nor a
/// hardcoded [`AmbientFn`]: it names a C-ABI callee resolved at link
/// time, with a mapped boundary signature and no in-language body.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ForeignFn {
    /// Selected C result spelling for a host completion source.
    pub completion_result: Option<String>,
    /// C symbol name (also the in-language call name).
    pub name: String,
    /// Parameters, in order, with their mapped boundary types.
    pub params: Vec<Param>,
    /// Return type (a mapped boundary type or `void`).
    pub ret: Type,
    /// Mirror whose header declares this C symbol.
    pub mirror: ForeignMirrorId,
    /// Position of the `declare function` in the mirror.
    pub pos: Pos,
}

/// A class definition.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ClassDef {
    /// Program-unique, module-qualified class identity assigned by the checker
    /// (compiler.md §125 rule 2, §131 rule 3).
    pub symbol: Symbol,
    /// Source name; monomorphized instances use `Name<args>` spelling.
    pub name: String,
    /// True for `@ValueType class` (C-layout, copy semantics — C2).
    pub is_value: bool,
    /// The explicit value-class alignment and its decorator position.
    pub alignment_override: Option<AlignmentOverride>,
    /// True for a literal-constructible `@Descriptor` reference class
    /// (Q33). Descriptor classes have fields only; object literals lower
    /// through [`ExprKind::DescriptorLit`].
    pub is_descriptor: bool,
    /// True for a mirror-ingested boundary struct (a `declare class` in a
    /// `.d.ts`, §12.2): a C-layout value type whose constructor has no
    /// in-language body. `new` initializes its fields positionally from
    /// the constructor arguments (arg `i` → field `i`), applying the
    /// boundary coercions at each field (the chain-slot address-of for a
    /// `Struct | null` field). Always `false` for ordinary value classes,
    /// which carry a real [`ClassDef::ctor`].
    pub is_boundary: bool,
    /// C header identity supplied by the boundary mirror.
    pub boundary_header: Option<String>,
    /// The lifetime of the callback registrations this boundary class
    /// creates (§111 rule 2). The checker sets it from the mirror's
    /// `@subscript-c-callback-lifetime` record. Every other class carries
    /// [`CallbackLifetime::Context`].
    pub callback_lifetime: CallbackLifetime,
    /// Declared fields, in declaration order (C layout order).
    pub fields: Vec<Field>,
    /// The constructor, when declared.
    pub ctor: Option<Function>,
    /// Methods, in declaration order.
    pub methods: Vec<Function>,
    /// The class index signature that rewrites indexed access to `get` and `set` calls.
    pub index_signature: Option<IndexSignature>,
    /// Position of the declaration.
    pub pos: Pos,
}

/// An explicit alignment on an `@ValueType` value class.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AlignmentOverride {
    /// The requested alignment in bytes.
    pub value: u32,
    /// Position of the decorator that requests the alignment.
    pub pos: Pos,
}

/// The accessor types for one class index signature.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct IndexSignature {
    /// The required index type. This type is `i32` or `u32`.
    pub index_ty: Type,
    /// The element type that `get` returns and `set` accepts.
    pub element_ty: Type,
    /// True when the signature does not permit indexed writes.
    pub readonly: bool,
}

/// One declared field of a class.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Field {
    /// Whether the source declaration proves non-null without type parameters (§162 rule 3a).
    pub written_non_null: bool,
    /// Field name.
    pub name: String,
    /// Resolved field type.
    pub ty: Type,
    /// True when this is a Q33 descriptor field spelled `name?: T = expr`.
    /// For every other field this is false.
    pub is_defaulted: bool,
    /// True when this is a descriptor field spelled `name?: A` (§43), where
    /// `A` is a Q32 string-literal union alias. Omission stores the reserved
    /// absent discriminant instead of evaluating a default.
    pub is_absence_capable: bool,
    /// Field initializer, when present.
    pub init: Option<Expr>,
    /// C typedef attached to a mirrored callback field, when present.
    pub foreign_provenance: Option<ForeignTypeProvenance>,
    /// Position of the field declaration.
    pub pos: Pos,
}

/// A numeric enum definition.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct EnumDef {
    /// Enum name.
    pub name: String,
    /// Members with their constant values, in declaration order.
    pub members: Vec<(String, i64)>,
    /// Position of the declaration.
    pub pos: Pos,
}

/// A nominal closed set of string literals (Q32).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct StringAliasDef {
    /// Source-level alias name.
    pub name: String,
    /// Member spellings in declaration/discriminant order.
    pub members: Vec<String>,
    /// Per-member C-boundary values for a `CEnum` alias (§50.1), in the
    /// same declaration order. `None` identifies a plain Q32 alias.
    pub wire_values: Option<Vec<i32>>,
    /// Position of the alias declaration.
    pub pos: Pos,
}

/// A module-level variable.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Global {
    /// Program-unique declaration symbol assigned by the checker (compiler.md §125).
    pub symbol: Symbol,
    /// Variable name.
    pub name: String,
    /// Resolved type.
    pub ty: Type,
    /// True for `let`, false for `const`.
    pub mutable: bool,
    /// Checked initializer.
    pub init: Expr,
    /// Number of checked top-level statements that run before this initializer.
    pub initializer_index: usize,
    /// Position of the declaration.
    pub pos: Pos,
}

/// A checked function (free function, constructor, or method).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Function {
    /// Position source of this function (§426 rule 1).
    pub position_source: PositionSource,
    /// Program-unique symbol for a free function; members use their class identity.
    pub symbol: Symbol,
    /// Checker-synthesized helper without a reload slot (compiler.md §119).
    pub synthesized_helper: bool,
    /// Source name; monomorphized instances use `name<args>` spelling.
    pub name: String,
    /// True when declared `export`. The signature determines host-entry eligibility.
    pub exported: bool,
    /// True for `function*` coroutines (C8).
    pub is_generator: bool,
    /// True for a poll-driven async function or reference-class instance
    /// method (§26, §37). `ret` is the fulfilled value type inside the
    /// source-level `Promise<ret>` view.
    pub is_async: bool,
    /// Parameters, in order.
    pub params: Vec<Param>,
    /// Return type. For a generator this is `Generator<Y>` where `Y` is
    /// the yield type; `yield` expressions inside the body have type `Y`.
    pub ret: Type,
    /// Checked body statements.
    pub body: Vec<Stmt>,
    /// Whether a call to this function can leave an exception pending
    /// (`compiler.md` §115.6 rule 3). One HIR pass derives it after the
    /// check; every engine reads it. It is false for an `async` function
    /// and a generator, whose bodies convert an exception into a trap
    /// (§115.4 items 2 and 3).
    pub can_raise: bool,
    /// Position of the declaration.
    pub pos: Pos,
}

/// One binding that no assignment changes, copied by value into a closure
/// environment (compiler.md §371 rule 3).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Capture {
    /// Captured local name. The reserved name `this` identifies a lexical receiver.
    pub name: String,
    /// Resolved type stored in the environment.
    pub ty: Type,
    /// The environment holds the address of the frame slot of the binding,
    /// not a copy of its value (compiler.md §374 rule 7).
    pub by_reference: bool,
    /// The lambda holds a write site of the binding (compiler.md §377 rule
    /// 7). Each consumer that ends a narrowing fact at the lambda reads it.
    /// A capture by value is always `false`: a binding with a write site in
    /// the lambda is not captured by value. The lowering does not read it.
    pub writes: bool,
}

/// A checked expression: kind, resolved type, TS position.
#[derive(Clone)]
#[non_exhaustive]
pub struct Expr {
    /// End offset of the source expression (§452 rule 6a).
    pub(crate) source_end: u32,
    /// Checker-owned work that must finish before the HIR leaves the checker.
    pub(crate) pending_work: Option<usize>,
    /// Expression payload.
    pub kind: ExprKind,
    /// Resolved type. Where flow narrowing applies (C7), this is the
    /// narrowed type, not the declared one.
    pub ty: Type,
    /// Position of the expression.
    pub pos: Pos,
}

/// One immediate node below an HIR expression or statement.
#[derive(Debug, Clone, Copy)]
pub enum HirChild<'a> {
    /// An expression child.
    Expr(&'a Expr),
    /// A statement child.
    Stmt(&'a Stmt),
}

/// One mutable immediate node below an HIR expression or statement.
#[derive(Debug)]
pub(crate) enum HirChildMut<'a> {
    /// An expression child.
    Expr(&'a mut Expr),
    /// A statement child.
    Stmt(&'a mut Stmt),
}

/// Closed set of sites that copy or consume a counted async owner (§70.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsyncCopySite {
    /// A local or global binding stores the value.
    Binding,
    /// An assignment stores the value.
    Assignment,
    /// An array literal stores one element.
    ArrayElement,
    /// An array spread literal stores one element or source array.
    SpreadElement,
    /// A call stores one argument in its parameter.
    CallArgument,
    /// A return stores the value in its caller-owned result.
    Return,
    /// A fused `for…of` binding stores the current element.
    ForOfBinding,
    /// A conditional stores one arm in its result.
    ConditionalResult,
    /// A statement consumes and discards a fresh result.
    DiscardedResult,
}

/// One fault point carried by typed HIR.
///
/// The variants describe the guard and its operand roles; a lowering
/// combines a site with values it has already materialized. In particular,
/// a lowering must never satisfy a site's operands by re-emitting an HIR
/// expression. This enum deliberately is exhaustive across crates: adding a
/// variant must make both lowering matches fail to compile until they state
/// how the new site is handled.
#[derive(Debug, Clone, PartialEq)]
pub enum TrapSite {
    /// A runtime allocation whose failure leaves the Context trapped.
    Allocation {
        /// Position passed to the allocating runtime operation.
        pos: Pos,
    },
    /// Unwind after a call that can leave the Context trapped.
    Call {
        /// Position of the call.
        pos: Pos,
    },
    /// A raise site: the preceding call can leave an exception pending
    /// (`compiler.md` §115.6 rules 2 and 3). The lowering gives it a
    /// handler edge.
    Raise {
        /// Position of the call.
        pos: Pos,
    },
    /// A reached `unreachable()` call statement traps unconditionally.
    Unreachable {
        /// Position of the call.
        pos: Pos,
    },
    /// The materialized integer divisor must be nonzero.
    DivisionByZero {
        /// Position of the division or remainder.
        pos: Pos,
    },
    /// Bounds-checked read through a materialized array handle/base and
    /// index.
    IndexRead {
        /// Position of the index expression.
        pos: Pos,
    },
    /// Bounds-checked write through a materialized array handle/base and
    /// index.
    IndexWrite {
        /// Position of the assignment target.
        pos: Pos,
    },
    /// A finished generator value read traps when the zero of `T` is not a value of `T` (compiler.md §145).
    GeneratorDoneValue {
        /// Position of the value read.
        pos: Pos,
    },
    /// Reference narrowing requires a non-null materialized pointer.
    NullNarrowing {
        /// Position of the `as` expression.
        pos: Pos,
    },
    /// Reference narrowing requires the materialized allocation's class id
    /// to match `class`.
    ClassMismatch {
        /// Required reference class.
        class: ClassId,
        /// Position of the `as` expression.
        pos: Pos,
    },
    /// Q6's dev-tier-only allocation-lifetime validation.
    ///
    /// The releasing C tier intentionally has no corresponding check
    /// (`compiler.md` §8.1b), but it must still match this explicit site.
    DevOnlyLifetime {
        /// The receiver or argument whose allocation is read.
        operand: LifetimeOperand,
        /// Position of the access.
        pos: Pos,
    },
    /// Development-tier release validation (compiler.md §120.1 rule 3b).
    DevOnlyRelease {
        /// The argument whose allocation is released.
        operand: LifetimeOperand,
        /// Position of the release call.
        pos: Pos,
    },
    /// Reload-mode-only coroutine epoch validation.
    ///
    /// A shipped C body cannot become stale because it has no body-swap
    /// mode; both lowerings still match the site explicitly.
    DevReloadOnlyStaleCoroutine {
        /// Position of the generator `.next()` call.
        pos: Pos,
    },
    /// A C-entered wire-alias value must be a declared member value.
    WireEnumValue {
        /// Wire-mapped alias whose table is used at the crossing.
        alias: crate::types::StringAliasId,
        /// Position of the foreign call.
        pos: Pos,
    },
}

/// Unary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnOp {
    /// Numeric negation.
    Neg,
    /// Boolean not.
    Not,
    /// Bitwise complement (integers; true 64-bit on `i64`/`u64` — Q18).
    BitNot,
}

/// Binary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BinOp {
    /// Addition (numeric, or string concatenation — Q5).
    Add,
    /// Subtraction.
    Sub,
    /// Multiplication.
    Mul,
    /// Division (integer division on integer types, C semantics).
    Div,
    /// Remainder.
    Rem,
    /// Strict equality `===` (by content for strings — Q5).
    Eq,
    /// Strict inequality `!==`.
    Ne,
    /// Equality by string content; each operand is a `string`, a
    /// `string | null`, or `null` (§218.1 rule 2).
    StrEq,
    /// Inequality by string content (§218.1 rule 2).
    StrNe,
    /// Less than.
    Lt,
    /// Less than or equal.
    Le,
    /// Greater than.
    Gt,
    /// Greater than or equal.
    Ge,
    /// Logical and (booleans, short-circuit).
    And,
    /// Logical or (booleans, short-circuit).
    Or,
    /// Bitwise and (Q18).
    BitAnd,
    /// Bitwise or (Q18).
    BitOr,
    /// Bitwise xor (Q18).
    BitXor,
    /// Left shift (Q18).
    Shl,
    /// Sign-propagating right shift (Q18).
    Shr,
    /// Zero-fill right shift (Q18).
    UShr,
}

/// Ambient prelude functions and namespace members (Q6, Q7, Q12, §42.2);
/// their signatures are hardcoded in the checker, not parsed from
/// `.d.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AmbientFn {
    /// `print(message: string): void`.
    Print,
    /// `unreachable(): never`, legal only as a call statement.
    Unreachable,
    /// `Context.collect(): void`.
    Collect,
    /// `Context.free(value: object): void`.
    UnsafeDelete,
}

/// Typed `Context` storage-byte operations (stdlib.md §18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ContextBytesFn {
    /// `Context.bytesOf<T>(value): u8[]`.
    BytesOf,
    /// `Context.bytesInto<T>(value, target, offset): void`.
    BytesInto,
    /// `Context.fromBytes<T>(bytes, offset): T`.
    FromBytes,
}

/// The marshaling kind of an array element type (stdlib.md §9): what
/// the runtime needs to (a) compare two elements under `===` semantics
/// and (b) pass one element by value to a script callback. The byte
/// width completes the picture and comes from each tier's own element
/// size, so a type whose width differs between tiers (`boolean`) stays
/// correct on both.
///
/// The `u32` codes are an ABI contract with the runtime's `arrops`
/// module (`ElemKind`); a codegen test asserts the two tables agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ArrElemKind {
    /// Bitwise integer equality at the element width; passed in a
    /// zero-extending integer register. Covers unsigned sized integers,
    /// `boolean`, and reference handles (identity).
    Int,
    /// Bitwise integer equality at the element width; passed in a
    /// sign-extending integer register. Covers signed sized integers,
    /// enums, string-literal aliases, and `Date` (millis).
    SignedInt,
    /// IEEE `f32` equality (`NaN` never equal); float register.
    F32,
    /// IEEE `f64` equality; float register.
    F64,
    /// IEEE binary16 equality after widening through the shared runtime;
    /// raw bits cross callback boundaries in a 16-bit integer register.
    F16,
    /// String handle: content equality; integer (pointer) register.
    Str,
}

/// The Q14 formatting kind of a `join` element (stdlib.md §9): selects
/// the runtime `fmt_*` family member. `None` for element types that are
/// not interpolatable (`Date` — Q20 — and references), which the
/// checker rejects.
///
/// The `u32` codes are an ABI contract with the runtime's `arrops`
/// module (`FmtKind`); a codegen test asserts the two tables agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ArrFmtKind {
    /// `i8` decimal.
    I8,
    /// `u8` decimal.
    U8,
    /// `i16` decimal.
    I16,
    /// `u16` decimal.
    U16,
    /// `i32` decimal (also enums, which are `i32`-valued).
    I32,
    /// `u32` decimal.
    U32,
    /// `i64` decimal.
    I64,
    /// `u64` decimal.
    U64,
    /// `f32` shortest round-trip.
    F32,
    /// `f64` shortest round-trip.
    F64,
    /// Binary16 widened through the shared runtime, then formatted by the
    /// `f64` Q14 implementation.
    F16,
    /// `true` / `false`.
    Bool,
    /// String elements pass through unformatted.
    Str,
}

/// The declaration facts of a named lambda call (compiler.md §288 rule 2).
#[derive(Debug, Clone, PartialEq)]
pub struct LambdaDefaults {
    /// Identity used to share lowered default functions.
    pub id: LambdaId,
}

/// What a call dispatches to.
#[derive(Debug, Clone, PartialEq)]
pub enum Callee {
    /// A standard operation completed by a Context provider.
    Standard(StandardHostOperation),
    /// A module function by its checker-assigned declaration symbol.
    Func(Symbol),
    /// A foreign C-ABI function declared by an ambient mirror (§12.2);
    /// carries the symbol name. Both tiers lower the call to an imported
    /// C symbol.
    Foreign(String),
    /// An ambient prelude function.
    Ambient(AmbientFn),
    /// A typed Context storage-byte operation and its concrete storage type.
    ContextBytes {
        /// The storage-byte operation.
        function: ContextBytesFn,
        /// The explicit concrete type argument.
        ty: Type,
    },
    /// A `Math.<fn>` ambient-namespace intrinsic (stdlib.md §1).
    Math(MathFn),
    /// A `Number` or parsing intrinsic (stdlib.md §11, Q25/Q26).
    /// Receiver methods carry their receiver as the first argument.
    Num(NumFn),
    /// A `Date` intrinsic (stdlib.md §3): `new Date(ms)`, the `Date.UTC`
    /// / `Date.now` statics, the UTC accessors, and `toISOString`. For
    /// the instance operations the receiver is the first argument.
    Date(DateFn),
    /// One internal leaf of a checker-generated `JSON.stringify<T>` or
    /// `JSON.parse<T>` helper graph (stdlib.md §13, Q28).
    Json(JsonFn),
    /// Error formatting and URI text operations (stdlib.md §19).
    Text(TextFn),
    /// A `String` method intrinsic (stdlib.md §8, Q21). The receiver is
    /// the first argument; optional arguments were normalized at check
    /// time, so the arity is `1 + f.params().len()` exactly.
    Str(StrFn),
    /// A regular-expression intrinsic (stdlib.md §15, Q31).
    Regex(RegexFn),
    /// An `Array` method intrinsic (stdlib.md §9, Q22). The receiver is
    /// the first argument; optional arguments were normalized at check
    /// time (`join` separator, `slice`/`fill` range). For `reduce` the
    /// argument order is `[receiver, callback, init]`.
    Arr(ArrFn),
    /// A `Map<K, V>` operation intrinsic (stdlib.md §10, Q24).
    Map(MapFn),
    /// A `Set<K>` operation intrinsic (stdlib.md §10, Q24).
    Set(SetFn),
    /// A Q35 worker or channel-endpoint intrinsic.
    Worker(WorkerFn),
    /// A direct member call with the current group environment (§293, §284).
    LambdaSelf {
        /// Source spelling of a self-call (§284 rule 1).
        name: std::sync::Arc<String>,
        /// The checker identity of the target member.
        id: LambdaId,
        /// The signature decided before the body check.
        signature: crate::types::FuncType,
        /// Whether the target member creates an async frame.
        is_async: bool,
        /// Defaults selected by the checker for omitted arguments (§288).
        defaults: Option<LambdaDefaults>,
    },
    /// A named const lambda call with omitted arguments (compiler.md §288).
    NamedLambda {
        /// The closure value evaluated before the arguments.
        value: Box<Expr>,
        /// Declaration defaults selected for this call.
        defaults: LambdaDefaults,
    },
    /// A function-typed value (function pointer or local lambda).
    Value(Box<Expr>),
    /// A method on a receiver: class methods, and the built-in members
    /// `push`/`pop` (arrays), `slice` (strings), `next` (generators).
    Method {
        /// Receiver expression.
        recv: Box<Expr>,
        /// Method declaration symbol within the receiver class. For a
        /// built-in member, the full text is the member name.
        name: Symbol,
    },
}

impl Callee {
    /// Checked defaults selected at a named lambda call (compiler.md §288).
    pub fn lambda_defaults(&self) -> Option<&LambdaDefaults> {
        match self {
            Self::NamedLambda { defaults, .. }
            | Self::LambdaSelf {
                defaults: Some(defaults),
                ..
            } => Some(defaults),
            _ => None,
        }
    }

    /// Whether this callee contributes a `TrapSite::Call`.
    ///
    /// Kept private so `Expr::trap_sites_with_lookup` is the only backend-visible
    /// answer to which checks an operation carries.
    fn has_call_site(&self) -> bool {
        match self {
            Callee::Standard(_)
            | Callee::Func(_)
            | Callee::Value(_)
            | Callee::NamedLambda { .. }
            | Callee::LambdaSelf { .. }
            | Callee::Method { .. }
            | Callee::Foreign(_) => true,
            Callee::Ambient(f) => f.can_trap(),
            Callee::ContextBytes { .. } => true,
            Callee::Math(f) => f.can_trap(),
            Callee::Num(f) => f.takes_pos_id(),
            Callee::Date(f) => f.can_trap(),
            Callee::Json(f) => f.can_trap(),
            Callee::Text(_) => true,
            Callee::Str(f) => f.takes_pos_id(),
            Callee::Regex(f) => f.can_trap(),
            Callee::Arr(f) => f.can_trap(),
            Callee::Map(f) => f.can_trap(),
            Callee::Set(f) => f.can_trap(),
            Callee::Worker(_) => true,
        }
    }
}

/// The effect of an operation on the elements of a dynamic array
/// (compiler.md §221.1 rule 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ElementMove {
    /// The array has more elements, and each index keeps its element.
    Growth,
    /// A removal, a permutation, or a prepend: an index stops naming its element.
    Rearrangement,
}

impl BuiltinMethod {
    /// The source spelling and the effect of a built-in method that can change
    /// the storage or the position of an array element (compiler.md §221.1
    /// rule 2).
    #[must_use]
    pub fn element_move(self) -> Option<(&'static str, ElementMove)> {
        match self {
            Self::ArrayPush => Some(("push", ElementMove::Growth)),
            Self::ArrayClear => Some(("length = 0", ElementMove::Rearrangement)),
            Self::ArrayPop | Self::StringSlice | Self::GeneratorNext => None,
        }
    }
}

/// Returns the operation-table target and receiver type for a callee.
///
/// The receiver is present only when the operation uses method syntax and
/// must become the first execution operand.
#[must_use]
pub fn operation_signature_target(
    callee: &Callee,
) -> Option<(OperationSignatureTarget, Option<&Type>)> {
    let target = match callee {
        Callee::Ambient(function) => OperationSignatureTarget::Ambient(*function),
        Callee::ContextBytes { function, ty } => {
            OperationSignatureTarget::ContextBytes(*function, ty.clone())
        }
        Callee::Math(function) => OperationSignatureTarget::Math(*function),
        Callee::Num(function) => OperationSignatureTarget::Num(*function),
        Callee::Date(function) => OperationSignatureTarget::Date(*function),
        Callee::Json(function) => OperationSignatureTarget::Json(*function),
        Callee::Text(function) => OperationSignatureTarget::Text(*function),
        Callee::Str(function) => OperationSignatureTarget::Str(*function),
        Callee::Regex(function) => OperationSignatureTarget::Regex(*function),
        Callee::Arr(function) => OperationSignatureTarget::Arr(*function),
        Callee::Map(function) => OperationSignatureTarget::Map(*function),
        Callee::Set(function) => OperationSignatureTarget::Set(*function),
        Callee::Worker(function) => OperationSignatureTarget::Worker(*function),
        Callee::Method { recv, name } => {
            let method = match (&recv.ty, name.full_text()) {
                (Type::Array(_), "push") => BuiltinMethod::ArrayPush,
                (Type::Array(_), "pop") => BuiltinMethod::ArrayPop,
                (Type::Array(_), "[[array_clear]]") => BuiltinMethod::ArrayClear,
                (Type::Str, "slice") => BuiltinMethod::StringSlice,
                (Type::Generator(_), "next") => BuiltinMethod::GeneratorNext,
                _ => return None,
            };
            return Some((
                OperationSignatureTarget::BuiltinMethod(method),
                Some(&recv.ty),
            ));
        }
        Callee::Standard(_)
        | Callee::Func(_)
        | Callee::Foreign(_)
        | Callee::Value(_)
        | Callee::NamedLambda { .. }
        | Callee::LambdaSelf { .. } => return None,
    };
    Some((target, None))
}

/// Q35 worker/channel operations lowered onto the runtime worker C API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WorkerFn {
    /// `Worker.spawn(entry)`; indexes [`Module::worker_entries`].
    Spawn(usize),
    /// Parent-side `Worker.post(message)`.
    Post,
    /// Parent-side non-blocking `Worker.poll()`.
    Poll,
    /// Parent-side `Worker.close()`.
    Close,
    /// Parent-side blocking `Worker.join()`.
    Join,
    /// Worker-side blocking `Inbox.wait()`.
    InboxWait,
    /// Worker-side non-blocking `Inbox.poll()`.
    InboxPoll,
    /// Worker-side `Outbox.post(message)`.
    OutboxPost,
    /// Parent-side `Worker.receive()`; returns an owned task handle
    /// (`compiler.md` §349 rule 1).
    Receive,
}

/// One interpolation segment of a template literal.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum TplPart {
    /// Literal text.
    Text(String),
    /// Interpolated expression (numeric, boolean, string, or enum;
    /// formatting per Q14).
    Expr(Expr),
}

/// Expression payloads.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    /// Integer literal (value fits the expression's sized integer type).
    Int(i64),
    /// Float literal.
    Float(f64),
    /// Boolean literal.
    Bool(bool),
    /// String literal.
    Str(String),
    /// `null` literal.
    Null,
    /// `this` inside a constructor or method.
    This,
    /// Local name, storage type, and a written annotation without type parameters (§124, §162 rule 3a).
    Local(String, Type, bool),
    /// A global symbol and its shared-storage flag (§304, §322). Const globals and static readonly fields are not shared.
    Global(Symbol, bool),
    /// A function declaration symbol used as a value (non-capturing — C5).
    FuncRef(Symbol),
    /// An enum member, e.g. `Status.Complete`.
    EnumMember {
        /// The enum.
        id: EnumId,
        /// Member name.
        member: String,
        /// Constant member value.
        value: i64,
    },
    /// Unary operation.
    Unary {
        /// Operator.
        op: UnOp,
        /// Operand.
        operand: Box<Expr>,
    },
    /// Binary operation.
    Binary {
        /// Operator.
        op: BinOp,
        /// Left operand.
        left: Box<Expr>,
        /// Right operand.
        right: Box<Expr>,
    },
    /// A test of a string-alias value against its reserved absence marker.
    AbsenceTest {
        /// The absence-capable value.
        value: Box<Expr>,
        /// True for `!= undefined` or `!== undefined`; false for `== undefined` or `=== undefined`.
        negated: bool,
    },
    /// Assignment (plain or compound). The target is a `Local`, `Global`,
    /// `Field`, or `Index` expression.
    Assign {
        /// Prefix or postfix for an update; `None` for an assignment.
        update: Option<UpdateKind>,
        /// Compound arithmetic operator, `None` for plain `=`.
        op: Option<BinOp>,
        /// Assignment target.
        target: Box<Expr>,
        /// Assigned value.
        value: Box<Expr>,
    },
    /// Explicit checked conversion `x as T` (C3); the target type is the
    /// expression's `ty`.
    Cast(Box<Expr>),
    /// Heap copy for a nullable value (§409).
    BoxValue(Box<Expr>),
    /// Function/method call.
    Call {
        /// Binding names written by this called lambda (compiler.md §387 rule 7).
        reference_writes: Vec<String>,
        /// Allocate a separate box for each filled element (§409).
        box_fill: bool,
        /// Empty removal behavior, decided before spelling erasure.
        empty_removal: EmptyRemoval,
        /// Dispatch target.
        callee: Callee,
        /// Arguments, in order.
        args: Vec<Expr>,
    },
    /// `new C(...)` construction.
    New {
        /// Constructed class.
        class: ClassId,
        /// Constructor arguments.
        args: Vec<Expr>,
    },
    /// Q33 descriptor construction from a contextually typed object
    /// literal. `fields` is in class declaration order; `None` means the
    /// declared default is evaluated for this construction.
    DescriptorLit {
        /// Constructed descriptor class.
        class: ClassId,
        /// Explicit values or omitted-default markers, one per field.
        fields: Vec<Option<Expr>>,
    },
    /// Zero storage for a local without a source initializer (§158).
    Unassigned,
    /// Checker-internal zero value used by typed JSON.parse construction.
    Zero,
    /// Checker-internal raw allocation of a reference class, bypassing
    /// field initializers and its source constructor.
    RawNew {
        /// Allocated reference class.
        class: ClassId,
    },
    /// Field access `obj.name` (classes and the `IterResult` shape).
    Field {
        /// Receiver.
        obj: Box<Expr>,
        /// Field name.
        name: String,
    },
    /// `length` of an array, `FixedArray`, or string.
    Length(Box<Expr>),
    /// Index access `obj[i]`.
    Index {
        /// Indexed array.
        obj: Box<Expr>,
        /// Index expression (`i32`).
        index: Box<Expr>,
        /// Integer literal or const-binding identity for diagnostic facts (§163).
        element_key: Option<String>,
        /// Whether HIR's shared interval pass retained the bounds check.
        ///
        /// Dynamic arrays always retain it. A `FixedArray` access may set
        /// this false only when the index is proven in range.
        checked: bool,
    },
    /// Array literal; the expression type says whether it constructs a
    /// dynamic array or a `FixedArray` (Q3).
    ArrayLit(Vec<Expr>),
    /// Dynamic array literal containing at least one spread operand
    /// (stdlib.md §14.4). The result is always a fresh `T[]`.
    ArraySpreadLit(Vec<ArrayLitElem>),
    /// Template literal (Q14 formatting at runtime).
    Template(Vec<TplPart>),
    /// A member value uses its group's current environment (§293 rule 3).
    LambdaMember(LambdaId),
    /// A lambda with a null, stack, or owned environment (§293, C5, §274).
    Lambda {
        /// True for a called lambda whose literal ends no fact (§387 rule 7).
        called: bool,
        /// The first member identifies the shared environment (§293).
        group: Option<LambdaId>,
        /// The checker-assigned code identity (§293).
        id: LambdaId,
        /// Parameters.
        params: Vec<Param>,
        /// Whether this lambda has an async body.
        is_async: bool,
        /// Whether each evaluation allocates an environment object that
        /// owns the captures (`compiler.md` §181 rule 2). The checker sets
        /// it for every async arrow and for a synchronous lambda that is a
        /// direct callback of `then`, `catch`, or `finally` (§186 rule 4).
        /// It also sets it when a synchronous capture escapes (§274 rule 1).
        /// A lambda with no captures allocates nothing.
        owns_environment: bool,
        /// Fulfilled body result; the expression type carries the callable result.
        ret: Type,
        /// Body statements (an expression body becomes a single
        /// `return`).
        body: Vec<Stmt>,
        /// Captured `const` locals and their resolved storage types,
        /// empty when non-capturing.
        captures: Vec<Capture>,
        /// Whether the body can leave an exception pending
        /// (`compiler.md` §115.6 rule 3). The check derives it after the
        /// function facts; the lowering reads it.
        can_raise: bool,
    },
    /// `yield` inside a generator (C8).
    Yield(Option<Box<Expr>>),
    /// `await Context.suspend()` inside an async function (Q34).
    AsyncSuspend,
    /// A direct async call in await position (§26, §37). The result type is
    /// the callee's fulfilled value type; no Promise value exists in HIR.
    AsyncCall {
        /// Direct free-function or reference-class method target.
        callee: AsyncCallee,
        /// Explicit arguments evaluated after a method receiver and before
        /// the callee frame is created.
        args: Vec<Expr>,
    },
    /// Creates a held async frame handle without polling it (§70).
    AsyncHandleCreate {
        /// Direct free-function or reference-class method target.
        callee: AsyncCallee,
        /// Explicit arguments evaluated before the callee frame is created.
        args: Vec<Expr>,
        /// Checker-local obligation joined through copies and storage.
        origin: u32,
    },
    /// One runtime task-group operation (§170). Join carries a must-await origin.
    TaskGroup {
        /// The runtime operation.
        operation: TaskGroupOperation,
        /// Receiver and task in source order.
        args: Vec<Expr>,
        /// Creation or join obligation.
        origin: Option<u32>,
    },
    /// Creates an aggregate handle from an input-array snapshot (§166, §350).
    AsyncAll {
        /// `Promise.all` or `Promise.race`.
        mode: AsyncAggregate,
        /// The input array, evaluated once at the call.
        jobs: Box<Expr>,
        /// Function-local must-await obligation identity.
        origin: u32,
    },
    /// Polls a previously created async handle and yields its cached result.
    AsyncHandleAwait(Box<Expr>),
    /// Transfers a held async handle through a synchronous call boundary,
    /// carrying the caller's must-await obligation.
    AsyncHandleTransfer {
        /// The synchronously returned handle or handle array.
        value: Box<Expr>,
        /// Function-local must-await obligation identity.
        origin: u32,
    },
    /// Conditional expression `c ? a : b`.
    Cond {
        /// Condition (boolean).
        cond: Box<Expr>,
        /// Value when true.
        then: Box<Expr>,
        /// Value when false.
        els: Box<Expr>,
    },
    /// Runs statements, then returns the value (compiler.md §439 rule 1).
    Prefix {
        /// Statements that precede the value.
        statements: Vec<Stmt>,
        /// The result.
        value: Box<Expr>,
    },
    /// Runs `effects` in order, then `value`, which gives the type (compiler.md §201.1 rule 4a).
    Seq {
        /// Effects, in evaluation order; each result is discarded.
        effects: Vec<Expr>,
        /// The result.
        value: Box<Expr>,
    },
}

/// Target of a direct async call in await position (§26, §37).
///
/// Keeping the method receiver inside the target makes its source-order
/// relationship to the explicit arguments structural: it is evaluated once,
/// before `ExprKind::AsyncCall::args`, and becomes the first payload slot of
/// the callee frame.
#[derive(Debug, Clone, PartialEq)]
pub enum AsyncCallee {
    /// A module async function by its declaration symbol.
    Function(Symbol),
    /// An async instance method on a plain reference class.
    Method {
        /// Declaring/receiver class.
        class: ClassId,
        /// Receiver expression, evaluated exactly once before arguments.
        receiver: Box<Expr>,
        /// Method declaration symbol within `class`.
        name: Symbol,
    },
}

/// One element of a dynamic array literal containing spread.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ArrayLitElem {
    /// Convert each spread element to the result representation (§409, §433 rule 7).
    pub box_value: bool,
    /// Checked value or container operand.
    pub expr: Expr,
    /// `None` for an ordinary element; otherwise the fused storage
    /// traversal used to append this operand.
    pub spread: Option<SpreadKind>,
}

/// Closed set of array-literal spread traversals (stdlib.md §14.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpreadKind {
    /// Dynamic-array values.
    Array,
    /// Fixed-array values.
    FixedArray,
    /// Set values.
    SetValues,
    /// String code points.
    StringCodePoints,
}

/// Whether two element types share the null representation (§433 rule 7).
#[must_use]
pub fn same_null_representation(source: &Type, target: &Type) -> bool {
    nullable_alias::representation(source) == nullable_alias::representation(target)
}

#[cfg(test)]
mod tests;

/// The value that a numeric update returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum UpdateKind {
    /// Return the value after the update.
    Prefix,
    /// Return the value before the update.
    Postfix,
}

/// Operations on a task group with one lexical owner (§170).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TaskGroupOperation {
    /// Create one open group.
    Create,
    /// Transfer one task count to the group.
    Add,
    /// Close the group and create its join handle.
    Join,
    /// End the declaring scope.
    Release,
}

/// The aggregate that one input-array snapshot creates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AsyncAggregate {
    /// `Promise.all`: each value, in input sequence (§166).
    All,
    /// `Promise.race`: the first completion (§350 rule 3).
    Race,
}

/// Source of function positions (§426 rule 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PositionSource {
    /// Positions belong to this function.
    #[default]
    Own,
    /// Positions are supplied by the call.
    Caller,
}

impl Expr {
    pub(crate) fn never_key(&self) -> (Pos, u32) {
        (self.pos.clone(), self.source_end)
    }
}

// §452 rule 6a: source identity is checker metadata, not HIR semantics.
impl PartialEq for Expr {
    fn eq(&self, other: &Self) -> bool {
        self.pending_work == other.pending_work
            && self.kind == other.kind
            && self.ty == other.ty
            && self.pos == other.pos
    }
}
impl std::fmt::Debug for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Expr")
            .field("pending_work", &self.pending_work)
            .field("kind", &self.kind)
            .field("ty", &self.ty)
            .field("pos", &self.pos)
            .finish()
    }
}
