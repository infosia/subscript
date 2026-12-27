//! LIR instructions carry explicit operands, ownership actions, and raise edges.

use super::*;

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
