//! Ordered low-level IR shared by the development and shipping tiers.
//!
//! LIR is deliberately expression-free. Instructions consume only named
//! values or constants, and functions are graphs of basic blocks with one
//! terminator apiece. Source spellings are retained only as diagnostic
//! attributes; executable references use ids.

use crate::diag::Pos;
use crate::types::{CallbackLifetime, ClassId, EnumId, StringAliasId, Type};

mod allocation;

macro_rules! id_type {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u32);
    };
}

id_type!(MethodId, "Module-unique method or constructor id.");
id_type!(FunctionId, "Module-unique executable function id.");
id_type!(ForeignFunctionId, "Module-unique foreign function id.");
id_type!(GlobalId, "Module-unique global id.");
id_type!(FieldId, "Module-unique class-field id.");
id_type!(LocalId, "Function-local storage id.");
id_type!(BlockId, "Function-local basic-block id.");
id_type!(ValueId, "Function-local SSA value id.");

/// One completely lowered checked module.
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    /// Checked host names and their resolved implementations.
    pub host_entries: Vec<HostEntry>,
    /// Executable program entry, absent for host-callable entryless modules.
    pub entry: Option<FunctionId>,
    /// Exported zero-parameter async functions that the standard runner starts.
    pub async_roots: Vec<FunctionId>,
    /// Class declarations in [`ClassId`] order.
    pub classes: Vec<Class>,
    /// Numeric enum declarations in [`EnumId`] order.
    pub enums: Vec<Enum>,
    /// String-alias declarations in [`StringAliasId`] order.
    pub string_aliases: Vec<StringAlias>,
    /// Module globals in [`GlobalId`] order.
    pub globals: Vec<Global>,
    /// Foreign declarations in [`ForeignFunctionId`] order.
    pub foreign_functions: Vec<ForeignFunction>,
    /// Every free, method, constructor, lambda, and synthetic function.
    pub functions: Vec<Function>,
    /// Worker adapters requested by checked worker-spawn sites.
    pub worker_entries: Vec<WorkerEntry>,
    /// Closed intrinsic and built-in operation/signature table.
    pub intrinsic_operations: Vec<IntrinsicOperation>,
    /// Optional synthetic module-initializer function.
    pub initializer: Option<FunctionId>,
}

/// One host entry after declaration symbols resolve to function ids.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct HostEntry {
    /// Public export name.
    pub name: String,
    /// Implementation function id.
    pub target: FunctionId,
    /// Checker-owned boundary signature.
    pub signature: crate::hir::HostSignature,
    /// Position of the exposing export.
    pub pos: Pos,
}

impl HostEntry {
    /// Resolves a checked host entry to its LIR implementation id.
    #[must_use]
    pub fn from_checked(entry: &crate::hir::HostEntry, target: FunctionId) -> Self {
        Self {
            name: entry.name.clone(),
            target,
            signature: entry.signature.clone(),
            pos: entry.pos.clone(),
        }
    }
}

/// One LIR class declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct Class {
    /// Stable class id, also used by [`Type::Class`].
    pub id: ClassId,
    /// Source spelling retained for diagnostics and reload keys only.
    pub source_name: String,
    /// Whether the class has C-layout copy semantics.
    pub is_value: bool,
    /// Whether object-literal descriptor construction is allowed.
    pub is_descriptor: bool,
    /// Whether the declaration came from a boundary mirror.
    pub is_boundary: bool,
    /// Whether the tiers copy the boundary storage without field conversion.
    pub copies_boundary_bytes: bool,
    /// C header identity supplied by the boundary mirror.
    pub boundary_header: Option<String>,
    /// Whether this boundary value class is an intrusive embedded header.
    pub is_embedded_header: bool,
    /// The lifetime of the callback registrations this boundary class
    /// creates (§111 rule 2). The lowering copies the HIR value; it never
    /// derives the lifetime from the source name.
    pub callback_lifetime: CallbackLifetime,
    /// Explicit alignment, when declared.
    pub alignment: Option<u32>,
    /// Fields in declaration order.
    pub fields: Vec<Field>,
    /// Counted field byte offsets and recursive release actions after type substitution.
    pub field_releases: Vec<(u32, CountAction)>,
    /// Constructor method, when declared.
    pub constructor: Option<Method>,
    /// Methods in declaration order.
    pub methods: Vec<Method>,
    /// Optional indexed-access contract.
    pub index_signature: Option<IndexSignature>,
    /// Declaration position.
    pub pos: Pos,
}

/// One indexed-access contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexSignature {
    /// Accepted index type.
    pub index_type: Type,
    /// Element type.
    pub element_type: Type,
    /// Whether indexed writes are forbidden.
    pub readonly: bool,
}

/// One class field.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// Module-unique field id.
    pub id: FieldId,
    /// Source spelling retained as an attribute.
    pub source_name: String,
    /// Stored type.
    pub ty: Type,
    /// Whether omission evaluates a checked default.
    pub is_defaulted: bool,
    /// Whether omission stores the alias absence discriminant.
    pub is_absence_capable: bool,
    /// Foreign boundary spelling, when one was absorbed by the checker.
    pub foreign_provenance: Option<ForeignTypeProvenance>,
    /// Declaration position.
    pub pos: Pos,
}

/// A method entity and its executable function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Method {
    /// Module-unique method id.
    pub id: MethodId,
    /// Executable body id.
    pub function: FunctionId,
    /// Source spelling retained as an attribute.
    pub source_name: String,
}

/// One numeric enum.
#[derive(Debug, Clone, PartialEq)]
pub struct Enum {
    /// Stable enum id.
    pub id: EnumId,
    /// Source spelling retained as an attribute.
    pub source_name: String,
    /// Declaration-ordered member spellings and values.
    pub members: Vec<(String, i64)>,
    /// Declaration position.
    pub pos: Pos,
}

/// One nominal string-literal union.
#[derive(Debug, Clone, PartialEq)]
pub struct StringAlias {
    /// Stable alias id.
    pub id: StringAliasId,
    /// Source spelling retained as an attribute.
    pub source_name: String,
    /// Declaration-ordered member spellings.
    pub members: Vec<String>,
    /// Boundary wire values, when this is a wire alias.
    pub wire_values: Option<Vec<i32>>,
    /// Reserved absence representation.
    pub absence_discriminant: i64,
    /// Declaration position.
    pub pos: Pos,
}

/// One module global.
#[derive(Debug, Clone, PartialEq)]
pub struct Global {
    /// Module-unique global id.
    pub id: GlobalId,
    /// Source spelling retained as an attribute.
    pub source_name: String,
    /// Stored type.
    pub ty: Type,
    /// Whether assignments are accepted.
    pub mutable: bool,
    /// Declaration position.
    pub pos: Pos,
}

/// Boundary type information attached to the exact occurrence that uses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForeignTypeProvenance {
    /// The adjacent halves of a struct pair (compiler.md §325 rule 8).
    PairOrder {
        /// True when the pointer precedes its count.
        pointer_first: bool,
        /// True when C cannot write the elements.
        element_const: bool,
    },
    /// Trailing by-value runtime host completion endpoint.
    CompletionEndpoint,
    /// A by-value descriptor aggregate.
    Descriptor {
        /// C aggregate spelling.
        aggregate: String,
        /// C element spelling.
        element: String,
        /// Whether the C element pointer is const.
        element_const: bool,
    },
    /// A scalar count followed by an element pointer.
    ScalarPair {
        /// C element spelling.
        element: String,
        /// Whether the C element pointer is const.
        element_const: bool,
    },
    /// A C string-view aggregate.
    StringView {
        /// C aggregate spelling.
        aggregate: String,
    },
    /// A callback typedef with its userdata position.
    Callback {
        /// C function-pointer typedef spelling.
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

/// One foreign C-ABI declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct ForeignFunction {
    /// C result spelling and script result type of a completion source.
    pub completion_result: Option<(String, Type)>,
    /// Module-unique id.
    pub id: ForeignFunctionId,
    /// Source/C spelling retained as an attribute and link key.
    pub source_name: String,
    /// Typed parameters.
    pub parameters: Vec<ForeignParameter>,
    /// Return type.
    pub return_type: Type,
    /// Exact header include spelling.
    pub include: String,
    /// Declaration position.
    pub pos: Pos,
}

/// One foreign parameter.
#[derive(Debug, Clone, PartialEq)]
pub struct ForeignParameter {
    /// Source spelling retained as an attribute.
    pub source_name: String,
    /// Boundary type.
    pub ty: Type,
    /// Absorbed C spelling, when present.
    pub foreign_provenance: Option<ForeignTypeProvenance>,
    /// Declaration position.
    pub pos: Pos,
}

/// One worker entry adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerEntry {
    /// Direct script function id.
    pub function: FunctionId,
    /// Parent-to-worker message class.
    pub input: ClassId,
    /// Worker-to-parent message class.
    pub output: ClassId,
}

/// One executable LIR function.
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    /// HIR symbol for reload identity (compiler.md §393 rule 2a).
    pub symbol: Option<crate::hir::Symbol>,
    /// Module-unique function id.
    pub id: FunctionId,
    /// Source spelling retained for diagnostics and reload keys only.
    pub source_name: String,
    /// Declaration/creation role.
    pub kind: FunctionKind,
    /// Shared local lambda environment identity (compiler.md §293).
    pub lambda_group: Option<FunctionId>,
    /// Whether this free function is host-exported.
    pub exported: bool,
    /// Whether this is a generator resume graph.
    pub is_generator: bool,
    /// Whether this is an async resume graph.
    pub is_async: bool,
    /// Ordered traps owned by creating this coroutine's suspended frame.
    pub creation_traps: Vec<Trap>,
    /// Ordered validation traps owned by the host-entry adapter.
    ///
    /// `None` means that this function has no host entry. `Some` can hold an
    /// empty list when the entry needs no parameter validation.
    pub host_entry_traps: Option<Vec<Trap>>,
    /// Whether a call to this function can leave an exception pending.
    /// In a reload build, every function carries `true` (`compiler.md` §121.1 rule 3).
    /// Without reload, the lowering copies the HIR fact (`compiler.md` §115.6 rule 3).
    /// In that case, an `async` function carries the fact of its body: its
    /// propagate exit completes its handle, and an `await` raises it (§116.1
    /// rules 1 and 2). A generator body carries `false`: its propagate exit
    /// is its own boundary (§115.4 item 3).
    pub can_raise: bool,
    /// Typed parameters; each parameter value is a definition.
    pub parameters: Vec<Parameter>,
    /// Language return type.
    pub return_type: Type,
    /// Every named local storage entity.
    pub locals: Vec<Local>,
    /// Every named value entity.
    pub values: Vec<Value>,
    /// The lowering's single graph liveness result and value-version origins.
    pub liveness: Liveness,
    /// Basic blocks in id order.
    pub blocks: Vec<BasicBlock>,
    /// Entry block.
    pub entry: BlockId,
    /// Declaration or literal position.
    pub pos: Pos,
}

/// The one fixed-point liveness result retained for all LIR consumers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Liveness {
    /// Values live at each block entry, in [`BlockId`] order.
    pub live_ins: Vec<Vec<ValueId>>,
    /// Original logical value for each SSA version, in [`ValueId`] order.
    pub value_origins: Vec<ValueId>,
    /// Counted frame owners at creation and each generator suspension.
    pub generator_cleanup: Vec<GeneratorCleanup>,
    /// Close paths and independently derived lexical finalizers per yield.
    pub generator_close: Vec<GeneratorClose>,
}

/// The close continuation at one generator suspension.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct GeneratorClose {
    /// The yield block.
    pub suspension: BlockId,
    /// The close branch after restored suspension values.
    pub continuation: BlockId,
    /// Lexical finalizer positions, innermost first, derived from HIR.
    pub finalizers: Vec<Pos>,
}

impl GeneratorClose {
    /// Creates a per-suspension close description.
    #[must_use]
    pub fn new(suspension: BlockId, continuation: BlockId, finalizers: Vec<Pos>) -> Self {
        Self {
            suspension,
            continuation,
            finalizers,
        }
    }
}

/// The counted owners at one generator state.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct GeneratorCleanup {
    /// The suspension block; `None` identifies the start state.
    pub suspension: Option<BlockId>,
    /// Each entry releases one count. Duplicate values keep their multiplicity.
    pub owners: Vec<ValueId>,
}

impl GeneratorCleanup {
    /// Creates the release description for one generator state.
    #[must_use]
    pub fn new(suspension: Option<BlockId>, owners: Vec<ValueId>) -> Self {
        Self { suspension, owners }
    }
}

/// The source role of an executable function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FunctionKind {
    /// Module-level source function.
    Free,
    /// Checker-synthesized helper without a reload slot (compiler.md §119).
    SynthesizedHelper,
    /// Class constructor.
    Constructor {
        /// Owning class.
        class: ClassId,
        /// Constructor entity.
        method: MethodId,
    },
    /// Class method.
    Method {
        /// Owning class.
        class: ClassId,
        /// Method entity.
        method: MethodId,
    },
    /// Lambda body.
    Lambda,
    /// Module initialization graph.
    ModuleInitializer,
}

/// One function parameter definition.
#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    /// Backing storage, present only when the parameter's address is taken.
    pub storage: Option<LocalId>,
    /// Entry-defined value id.
    pub value: ValueId,
    /// Source spelling retained as an attribute.
    pub source_name: String,
    /// Parameter role.
    pub kind: ParameterKind,
    /// Declaration position.
    pub pos: Pos,
}

/// How a parameter enters a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterKind {
    /// Explicit source parameter.
    Explicit,
    /// Method or constructor receiver.
    Receiver,
    /// Value copied into a lambda environment.
    Capture,
    /// Owned reference environment of a lambda (`compiler.md` §181 rule 2,
    /// §186 rule 4). An async frame roots it for its complete lifetime.
    OwnedEnvironment,
}

/// One local storage entity.
#[derive(Debug, Clone, PartialEq)]
pub struct Local {
    /// Function-local id.
    pub id: LocalId,
    /// Source spelling retained as an attribute.
    pub source_name: String,
    /// Stored type.
    pub ty: ValueType,
    /// Whether source assignments are accepted.
    pub mutable: bool,
    /// Storage lifetime selected by the HIR-to-LIR lowering.
    pub storage: LocalStorageClass,
    /// Declaration position.
    pub pos: Pos,
}

/// The activation component that owns one local storage entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalStorageClass {
    /// Storage exists only for one uninterrupted function activation.
    Activation,
    /// Storage exists in the coroutine frame through function completion.
    Frame,
}

/// One value entity. Its definition is named separately by a parameter,
/// block parameter, or instruction result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Value {
    /// Function-local id.
    pub id: ValueId,
    /// Exact value type.
    pub ty: ValueType,
    /// Whether this value is a fresh async handle or handle-array owner.
    pub fresh_owner: bool,
    /// Optional diagnostic source name; temporaries carry `None`.
    pub source_name: Option<String>,
}

/// Types admitted by LIR values and locals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueType {
    /// An ordinary language value.
    Data(Type),
    /// An addressable language value.
    Address(AddressType),
    /// A fused for-of traversal cursor.
    Iterator(IteratorType),
}

/// Address value metadata used by the invalidation verifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddressType {
    /// Value stored at the address.
    pub pointee: Type,
    /// Array value whose storage owns this address: a dynamic array, whose
    /// storage can move, or a fixed-array value, which stays live until the
    /// last read of the address.
    pub array_base: Option<ValueId>,
}

/// Type of a fused iteration cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IteratorType {
    /// Traversal operation.
    pub kind: ForOfKind,
    /// Bound element type.
    pub element: Type,
}

/// The completion that enters a finalizer (§180).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinalizerCompletion {
    /// Continue after the cleanup scope.
    FallThrough,
    /// Return the evaluated operand, or void.
    Return,
    /// Restore the saved object, report text, and last-throw position.
    Throw,
    /// Leave the selected control.
    Break(BlockId),
    /// Advance the selected loop.
    Continue(BlockId),
}

/// One basic block. Instructions cannot be terminators, and the terminator
/// field is mandatory, so the representation admits exactly one terminator.
#[derive(Debug, Clone, PartialEq)]
pub struct BasicBlock {
    /// Function-local block id.
    pub id: BlockId,
    /// Optional diagnostic source name.
    pub source_name: Option<String>,
    /// Values defined at block entry.
    pub parameters: Vec<ValueId>,
    /// Ordered non-terminating instructions.
    pub instructions: Vec<Instruction>,
    /// The block's sole terminator.
    pub terminator: Terminator,
}

impl BasicBlock {
    /// Returns every successor block id: the handler edge of each raise
    /// site in instruction order, then the terminator's successors in edge
    /// order (`compiler.md` §115.6 rule 2).
    ///
    /// A handler edge leaves its block after the raise site. Every graph
    /// pass reads the block's successors here, so none can miss the edge.
    #[must_use]
    pub fn successors(&self) -> Vec<BlockId> {
        self.instructions
            .iter()
            .filter_map(Instruction::handler)
            .chain(self.terminator.successors())
            .collect()
    }
}

impl Instruction {
    /// The raise edge of this instruction, when it is a raise site.
    #[must_use]
    pub fn raise_edge(&self) -> Option<&RaiseEdge> {
        self.traps.iter().find_map(|trap| match &trap.kind {
            TrapKind::Raise(edge) => Some(edge),
            _ => None,
        })
    }

    /// The handler block of this raise site, when a handler encloses it.
    #[must_use]
    pub fn handler(&self) -> Option<BlockId> {
        match self.raise_edge() {
            Some(RaiseEdge::Handler(block)) => Some(*block),
            Some(RaiseEdge::Propagate) | None => None,
        }
    }
}

/// One ordered instruction.
#[derive(Debug, Clone, PartialEq)]
pub struct Instruction {
    /// Value defined by this instruction, when any.
    pub result: Option<ValueId>,
    /// Closed operation code.
    pub kind: InstructionKind,
    /// Internal count action for a bulk operation or completion read (§171).
    pub count_action: Option<CountAction>,
    /// Flat operands in evaluation order.
    pub operands: Vec<Operand>,
    /// Dynamic-array values whose storage can move after the operands are
    /// consumed and before the following instruction.
    pub invalidates: Vec<ValueId>,
    /// Ordered semantic trap sites owned by the operation.
    pub traps: Vec<Trap>,
    /// Source position of the operation.
    pub pos: Pos,
}

/// The release description that an operation uses for its count actions.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CountAction {
    /// The operation has no counted elements or result.
    Uncounted,
    /// End the Map or Set visit, then release its container count, if any (§271 rule 2).
    // Map and Set storage is Context-owned; neither type holds a recursive count.
    AssocIterator,
    /// The operation acquires or releases values with this recursive shape.
    Counted(crate::types::CountedType),
}

impl CountAction {
    /// Derives the action from the complete owner type (§271 rule 7).
    pub fn for_value_type(ty: &ValueType) -> Self {
        match ty {
            ValueType::Data(ty) => Self::for_type(ty),
            ValueType::Iterator(cursor)
                if matches!(
                    cursor.kind,
                    ForOfKind::MapKeys | ForOfKind::MapValues | ForOfKind::SetValues
                ) =>
            {
                Self::AssocIterator
            }
            _ => Self::Uncounted,
        }
    }

    /// Derives the action for an element or completion result type.
    pub fn for_type(ty: &Type) -> Self {
        ty.counted_type().map_or(Self::Uncounted, Self::Counted)
    }

    /// Returns the storage type of the release description.
    /// A handle's fulfilled type does not affect its storage or count action.
    pub fn release_type(&self) -> Option<Type> {
        fn storage(shape: &crate::types::CountedType) -> Type {
            use crate::types::CountedType as C;
            match shape {
                C::Handle => Type::AsyncHandle(Box::new(Type::Void)),
                C::Generator => Type::Generator(Box::new(Type::Void)),
                C::Array(child) => Type::Array(Box::new(storage(child))),
                C::FixedArray(child, count) => Type::FixedArray(Box::new(storage(child)), *count),
                C::IterResult(child) => Type::IterResult(Box::new(storage(child))),
            }
        }
        match self {
            Self::Uncounted | Self::AssocIterator => None,
            Self::Counted(shape) => Some(storage(shape)),
        }
    }
}

/// Source of a nullable-to-value conversion (compiler.md §124).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NarrowOrigin {
    /// A field or module-global read.
    SharedRead,
    /// A local value, including a const copy.
    Local,
}

/// The operation that receives a newly created completion endpoint.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostCompletionTarget {
    /// A bound C function with a trailing endpoint parameter.
    Foreign(ForeignFunctionId),
    /// A standard operation completed by a Context provider.
    Standard(crate::hir::StandardHostOperation),
}

/// Closed instruction set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstructionKind {
    /// Materialize an otherwise-inline operand as a named value.
    Copy,
    /// Materialize a string literal.
    StringLiteral(String),
    /// Intern the member spelling of an alias (section 259).
    AliasString(crate::StringAliasId),
    /// Read one local.
    LoadLocal(LocalId),
    /// Write one local.
    StoreLocal(LocalId),
    /// Take stable local storage's address.
    AddressOfLocal(LocalId),
    /// Read one global.
    LoadGlobal(GlobalId),
    /// Write one global.
    StoreGlobal(GlobalId),
    /// Take stable global storage's address.
    AddressOfGlobal(GlobalId),
    /// Materialize a direct function value.
    FunctionRef(FunctionId),
    /// Apply a unary operator.
    Unary(UnaryOp),
    /// Apply a binary operator.
    Binary(BinaryOp),
    /// Apply an explicit typed conversion.
    Cast,
    /// Apply a checker-approved implicit assignment/call conversion.
    Coerce,
    /// Read a `string | null` operand of a content comparison as a string
    /// handle, which can be null (§218.1 rule 2). The result goes only
    /// to `Binary(Eq)` or `Binary(Ne)`, and the string compare accepts null.
    StringOperand,
    /// Convert a nullable value to its non-null value or boundary address.
    NarrowNonNull(NarrowOrigin),
    /// Allocate zeroed class storage.
    AllocateClass(ClassId),
    /// Allocate a managed box and copy one value into its payload.
    ///
    /// `payload` equals the result's class for an ordinary box. For an
    /// embedded header, it names the enclosing extension class instead.
    BoxValue {
        /// Class whose complete layout and class id the box stores.
        payload: ClassId,
    },
    /// Box the complete extension behind an embedded boundary header (§33.5).
    BoxEmbeddedHeader {
        /// Complete extension layout.
        payload: ClassId,
    },
    /// Take a temporary aggregate's address.
    AddressOfValue,
    /// Address one field.
    AddressOfField(FieldRef),
    /// Address one indexed element.
    AddressOfIndex {
        /// Whether a bounds guard is required.
        checked: bool,
    },
    /// Read through an address.
    LoadAddress,
    /// Write through an address.
    StoreAddress,
    /// Read an aggregate/reference field without exposing an address.
    LoadField(FieldRef),
    /// Read array/fixed-array/string length.
    Length,
    /// Construct a non-spread array literal.
    ArrayLiteral,
    /// Allocate an empty dynamic array with the supplied element capacity.
    ArrayWithCapacity,
    /// Construct an array literal with per-operand spread modes.
    ArraySpreadLiteral(Vec<Option<SpreadKind>>),
    /// Construct a `Set` from one fused source traversal.
    SetFromSource(SpreadKind),
    /// Construct a shallow Map copy in insertion order (stdlib.md §10.9).
    MapFromSource,
    /// Format and concatenate a template literal.
    Template(Vec<TemplatePart>),
    /// Construct a function value and its capture environment.
    MakeClosure(FunctionId),
    /// Invoke a resolved call target. A foreign call derives its C arguments
    /// from these managed operands within this operation (compiler.md §323 rule 3).
    /// Their storage stays rooted until this operation returns (§323 rule 1).
    Call(CallTarget),
    /// Create an async handle and run its child to its first await or return.
    /// The caller does not suspend, and the child becomes no runnable job here.
    /// The handle keeps its owner and caches a completed result for later awaits.
    /// A body trap stops the caller at this call, with the callee's position.
    AsyncHandleCreate(CallTarget),
    /// Creates an aggregate over one handle array. Its result is `Promise<T[]>` (§166).
    AsyncAll,
    /// Creates a race over one handle array. Its result is `Promise<T>`, and an
    /// empty array traps at the call (§350 rules 1 and 7).
    AsyncRace,
    /// Create a host source and call its C function with the endpoint.
    HostCompletion {
        /// Checked completion target.
        target: HostCompletionTarget,
        /// Target-layout result payload size.
        result_size: u64,
        /// Result kind: value=0, void=1, string=2, bytes=3 (§184).
        result_kind: u32,
        /// Error payload size, class id, kind/name/message offsets, and kind tag.
        error_metadata: [u64; 6],
    },
    /// Runtime group operation; release marks the lexical exit (§170).
    TaskGroup(crate::hir::TaskGroupOperation),
    /// Increment one async frame's non-atomic owner count.
    /// An optional result carries the acquired fresh owner.
    AsyncHandleRetain,
    /// Decrement one async frame's owner count and free it at zero. Its
    /// `Call` trap stops at a frame that holds an unobserved exception
    /// (§116.1 rule 4).
    AsyncHandleRelease,
    /// Acquire one counted array or inline aggregate owner (§171).
    /// An optional result carries the acquired fresh owner.
    AsyncHandleArrayRetain,
    /// Release one counted array or inline aggregate owner. Its `Call`
    /// trap stops as `AsyncHandleRelease` stops (§116.1 rule 4).
    AsyncHandleArrayRelease,
    /// Create a fused iteration cursor with its source-selected bound.
    IteratorCreate {
        /// Storage traversal operation.
        kind: ForOfKind,
        /// Bound rule selected by the source spelling.
        bound: IteratorBoundKind,
    },
    /// Test a fused cursor without advancing it.
    IteratorHasNext,
    /// Read the element at the current traversal state.
    IteratorValue,
    /// Read the fixed traversal bound captured at creation.
    IteratorBound,
    /// Advance a traversal and produce its next cursor state.
    IteratorAdvance,
    /// Checker-internal typed zero.
    Zero,
    /// `throw`: record operand zero, an Error object, as the pending
    /// exception. Operands one and two are its `name` and `message`. The
    /// instruction's `Raise` trap names its handler edge (§115.2).
    Throw,
    /// Take the pending exception at the start of a handler block and
    /// clear the word. The result is the Error object (§115.3 rule 6).
    CatchEntry,
    /// Set the pending exception aside at the start of a handler block and
    /// clear the word. The exception keeps its object, text, and position
    /// (§115.5 rule 7).
    ExceptionPark,
    /// Make the exception that the last park set aside pending again. The
    /// instruction's `Raise` trap names its handler edge (§115.5 rule 7).
    ExceptionResume,
    /// Read the pending exception report into a frame-owned string value.
    ExceptionMessage,
    /// Read the pending exception's last-throw position.
    ExceptionPosition,
    /// Restore an exception from its object, report, and position operands.
    ExceptionRestore,
    /// Enter a finalizer with its explicit completion and payload operands.
    FinalizerEnter(Option<FinalizerCompletion>),
    /// Resumes the close continuation of a generator holder.
    GeneratorClose,
    /// Reads whether this generator invocation closes its suspension.
    GeneratorIsClosing,
    /// Identifies a lexical finalizer on a generator close path.
    GeneratorFinalizer(Pos),
    /// The raise site of an `await` (§116.1 rule 2). It is the first
    /// instruction of the resume successor of an `AsyncCall` or
    /// `AsyncHandle` suspension. For a handle that completed with an
    /// exception, the resume made that exception pending, and the
    /// instruction's `Raise` trap names its handler edge. It has no
    /// operand and no result. It also carries the completion count action.
    /// A completion that cannot raise has no trap sites.
    AwaitRaise,
    /// A collection poll (`compiler.md` §342 rules 7 and 9). It has no
    /// operand, no result, and no trap site. If the pending flag of the
    /// Context is set, it runs one automatic collection. It cannot allocate.
    CollectionPoll,
}

impl InstructionKind {
    /// Reports whether this instruction kind can produce a fresh async owner.
    pub fn produces_fresh_async_owner(&self) -> bool {
        matches!(
            self,
            Self::IteratorCreate { .. }
                | Self::ArrayLiteral
                | Self::ArrayWithCapacity
                | Self::ArraySpreadLiteral(_)
                | Self::Call(_)
                | Self::TaskGroup(crate::hir::TaskGroupOperation::Join)
                | Self::HostCompletion { .. }
                | Self::AsyncAll
                | Self::AsyncRace
                | Self::AsyncHandleCreate(_)
                | Self::AsyncHandleRetain
                | Self::AsyncHandleArrayRetain
        )
    }
}

/// A class field or a built-in aggregate field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldRef {
    /// Declared class field.
    Class(FieldId),
    /// `IterResult.done`.
    IterDone,
    /// `IterResult.value`.
    IterValue,
}

/// One template instruction segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplatePart {
    /// Literal bytes.
    Text(String),
    /// Index into the instruction's operand list.
    Operand {
        /// Index into the instruction's operand list.
        index: u32,
        /// Formatting operation selected by HIR lowering.
        format: FormatKind,
    },
}

/// One template-interpolation formatting operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatKind {
    /// Signed narrow, `i32`, or enum formatting.
    I32,
    /// Unsigned narrow or `u32` formatting.
    U32,
    /// `i64` or `Date` formatting.
    I64,
    /// `u64` formatting.
    U64,
    /// Binary16 formatting through an exact widening.
    F16,
    /// Binary32 formatting.
    F32,
    /// Binary64 formatting.
    F64,
    /// Boolean formatting.
    Bool,
    /// An existing string value.
    Str,
    /// A nominal string-alias member.
    StringAlias(StringAliasId),
}

impl FormatKind {
    /// Reports whether this formatter accepts `ty`.
    #[must_use]
    pub fn accepts(&self, ty: &Type) -> bool {
        match self {
            Self::I32 => matches!(ty, Type::I8 | Type::I16 | Type::I32 | Type::Enum(_)),
            Self::U32 => matches!(ty, Type::U8 | Type::U16 | Type::U32),
            Self::I64 => matches!(ty, Type::I64 | Type::Date),
            Self::U64 => *ty == Type::U64,
            Self::F16 => *ty == Type::F16,
            Self::F32 => *ty == Type::F32,
            Self::F64 => *ty == Type::F64,
            Self::Bool => *ty == Type::Bool,
            Self::Str => *ty == Type::Str,
            Self::StringAlias(alias) => ty == &Type::StringAlias(*alias),
        }
    }
}

/// A resolved call target. Declared functions carry their complete typed
/// calling contract here; intrinsic and built-in targets use the module's
/// checker-derived signature table instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallTarget {
    /// Executable target identity.
    pub kind: CallTargetKind,
    /// Flat operand types for declared targets, including a receiver or
    /// indirect callee when applicable. Empty for intrinsics and built-ins.
    pub parameter_types: Vec<ValueType>,
    /// Result type, absent for void calls.
    pub return_type: Option<ValueType>,
}

/// Closed call-target set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallTargetKind {
    /// Direct script function.
    Function(FunctionId),
    /// The running lambda, with its environment parameters before explicit arguments (§284).
    LambdaSelf(FunctionId),
    /// Direct lambda body with its callable environment as operand zero.
    StaticClosure(FunctionId),
    /// A default helper using the called lambda environment (§291 rule 1).
    ClosureDefault {
        /// Helper body.
        helper: FunctionId,
        /// Lambda whose environment layout the helper uses.
        lambda: FunctionId,
    },
    /// Direct class method or constructor.
    Method(MethodId),
    /// Foreign C-ABI function.
    Foreign(ForeignFunctionId),
    /// A function value supplied as operand zero.
    Indirect,
    /// Checker/runtime intrinsic.
    Intrinsic(Intrinsic),
    /// Built-in receiver method that is not a class method.
    BuiltinMethod(BuiltinMethod),
}

/// An intrinsic's stable family and operation number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intrinsic {
    /// Intrinsic family.
    pub family: IntrinsicFamily,
    /// Declaration-order operation code within the family.
    pub operation: u16,
    /// Explicit monomorphized type argument, when the operation has one.
    pub type_argument: Option<Type>,
    /// Worker-entry index for `Worker.spawn`, otherwise absent.
    pub worker_entry: Option<u32>,
}

/// One valid intrinsic operation. The table is part of LIR, so an operation
/// number never acquires meaning from the order of a Rust `ALL` array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntrinsicOperation {
    /// Intrinsic family.
    pub family: IntrinsicFamily,
    /// Family-local operation number used by call targets.
    pub operation: u16,
    /// Stable semantic variant name carried by LIR.
    pub semantic_name: String,
    /// Runtime C symbol for operations with one context-independent entry.
    pub runtime_symbol: Option<String>,
    /// Whether the operation can allocate in the Context (`compiler.md` §342 rule 10).
    pub can_allocate: bool,
    /// Shard of the checker-derived intrinsic and built-in signature table.
    pub signatures: Vec<CallSignature>,
}

impl IntrinsicOperation {
    /// Returns the operation's context-independent runtime C symbol.
    #[must_use]
    pub fn runtime_symbol(&self) -> Option<&str> {
        self.runtime_symbol.as_deref()
    }
}

/// One checker-derived intrinsic or built-in call signature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallSignature {
    /// Operation whose call contract this row declares.
    pub target: CallSignatureTarget,
    /// Operand types in execution order.
    pub parameter_types: Vec<ValueType>,
    /// Result type, absent for a void operation.
    pub return_type: Option<ValueType>,
}

/// An operation identity in the checker-derived call signature table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallSignatureTarget {
    /// Checker/runtime intrinsic.
    Intrinsic(Intrinsic),
    /// Built-in receiver method.
    BuiltinMethod(BuiltinMethod),
}

/// Closed intrinsic families.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntrinsicFamily {
    /// Ambient prelude functions.
    Ambient,
    /// Typed Context byte operations.
    ContextBytes,
    /// Math operations.
    Math,
    /// Number/formatting operations.
    Number,
    /// Date operations.
    Date,
    /// JSON helper leaves.
    Json,
    /// Error formatting and URI text operations.
    Text,
    /// String operations.
    String,
    /// Regular-expression operations.
    Regex,
    /// Dynamic-array operations.
    Array,
    /// Map operations.
    Map,
    /// Set operations.
    Set,
    /// Worker/channel operations.
    Worker,
}

/// Built-in receiver operations represented by HIR method syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinMethod {
    /// Dynamic-array `push`.
    ArrayPush,
    /// Dynamic-array `push` into capacity that the lowering reserved before
    /// a loop whose trip count cannot exceed it (`compiler.md` §342 rule 10b).
    ArrayPushReserved,
    /// Stores a kept element of an in-place `filter` at the loop's own
    /// count, into the buffer of the receiver, with no growth and no write
    /// of the length (`compiler.md` §359 rule 7). The operands are the
    /// array, the count, and the element.
    ArrayStoreKept,
    /// Ends an in-place `filter`: the array takes the count as its length,
    /// and each byte from the new length to the former length is zero
    /// (`compiler.md` §359 rule 8). The operands are the array and the
    /// count.
    ArrayTruncateKept,
    /// Dynamic-array `pop`.
    ArrayPop,
    /// Clears a dynamic array for a zero length store.
    ArrayClear,
    /// String `slice` method form.
    StringSlice,
    /// Generator `next`.
    GeneratorNext,
}

impl Module {
    /// Returns the table signatures for an intrinsic or built-in target.
    pub fn operation_signatures(
        &self,
        kind: &CallTargetKind,
    ) -> impl Iterator<Item = &CallSignature> {
        let target = match kind {
            CallTargetKind::Intrinsic(intrinsic) => {
                Some(CallSignatureTarget::Intrinsic(intrinsic.clone()))
            }
            CallTargetKind::BuiltinMethod(method) => {
                Some(CallSignatureTarget::BuiltinMethod(*method))
            }
            CallTargetKind::LambdaSelf(_)
            | CallTargetKind::Function(_)
            | CallTargetKind::StaticClosure(_)
            | CallTargetKind::ClosureDefault { .. }
            | CallTargetKind::Method(_)
            | CallTargetKind::Foreign(_)
            | CallTargetKind::Indirect => None,
        };
        self.intrinsic_operations
            .iter()
            .flat_map(|operation| &operation.signatures)
            .filter(move |signature| target.as_ref() == Some(&signature.target))
    }
}

/// A value use or typed constant.
#[derive(Debug, Clone, PartialEq)]
pub enum Operand {
    /// Named value use.
    Value(ValueId),
    /// Inline typed constant.
    Constant(Constant),
}

/// One typed inline constant.
#[derive(Debug, Clone, PartialEq)]
pub struct Constant {
    /// Constant's exact language type.
    pub ty: Type,
    /// Constant payload.
    pub kind: ConstantKind,
}

/// Constant payloads that do not allocate or nest expressions.
#[derive(Debug, Clone, PartialEq)]
pub enum ConstantKind {
    /// Sized integer, enum, date, or string-alias representation.
    Integer(i64),
    /// Floating-point bits, preserving NaN payloads and signed zero. For
    /// `f16`, these are the source `f64` bits consumed by the opaque
    /// round-to-binary16 operation.
    FloatBits(u64),
    /// Boolean value.
    Boolean(bool),
    /// Null reference.
    Null,
}

/// Unary operation codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    /// Numeric negation.
    Neg,
    /// Boolean negation.
    Not,
    /// Integer bitwise complement.
    BitNot,
}

/// Binary operation codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    /// Addition or string concatenation.
    Add,
    /// Subtraction.
    Sub,
    /// Multiplication.
    Mul,
    /// Division.
    Div,
    /// Remainder.
    Rem,
    /// Equality.
    Eq,
    /// Inequality.
    Ne,
    /// Less-than.
    Lt,
    /// Less-than-or-equal.
    Le,
    /// Greater-than.
    Gt,
    /// Greater-than-or-equal.
    Ge,
    /// Integer bitwise and.
    BitAnd,
    /// Integer bitwise or.
    BitOr,
    /// Integer bitwise xor.
    BitXor,
    /// Left shift.
    Shl,
    /// Arithmetic right shift.
    Shr,
    /// Logical right shift.
    UShr,
}

/// Fused for-of traversal kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForOfKind {
    /// Dynamic-array values.
    ArrayValues,
    /// Dynamic-array indices.
    ArrayKeys,
    /// Dynamic-array values from the initial last index to zero.
    ArrayValuesReverse,
    /// Dynamic-array indices from the initial last index to zero.
    ArrayKeysReverse,
    /// Map keys.
    MapKeys,
    /// Map values.
    MapValues,
    /// Set values.
    SetValues,
    /// UTF-8 code points.
    StringCodePoints,
}

/// Source-selected bound rule for one fused iteration cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IteratorBoundKind {
    /// Compare the cursor position with the container's current count.
    Live,
    /// Compare the cursor position with the count captured at creation.
    Fixed,
}

/// Array spread traversal kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// A block's sole control-flow terminator.
#[derive(Debug, Clone, PartialEq)]
pub enum Terminator {
    /// Unconditional branch.
    Branch(BlockTarget),
    /// Boolean conditional branch.
    ConditionalBranch {
        /// Boolean condition.
        condition: Operand,
        /// True edge.
        then_target: BlockTarget,
        /// False edge.
        else_target: BlockTarget,
    },
    /// Integer/enum/string-alias switch.
    Switch {
        /// Discriminant.
        value: Operand,
        /// Explicit case edges.
        arms: Vec<SwitchArm>,
        /// Default/no-match edge.
        default: BlockTarget,
    },
    /// Function return.
    Return {
        /// Optional returned value.
        value: Option<Operand>,
        /// Source position of the return operation.
        pos: Pos,
    },
    /// A control-flow successor that checked semantics prove unreachable.
    ///
    /// This is a structural terminator. It does not add a language trap site.
    Unreachable {
        /// Position of the proof-producing construct.
        pos: Pos,
    },
    /// Unconditional semantic trap.
    Trap(Trap),
    /// Coroutine suspension; resumption continues at a named block id.
    Suspend {
        /// Suspension operation.
        kind: SuspendKind,
        /// Source position of the suspension operation.
        pos: Pos,
        /// Resume successor.
        successor: BlockId,
        /// Optional value defined as the successor's first block parameter.
        resume_value: Option<ValueId>,
        /// Values supplied to the successor parameters after the optional
        /// resume value.
        arguments: Vec<Operand>,
        /// Each owned argument moves one count to its successor parameter.
        ownership: Vec<bool>,
        /// Dynamic-array values invalidated before suspension completes.
        invalidates: Vec<ValueId>,
        /// Ordered trap sites owned by starting/resuming the operation.
        traps: Vec<Trap>,
    },
}

impl Terminator {
    /// Returns every control-flow target in edge order.
    #[must_use]
    pub fn targets(&self) -> Vec<BlockTarget> {
        match self {
            Self::Branch(target) => vec![target.clone()],
            Self::ConditionalBranch {
                then_target,
                else_target,
                ..
            } => vec![then_target.clone(), else_target.clone()],
            Self::Switch { arms, default, .. } => arms
                .iter()
                .map(|arm| arm.target.clone())
                .chain(std::iter::once(default.clone()))
                .collect(),
            Self::Suspend {
                successor,
                arguments,
                ownership,
                ..
            } => vec![BlockTarget {
                block: *successor,
                arguments: arguments.clone(),
                ownership: ownership.clone(),
            }],
            Self::Return { .. } | Self::Unreachable { .. } | Self::Trap(_) => Vec::new(),
        }
    }

    /// Returns every successor block id in edge order.
    #[must_use]
    pub fn successors(&self) -> Vec<BlockId> {
        self.targets()
            .into_iter()
            .map(|target| target.block)
            .collect()
    }

    /// Returns every value that the terminator reads.
    ///
    /// Suspend invalidations name movable storage. The resume value is a
    /// definition. Neither is a read.
    #[must_use]
    pub fn value_uses(&self) -> Vec<ValueId> {
        let mut values = Vec::new();
        let mut push_operand = |operand: &Operand| {
            if let Operand::Value(value) = operand {
                values.push(*value);
            }
        };
        match self {
            Self::Branch(target) => target.arguments.iter().for_each(&mut push_operand),
            Self::ConditionalBranch {
                condition,
                then_target,
                else_target,
            } => {
                push_operand(condition);
                then_target.arguments.iter().for_each(&mut push_operand);
                else_target.arguments.iter().for_each(&mut push_operand);
            }
            Self::Switch {
                value,
                arms,
                default,
            } => {
                push_operand(value);
                for arm in arms {
                    arm.target.arguments.iter().for_each(&mut push_operand);
                }
                default.arguments.iter().for_each(&mut push_operand);
            }
            Self::Return { value, .. } => {
                if let Some(value) = value {
                    push_operand(value);
                }
            }
            Self::Suspend {
                kind, arguments, ..
            } => {
                arguments.iter().for_each(&mut push_operand);
                match kind {
                    SuspendKind::Yield(value) => values.extend(value),
                    SuspendKind::Async => {}
                    SuspendKind::AsyncCall { operands, .. } => {
                        values.extend(operands.iter().copied());
                    }
                    SuspendKind::AsyncHandle { handle, .. } => values.push(*handle),
                }
            }
            Self::Unreachable { .. } | Self::Trap(_) => {}
        }
        values
    }

    /// Replaces each read or invalidation value with the mapper's result.
    ///
    /// The resume value is a definition and is not mapped.
    pub fn map_values(&mut self, mut map: impl FnMut(ValueId) -> ValueId) {
        let map_operand = |operand: &mut Operand, map: &mut dyn FnMut(ValueId) -> ValueId| {
            if let Operand::Value(value) = operand {
                *value = map(*value);
            }
        };
        match self {
            Self::Branch(target) => {
                for operand in &mut target.arguments {
                    map_operand(operand, &mut map);
                }
            }
            Self::ConditionalBranch {
                condition,
                then_target,
                else_target,
            } => {
                map_operand(condition, &mut map);
                for operand in then_target
                    .arguments
                    .iter_mut()
                    .chain(&mut else_target.arguments)
                {
                    map_operand(operand, &mut map);
                }
            }
            Self::Switch {
                value,
                arms,
                default,
            } => {
                map_operand(value, &mut map);
                for arm in arms {
                    for operand in &mut arm.target.arguments {
                        map_operand(operand, &mut map);
                    }
                }
                for operand in &mut default.arguments {
                    map_operand(operand, &mut map);
                }
            }
            Self::Return { value, .. } => {
                if let Some(value) = value {
                    map_operand(value, &mut map);
                }
            }
            Self::Suspend {
                kind,
                arguments,
                invalidates,
                ..
            } => {
                for argument in arguments {
                    map_operand(argument, &mut map);
                }
                for value in invalidates {
                    *value = map(*value);
                }
                match kind {
                    SuspendKind::Yield(value) => {
                        if let Some(value) = value {
                            *value = map(*value);
                        }
                    }
                    SuspendKind::Async => {}
                    SuspendKind::AsyncCall { operands, .. } => {
                        for value in operands {
                            *value = map(*value);
                        }
                    }
                    SuspendKind::AsyncHandle { handle, .. } => *handle = map(*handle),
                }
            }
            Self::Unreachable { .. } | Self::Trap(_) => {}
        }
    }

    /// Returns the source position for a terminator that can own a trap site.
    #[must_use]
    pub fn trap_site_position(&self) -> Option<&Pos> {
        match self {
            Self::Return { pos, .. } | Self::Suspend { pos, .. } => Some(pos),
            Self::Trap(trap) => Some(&trap.pos),
            Self::Branch(_) | Self::ConditionalBranch { .. } | Self::Switch { .. } => None,
            Self::Unreachable { .. } => None,
        }
    }
}

/// A branch edge and its block-parameter arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockTarget {
    /// Destination block.
    pub block: BlockId,
    /// Values supplied to ordinary destination parameters.
    pub arguments: Vec<Operand>,
    /// Each owned argument moves one count to its destination parameter.
    pub ownership: Vec<bool>,
}

/// One switch case edge.
#[derive(Debug, Clone, PartialEq)]
pub struct SwitchArm {
    /// Constant case value.
    pub value: Constant,
    /// Destination block.
    pub target: BlockTarget,
}

/// Suspension operations.
///
/// Async suspensions follow the host-driven continuation protocol of
/// `compiler.md` §94.1, which §68.7.4 states for every consumer:
///
/// - Every await suspends its caller, a completed handle included.
/// - A suspension registers the suspending frame and then returns. It
///   never resumes another frame.
/// - The Context holds a FIFO ready queue of runnable continuations and a
///   registration-ordered list of frames that wait for a host checkpoint.
/// - A frame's completion moves the continuations registered on it to the
///   ready queue's tail, in registration order.
/// - A host checkpoint appends the whole pre-existing parked list after the
///   jobs that are already ready, then drains the ready queue to empty. A
///   frame parked during that drain waits for the next checkpoint.
/// - An ordinary call and an export kick never drain ready work.
/// - A resumed await reads the immutable cached completion. A resume
///   without that completion is an internal protocol defect.
/// - A completion is a value or an exception (§116.2 rule 1). The resume
///   of an exception completion makes the exception pending, and the
///   `AwaitRaise` instruction that starts the successor takes its edge.
///
/// Generator suspension keeps its own `.next()`-driven protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SuspendKind {
    /// Generator suspension. `None` carries no value and requires a
    /// generator of `void`. `Some` carries the yielded element.
    Yield(Option<ValueId>),
    /// Explicit async suspension: the frame waits for the next host
    /// checkpoint.
    Async,
    /// Direct awaited async call. The suspension creates the child and runs
    /// it to its first await or return, then registers the caller on that
    /// child's completion. It never resumes the child.
    AsyncCall {
        /// Resolved async target.
        target: CallTarget,
        /// Flat call operands.
        operands: Vec<ValueId>,
    },
    /// Await a previously created async handle. The suspension registers the
    /// caller on the handle's completion, and a completed handle places that
    /// registration at the ready queue's tail.
    AsyncHandle {
        /// The awaited handle value.
        handle: ValueId,
        /// Transfer the temporary handle count to the await registration.
        owned: bool,
    },
}

/// Where an exception goes from one raise site (`compiler.md` §115.6
/// rule 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RaiseEdge {
    /// The handler block of the nearest enclosing `try`. It has no block
    /// parameter and starts with a catch entry.
    Handler(BlockId),
    /// No handler encloses the site: the function leaves through its unwind
    /// exit, and the caller's raise site decides.
    Propagate,
}

/// One semantic trap point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trap {
    /// Trap/check operation.
    pub kind: TrapKind,
    /// Source position reported to the user.
    pub pos: Pos,
}

/// Closed trap/check set inherited from checker semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrapKind {
    /// Allocation failure.
    Allocation,
    /// A call left the Context trapped.
    Call,
    /// A raise site and its handler edge (`compiler.md` §115.6 rule 2).
    Raise(RaiseEdge),
    /// Reached source `unreachable()`.
    Unreachable,
    /// Integer divisor is zero.
    DivisionByZero,
    /// Bounds-checked index read.
    IndexRead,
    /// Bounds-checked index write.
    IndexWrite,
    /// A finished generator value read traps when the zero of `T` is not a value of `T` (compiler.md §145).
    GeneratorDoneValue,
    /// Failed null narrowing.
    NullNarrowing,
    /// A narrowed shared location is null (compiler.md §124).
    SharedNullNarrowing,
    /// Failed reference-class narrowing.
    ClassMismatch(ClassId),
    /// Development-tier allocation lifetime check.
    DevOnlyLifetime(usize),
    /// Development-tier release check for the named operand.
    DevOnlyRelease(usize),
    /// Reload-only stale coroutine check.
    DevReloadOnlyStaleCoroutine,
    /// Invalid C-entered wire alias value.
    WireEnumValue(StringAliasId),
    /// A dispose hook raised on an exception exit (`compiler.md` §115.5
    /// rule 2). Only a handler block that starts with a catch entry
    /// terminates with it.
    DisposeRaisedDuringExit,
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn pos() -> Pos {
        Pos::new("terminator.ts", 1, 1)
    }

    fn operand(value: u32) -> Operand {
        Operand::Value(ValueId(value))
    }

    fn target(block: u32, values: &[u32]) -> BlockTarget {
        BlockTarget {
            ownership: vec![false; values.len()],
            block: BlockId(block),
            arguments: values.iter().copied().map(operand).collect(),
        }
    }

    fn async_target() -> CallTarget {
        CallTarget {
            kind: CallTargetKind::Function(FunctionId(0)),
            parameter_types: Vec::new(),
            return_type: None,
        }
    }

    #[test]
    fn assoc_cursor_count_action_uses_the_value_type() {
        for kind in [
            ForOfKind::MapKeys,
            ForOfKind::MapValues,
            ForOfKind::SetValues,
        ] {
            let ty = ValueType::Iterator(IteratorType {
                kind,
                element: Type::I32,
            });
            assert_eq!(CountAction::for_value_type(&ty), CountAction::AssocIterator);
        }
        let array = ValueType::Iterator(IteratorType {
            kind: ForOfKind::ArrayValues,
            element: Type::I32,
        });
        assert_eq!(CountAction::for_value_type(&array), CountAction::Uncounted);
        assert!(!InstructionKind::IteratorAdvance.produces_fresh_async_owner());
    }

    #[test]
    fn fresh_async_owner_instruction_table_names_allocations_and_calls() {
        assert!(InstructionKind::AsyncHandleRetain.produces_fresh_async_owner());
        assert!(InstructionKind::AsyncHandleArrayRetain.produces_fresh_async_owner());
        assert!(InstructionKind::ArrayLiteral.produces_fresh_async_owner());
        assert!(InstructionKind::ArrayWithCapacity.produces_fresh_async_owner());
        assert!(InstructionKind::ArraySpreadLiteral(Vec::new()).produces_fresh_async_owner());
        assert!(InstructionKind::Call(async_target()).produces_fresh_async_owner());
        assert!(InstructionKind::AsyncHandleCreate(async_target()).produces_fresh_async_owner());
        assert!(!InstructionKind::Copy.produces_fresh_async_owner());
        // A `Set` key is a Q24 key kind, so a set construction never
        // produces an async owner.
        assert!(!InstructionKind::SetFromSource(SpreadKind::Array).produces_fresh_async_owner());
    }

    #[test]
    fn template_formats_accept_only_their_contract_types() {
        assert!(FormatKind::I32.accepts(&Type::I16));
        assert!(FormatKind::I32.accepts(&Type::Enum(EnumId(0))));
        assert!(
            FormatKind::StringAlias(StringAliasId(2)).accepts(&Type::StringAlias(StringAliasId(2)))
        );
        assert!(!FormatKind::StringAlias(StringAliasId(2))
            .accepts(&Type::StringAlias(StringAliasId(3))));
        assert!(!FormatKind::Str.accepts(&Type::Object));
    }

    #[test]
    fn intrinsic_operation_returns_its_carried_runtime_symbol() {
        let operation = IntrinsicOperation {
            family: IntrinsicFamily::Math,
            operation: 0,
            semantic_name: "Abs".to_string(),
            runtime_symbol: Some("subscript_rt_math_abs".to_string()),
            can_allocate: false,
            signatures: Vec::new(),
        };
        assert_eq!(operation.runtime_symbol(), Some("subscript_rt_math_abs"));
    }

    #[test]
    fn terminator_walks_yield_all_targets_and_read_values() {
        let cases = vec![
            (
                Terminator::Branch(target(1, &[0])),
                vec![target(1, &[0])],
                vec![0],
            ),
            (
                Terminator::ConditionalBranch {
                    condition: operand(1),
                    then_target: target(2, &[2]),
                    else_target: target(3, &[3]),
                },
                vec![target(2, &[2]), target(3, &[3])],
                vec![1, 2, 3],
            ),
            (
                Terminator::Switch {
                    value: operand(4),
                    arms: vec![
                        SwitchArm {
                            value: Constant {
                                ty: Type::I32,
                                kind: ConstantKind::Integer(0),
                            },
                            target: target(4, &[5]),
                        },
                        SwitchArm {
                            value: Constant {
                                ty: Type::I32,
                                kind: ConstantKind::Integer(1),
                            },
                            target: target(5, &[6]),
                        },
                    ],
                    default: target(6, &[7]),
                },
                vec![target(4, &[5]), target(5, &[6]), target(6, &[7])],
                vec![4, 5, 6, 7],
            ),
            (
                Terminator::Return {
                    value: Some(operand(8)),
                    pos: pos(),
                },
                Vec::new(),
                vec![8],
            ),
            (
                Terminator::Unreachable { pos: pos() },
                Vec::new(),
                Vec::new(),
            ),
            (
                Terminator::Trap(Trap {
                    kind: TrapKind::Unreachable,
                    pos: pos(),
                }),
                Vec::new(),
                Vec::new(),
            ),
            (
                Terminator::Suspend {
                    ownership: vec![false],
                    kind: SuspendKind::Yield(Some(ValueId(10))),
                    pos: pos(),
                    successor: BlockId(7),
                    resume_value: Some(ValueId(90)),
                    arguments: vec![operand(9)],
                    invalidates: vec![ValueId(91)],
                    traps: Vec::new(),
                },
                vec![target(7, &[9])],
                vec![9, 10],
            ),
            (
                Terminator::Suspend {
                    ownership: vec![false],
                    kind: SuspendKind::Async,
                    pos: pos(),
                    successor: BlockId(8),
                    resume_value: None,
                    arguments: vec![operand(11)],
                    invalidates: vec![ValueId(92)],
                    traps: Vec::new(),
                },
                vec![target(8, &[11])],
                vec![11],
            ),
            (
                Terminator::Suspend {
                    ownership: vec![false],
                    kind: SuspendKind::AsyncCall {
                        target: async_target(),
                        operands: vec![ValueId(13), ValueId(14)],
                    },
                    pos: pos(),
                    successor: BlockId(9),
                    resume_value: Some(ValueId(93)),
                    arguments: vec![operand(12)],
                    invalidates: vec![ValueId(94)],
                    traps: Vec::new(),
                },
                vec![target(9, &[12])],
                vec![12, 13, 14],
            ),
            (
                Terminator::Suspend {
                    ownership: vec![false],
                    kind: SuspendKind::AsyncHandle {
                        handle: ValueId(16),
                        owned: false,
                    },
                    pos: pos(),
                    successor: BlockId(10),
                    resume_value: Some(ValueId(95)),
                    arguments: vec![operand(15)],
                    invalidates: vec![ValueId(96)],
                    traps: Vec::new(),
                },
                vec![target(10, &[15])],
                vec![15, 16],
            ),
        ];

        for (terminator, targets, values) in cases {
            assert_eq!(terminator.targets(), targets);
            assert_eq!(
                terminator.successors(),
                targets
                    .iter()
                    .map(|target| target.block)
                    .collect::<Vec<_>>()
            );
            let actual = terminator.value_uses();
            assert_eq!(actual, values.into_iter().map(ValueId).collect::<Vec<_>>());
            assert_eq!(actual.len(), actual.iter().collect::<HashSet<_>>().len());
        }
    }

    fn raise_site(edge: Option<RaiseEdge>) -> Instruction {
        Instruction {
            count_action: None,
            result: None,
            kind: InstructionKind::Call(async_target()),
            operands: Vec::new(),
            invalidates: Vec::new(),
            traps: std::iter::once(Trap {
                kind: TrapKind::Call,
                pos: pos(),
            })
            .chain(edge.map(|edge| Trap {
                kind: TrapKind::Raise(edge),
                pos: pos(),
            }))
            .collect(),
            pos: pos(),
        }
    }

    #[test]
    fn raise_edges_name_their_handler_and_precede_the_terminator_successors() {
        let handled = raise_site(Some(RaiseEdge::Handler(BlockId(3))));
        let propagated = raise_site(Some(RaiseEdge::Propagate));
        let plain = raise_site(None);
        assert_eq!(handled.raise_edge(), Some(&RaiseEdge::Handler(BlockId(3))));
        assert_eq!(handled.handler(), Some(BlockId(3)));
        assert_eq!(propagated.raise_edge(), Some(&RaiseEdge::Propagate));
        assert_eq!(propagated.handler(), None);
        assert_eq!(plain.raise_edge(), None);
        assert_eq!(plain.handler(), None);

        let block = BasicBlock {
            id: BlockId(0),
            source_name: None,
            parameters: Vec::new(),
            instructions: vec![
                handled,
                propagated,
                plain,
                raise_site(Some(RaiseEdge::Handler(BlockId(5)))),
            ],
            terminator: Terminator::Branch(target(1, &[])),
        };
        assert_eq!(
            block.successors(),
            vec![BlockId(3), BlockId(5), BlockId(1)],
            "handler edges in instruction order, then the terminator"
        );
    }

    #[test]
    fn map_values_maps_reads_and_invalidations_but_not_resume_definitions() {
        let mut terminator = Terminator::Suspend {
            ownership: vec![false],
            kind: SuspendKind::AsyncCall {
                target: async_target(),
                operands: vec![ValueId(2), ValueId(3)],
            },
            pos: pos(),
            successor: BlockId(1),
            resume_value: Some(ValueId(4)),
            arguments: vec![operand(1)],
            invalidates: vec![ValueId(5)],
            traps: Vec::new(),
        };
        terminator.map_values(|value| ValueId(value.0 + 10));

        assert_eq!(
            terminator.value_uses(),
            vec![ValueId(11), ValueId(12), ValueId(13)]
        );
        let Terminator::Suspend {
            resume_value,
            invalidates,
            ..
        } = terminator
        else {
            panic!("test terminator changed kind");
        };
        assert_eq!(resume_value, Some(ValueId(4)));
        assert_eq!(invalidates, vec![ValueId(15)]);
    }
}
