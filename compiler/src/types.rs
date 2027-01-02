//! The language's resolved type representation.

use std::fmt;

#[cfg(test)]
mod absence_tests;
mod counted;
mod equality;
mod instance;
pub use counted::CountedType;
pub use instance::ConstrainedInstance;

/// Maximum supported byte size of one aggregate layout.
///
/// Cranelift memory operations use signed 32-bit direct displacements
/// for class, frame, and global offsets, so no offset within one
/// aggregate may exceed `i32::MAX`.
pub const MAX_AGGREGATE_BYTES: u32 = i32::MAX as u32;

/// Cranelift's required stack-frame alignment on the supported 64-bit
/// targets.
pub const CRANELIFT_FRAME_ALIGNMENT: u32 = 16;

/// Reserved plain-Q32 discriminant used for an absent descriptor member (§43).
///
/// Ordinary plain-alias members are numbered from zero in declaration order,
/// so this value is outside every plain member set. Wire-mapped aliases choose
/// an alias-specific value outside their wire set instead (§52.1).
pub const ABSENT_STRING_ALIAS_DISCRIMINANT: i64 = -1;

/// Maximum supported accumulated Cranelift frame storage.
///
/// The aarch64 ABI lowering adjusts the stack pointer with a signed
/// 32-bit amount after rounding the frame to
/// [`CRANELIFT_FRAME_ALIGNMENT`]. This is therefore the greatest
/// frame-aligned value representable by a positive `i32`, derived by
/// clearing the alignment bits of `i32::MAX`.
pub const MAX_FRAME_BYTES: u32 = (i32::MAX as u32) & !(CRANELIFT_FRAME_ALIGNMENT - 1);

/// Index of a class definition inside [`crate::hir::Module::classes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClassId(pub usize);

/// Index of an enum definition inside [`crate::hir::Module::enums`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EnumId(pub usize);

/// Index of a string-literal union alias inside
/// [`crate::hir::Module::string_aliases`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StringAliasId(pub usize);

/// The handle-relevant shape of one class definition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HandleClass {
    /// A source value class whose nullable form uses a managed box (§409).
    Value,
    /// A boundary value class whose nullable form uses a managed box.
    BoundaryValue,
    /// A reference class whose values are managed handles.
    Reference,
}

/// The lifetime of the callback registrations that one boundary aggregate
/// creates (`specs/blocks/compiler.md` §111 rule 1).
///
/// The binder input selects the value and the mirror carries it as a
/// provenance directive. A consumer reads this field; it never derives the
/// lifetime from a class name (§111 rule 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CallbackLifetime {
    /// The registration lives while the Context lives (§13.3, §14.4a,
    /// §14.4b). This is the value of every aggregate that the binder input
    /// does not select.
    Context,
    /// The host ends each registration with one release call (§111 rule 5).
    Explicit,
}

/// The runtime handle representation of a language type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HandleKind {
    /// A string allocation.
    Str,
    /// A regular-expression allocation.
    RegExp,
    /// A boundary-opaque object handle.
    Object,
    /// A dynamic-array allocation.
    Array,
    /// A map allocation.
    Map,
    /// A set allocation.
    Set,
    /// A generator-frame allocation.
    Generator,
    /// An asynchronous coroutine-frame handle.
    AsyncHandle,
    /// A parent-side worker handle.
    Worker,
    /// A worker-side inbox endpoint.
    Inbox,
    /// A worker-side outbox endpoint.
    Outbox,
    /// A function pair whose environment word can hold a managed allocation.
    Func,
    /// A reference-class allocation.
    ReferenceClass,
    /// A nullable function pair with a managed environment word (compiler.md §122).
    NullableFunc,
    /// The managed box for a nullable value class (§409 rule 7).
    ValueBox,
}

impl HandleKind {
    /// Fact filter: does this handle point to a Context allocation that the marker can reach?
    #[must_use]
    pub fn is_collector_managed(self) -> bool {
        matches!(
            self,
            Self::Str
                | Self::RegExp
                | Self::Object
                | Self::Array
                | Self::Map
                | Self::Set
                | Self::Generator
                | Self::AsyncHandle
                | Self::ReferenceClass
                | Self::ValueBox
        )
    }

    /// Acceptance filter (S011): can this handle kind be the non-null member
    /// of a reference union accepted by the language today?
    ///
    /// The runtime representation could also support `RegExp`, `Generator`,
    /// and `AsyncHandle`. Those are candidate widenings only; the corpus does
    /// not accept them. An already-nullable type is likewise not a new union
    /// member. Each value class has a nullable box (§409).
    #[must_use]
    pub fn supports_nullable(self) -> bool {
        matches!(
            self,
            Self::Object
                | Self::Str
                | Self::Array
                | Self::Map
                | Self::Set
                | Self::Worker
                | Self::Inbox
                | Self::Outbox
                | Self::Func
                | Self::ReferenceClass
                | Self::NullableFunc
                | Self::ValueBox
        )
    }

    /// Acceptance filter (S100/S014): does the language accept this handle
    /// kind where a reference class is required?
    ///
    /// Equality, `as`, object narrowing, and Map/Set acceptance take `Map`,
    /// `Set`, and reference-class handles. The runtime also represents
    /// `RegExp`, `Object`, `Array`, `Generator`, `AsyncHandle`, `Worker`,
    /// `Inbox`, `Outbox`, and nullable identity handles; the corpus does not
    /// accept them here.
    #[must_use]
    pub fn uses_reference_identity(self) -> bool {
        matches!(self, Self::Map | Self::Set | Self::ReferenceClass)
    }

    /// Fact filter: can dereferencing this handle observe a freed Context allocation?
    #[must_use]
    pub fn needs_lifetime_trap(self) -> bool {
        matches!(
            self,
            Self::RegExp
                | Self::Object
                | Self::Array
                | Self::Map
                | Self::Set
                | Self::Generator
                | Self::AsyncHandle
                | Self::ReferenceClass
                | Self::ValueBox
        )
    }

    /// Can the stored representation expose managed handles to the marker?
    #[must_use]
    pub fn contains_managed(self) -> bool {
        self.is_collector_managed() || matches!(self, Self::Func | Self::NullableFunc)
    }
}

/// The identity, source name, and constraint of a type parameter (§143).
/// The boxed payload preserves the interpreter value layout.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct TypeParameterType {
    /// The identity of the parameter in the opaque check.
    pub identity: usize,
    /// The source name of the parameter.
    pub name: String,
    /// The declared constraint, when present.
    pub constraint: Option<Box<Type>>,
}

/// The identity and source name of a type-only interface (compiler.md
/// §208). The type is the constraint of a type parameter only.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct InterfaceType {
    /// The index of the interface in the checker.
    pub identity: usize,
    /// The source name of the interface.
    pub name: String,
}

/// The absence spelling of a nullable type (compiler.md §195.1 rule 1).
///
/// The two spellings have one representation, the nullable pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Absence {
    /// `T | null`.
    Null,
    /// `T | undefined`: a function result or a local type, including its
    /// initializer (compiler.md §451.1 rule 1 and §195.1).
    Undefined,
}

/// A fully resolved language type.
///
/// Sized numerics are all distinct; classes are nominal (two same-shaped
/// classes are different types); `Nullable` and named string-literal
/// aliases are the only union forms (`Ref | null`, C7/Q32).
#[derive(Clone)]
#[non_exhaustive]
pub enum Type {
    /// 8-bit signed integer.
    I8,
    /// 8-bit unsigned integer.
    U8,
    /// 16-bit signed integer.
    I16,
    /// 16-bit unsigned integer.
    U16,
    /// 32-bit signed integer.
    I32,
    /// 32-bit unsigned integer.
    U32,
    /// 64-bit signed integer.
    I64,
    /// 64-bit unsigned integer.
    U64,
    /// 32-bit IEEE float.
    F32,
    /// 64-bit IEEE float.
    F64,
    /// IEEE 754 binary16 storage value. Arithmetic is rejected by the
    /// checker (Q23); generated code carries its raw 16 bits.
    F16,
    /// Boolean.
    Bool,
    /// Immutable UTF-8 byte view (Q5).
    Str,
    /// The ambient `Date` value type (stdlib.md §3, Q20): an immutable
    /// UTC timestamp erasing to `i64` epoch milliseconds everywhere in
    /// codegen, but nominal in the checker — not interchangeable with
    /// `i64` without an explicit `getTime()`.
    Date,
    /// A compiled ECMAScript regular expression (stdlib.md §15, Q31).
    ///
    /// Its runtime representation is a Context-owned handle.
    RegExp,
    /// A task group with one lexical owner (§170).
    TaskGroup,
    /// Absence of a value (function returns only).
    Void,
    /// The type of the `null` literal.
    Null,
    /// The boundary-opaque reference type (`object`, C7); recovered to a
    /// concrete class only through checked `as` narrowing.
    Object,
    /// A nominal class, value or reference (the definition says which).
    Class(ClassId),
    /// A type parameter with its declaration identity and constraint (§143).
    TypeParameter(Box<TypeParameterType>),
    /// A substituted interface-constrained parameter with its instance type (compiler.md §335 rule 1).
    ConstrainedInstance(Box<ConstrainedInstance>),
    /// A type-only interface (§208). It is the constraint of a type
    /// parameter only, so no instance and no HIR carries it.
    Interface(Box<InterfaceType>),
    /// The `number` result of an operation on a type parameter (§143 rule 1c).
    GenericNumber,
    /// A union result inside a generic body (§143 rule 1c).
    GenericUnion(Box<[Type]>),
    /// A numeric enum.
    Enum(EnumId),
    /// A nominal, closed string-literal union alias (Q32).
    ///
    /// Plain aliases are represented by an `i32` member index. Wire-mapped
    /// aliases are represented by their declared `i32` wire value (§52.1).
    /// The alias id is retained so same-membered declarations remain distinct.
    StringAlias(StringAliasId),
    /// `FixedArray<T, N>` with `N` known at compile time (Q3).
    FixedArray(Box<Type>, u32),
    /// Dynamic array `T[]` (Q4/Q15).
    Array(Box<Type>),
    /// Monomorphized generic reference class `Map<K, V>` (Q24).
    Map(Box<Type>, Box<Type>),
    /// Monomorphized generic reference class `Set<K>` (Q24).
    Set(Box<Type>),
    /// Parent-side worker handle, monomorphized by its input/output
    /// message-class pair (Q35).
    Worker(Box<Type>, Box<Type>),
    /// Worker-side receiving endpoint, monomorphized by message class
    /// (Q35).
    Inbox(Box<Type>),
    /// Worker-side sending endpoint, monomorphized by message class
    /// (Q35).
    Outbox(Box<Type>),
    /// Non-capturing function type `(params) => ret`.
    Func(Box<FuncType>),
    /// `Ref | null` (C7). The inner type is a reference class, `object`,
    /// a function type, or a boxed value class (§409, §33.5).
    ///
    /// The [`Absence`] is the absence spelling (compiler.md §195.1 rule 1):
    /// `Ref | null` or `Ref | undefined`. Type equality keeps the two
    /// spellings apart (§195.7 rule 1). HIR carries [`Absence::Null`] only
    /// (§195.7 rule 2).
    Nullable(Box<Type>, Absence),
    /// Coroutine object produced by calling a `function*` (C8); yields
    /// the carried type through `.next()`.
    Generator(Box<Type>),
    /// Reference-counted handle returned by an async call (§70).
    ///
    /// `Promise<T>` is only the TypeScript spelling. The language value is
    /// a poll-driven coroutine-frame handle with no Promise object surface.
    AsyncHandle(Box<Type>),
    /// The value-struct shape `{ done: boolean; value: T }` returned by
    /// `.next()` (C8).
    IterResult(Box<Type>),
    /// Poison type; assignable everywhere so one error does not cascade.
    ///
    /// A discovery HIR (`poisoned_imports` non-empty) can contain this type;
    /// a HIR with no poisoned import never does.
    Error,
}

/// The debug form of a type. `T | null` prints as `Nullable(T)`, so a
/// text that HIR or LIR prints carries no spelling (compiler.md §195.7
/// rule 2); `T | undefined` prints its spelling as a second field.
impl std::fmt::Debug for Type {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let unit = |f: &mut std::fmt::Formatter<'_>, name: &str| f.write_str(name);
        match self {
            Self::I8 => unit(f, "I8"),
            Self::U8 => unit(f, "U8"),
            Self::I16 => unit(f, "I16"),
            Self::U16 => unit(f, "U16"),
            Self::I32 => unit(f, "I32"),
            Self::U32 => unit(f, "U32"),
            Self::I64 => unit(f, "I64"),
            Self::U64 => unit(f, "U64"),
            Self::F32 => unit(f, "F32"),
            Self::F64 => unit(f, "F64"),
            Self::F16 => unit(f, "F16"),
            Self::Bool => unit(f, "Bool"),
            Self::Str => unit(f, "Str"),
            Self::Date => unit(f, "Date"),
            Self::RegExp => unit(f, "RegExp"),
            Self::TaskGroup => unit(f, "TaskGroup"),
            Self::Void => unit(f, "Void"),
            Self::Null => unit(f, "Null"),
            Self::Object => unit(f, "Object"),
            Self::GenericNumber => unit(f, "GenericNumber"),
            Self::Error => unit(f, "Error"),
            Self::Class(id) => f.debug_tuple("Class").field(id).finish(),
            Self::TypeParameter(parameter) => {
                f.debug_tuple("TypeParameter").field(parameter).finish()
            }
            Self::ConstrainedInstance(instance) => f
                .debug_tuple("ConstrainedInstance")
                .field(instance)
                .finish(),
            Self::Interface(interface) => f.debug_tuple("Interface").field(interface).finish(),
            Self::GenericUnion(members) => f.debug_tuple("GenericUnion").field(members).finish(),
            Self::Enum(id) => f.debug_tuple("Enum").field(id).finish(),
            Self::StringAlias(id) => f.debug_tuple("StringAlias").field(id).finish(),
            Self::FixedArray(element, len) => f
                .debug_tuple("FixedArray")
                .field(element)
                .field(len)
                .finish(),
            Self::Array(element) => f.debug_tuple("Array").field(element).finish(),
            Self::Map(key, value) => f.debug_tuple("Map").field(key).field(value).finish(),
            Self::Set(element) => f.debug_tuple("Set").field(element).finish(),
            Self::Worker(input, output) => {
                f.debug_tuple("Worker").field(input).field(output).finish()
            }
            Self::Inbox(message) => f.debug_tuple("Inbox").field(message).finish(),
            Self::Outbox(message) => f.debug_tuple("Outbox").field(message).finish(),
            Self::Func(signature) => f.debug_tuple("Func").field(signature).finish(),
            Self::Nullable(inner, Absence::Null) => f.debug_tuple("Nullable").field(inner).finish(),
            Self::Nullable(inner, Absence::Undefined) => f
                .debug_tuple("Nullable")
                .field(inner)
                .field(&Absence::Undefined)
                .finish(),
            Self::Generator(element) => f.debug_tuple("Generator").field(element).finish(),
            Self::AsyncHandle(value) => f.debug_tuple("AsyncHandle").field(value).finish(),
            Self::IterResult(value) => f.debug_tuple("IterResult").field(value).finish(),
        }
    }
}

/// The composite type constructors (compiler.md §132 rule 2a).
///
/// A type that contains [`Type::Error`] is [`Type::Error`]: each
/// constructor returns the error type when any component is the error
/// type, so a consumer of a poisoned composite sees one poisoned value
/// and reports nothing more.
impl Type {
    /// `T[]`.
    #[must_use]
    pub fn array(element: Type) -> Type {
        if element == Self::Error {
            return Self::Error;
        }
        Self::Array(Box::new(element))
    }

    /// `FixedArray<T, N>`.
    #[must_use]
    pub fn fixed_array(element: Type, len: u32) -> Type {
        if element == Self::Error {
            return Self::Error;
        }
        Self::FixedArray(Box::new(element), len)
    }

    /// `Map<K, V>`.
    #[must_use]
    pub fn map(key: Type, value: Type) -> Type {
        if key == Self::Error || value == Self::Error {
            return Self::Error;
        }
        Self::Map(Box::new(key), Box::new(value))
    }

    /// `Set<T>`.
    #[must_use]
    pub fn set(element: Type) -> Type {
        if element == Self::Error {
            return Self::Error;
        }
        Self::Set(Box::new(element))
    }

    /// `Worker<In, Out>`.
    #[must_use]
    pub fn worker(input: Type, output: Type) -> Type {
        if input == Self::Error || output == Self::Error {
            return Self::Error;
        }
        Self::Worker(Box::new(input), Box::new(output))
    }

    /// `Inbox<T>`.
    #[must_use]
    pub fn inbox(message: Type) -> Type {
        if message == Self::Error {
            return Self::Error;
        }
        Self::Inbox(Box::new(message))
    }

    /// `Outbox<T>`.
    #[must_use]
    pub fn outbox(message: Type) -> Type {
        if message == Self::Error {
            return Self::Error;
        }
        Self::Outbox(Box::new(message))
    }

    /// `T | null`.
    #[must_use]
    pub fn nullable(inner: Type) -> Type {
        Self::nullable_spelled(inner, Absence::Null)
    }

    /// `T | null` or `T | undefined`, by the absence spelling (§195.1).
    #[must_use]
    pub fn nullable_spelled(inner: Type, absence: Absence) -> Type {
        if inner == Self::Error {
            return Self::Error;
        }
        Self::Nullable(Box::new(inner), absence)
    }

    /// The absence spelling of a nullable type; `None` for every other type.
    #[must_use]
    pub fn absence(&self) -> Option<Absence> {
        match self {
            Self::Nullable(_, absence) => Some(*absence),
            _ => None,
        }
    }

    /// Whether the `undefined` spelling occurs in this type, at the top
    /// level or below it.
    #[must_use]
    pub fn holds_undefined(&self) -> bool {
        matches!(self, Self::Nullable(_, Absence::Undefined)) || self.holds_nested_undefined()
    }

    /// Whether the `undefined` spelling occurs below the top level of this
    /// type (§458.1).
    #[must_use]
    pub fn holds_nested_undefined(&self) -> bool {
        self.contained_types()
            .into_iter()
            .any(Type::holds_undefined)
    }

    /// Whether a `T[] | null` or a `string | null` occurs in this type, at the
    /// top level or below it. The C ABI of each is a view, and a view has no
    /// null form (§217.1 rule 3, §218.1 rule 9).
    #[must_use]
    pub fn holds_nullable_view(&self) -> bool {
        matches!(self, Self::Nullable(inner, _) if matches!(**inner, Self::Array(_) | Self::Str))
            || self
                .contained_types()
                .into_iter()
                .any(Type::holds_nullable_view)
    }

    /// Whether an equality of these two operand types compares string
    /// content (§218.1 rule 2). This is the one definition: the checker reads
    /// it, and the operator that it selects carries the fact. A null test of
    /// a nullable string is not in this set: its result needs no content.
    #[must_use]
    pub fn compares_string_content(left: &Type, right: &Type) -> bool {
        let string = |ty: &Type| {
            *ty == Self::Str || matches!(ty, Self::Nullable(inner, _) if **inner == Self::Str)
        };
        string(left) && string(right)
    }

    /// Maps every `undefined` spelling in this type to `null` (§195.7 rule 2).
    pub fn erase_undefined(&mut self) {
        match self {
            Self::Nullable(inner, absence) => {
                *absence = Absence::Null;
                inner.erase_undefined();
            }
            Self::GenericUnion(members) => members.iter_mut().for_each(Type::erase_undefined),
            Self::FixedArray(inner, _)
            | Self::Array(inner)
            | Self::Set(inner)
            | Self::Inbox(inner)
            | Self::Outbox(inner)
            | Self::Generator(inner)
            | Self::AsyncHandle(inner)
            | Self::IterResult(inner) => inner.erase_undefined(),
            Self::Map(key, value) | Self::Worker(key, value) => {
                key.erase_undefined();
                value.erase_undefined();
            }
            Self::Func(signature) => {
                signature.params.iter_mut().for_each(Type::erase_undefined);
                signature.ret.erase_undefined();
            }
            Self::ConstrainedInstance(instance) => instance.instance.erase_undefined(),
            Self::TypeParameter(parameter) => {
                if let Some(constraint) = parameter.constraint.as_mut() {
                    constraint.erase_undefined();
                }
            }
            Self::I8
            | Self::U8
            | Self::I16
            | Self::U16
            | Self::I32
            | Self::U32
            | Self::I64
            | Self::U64
            | Self::F32
            | Self::F64
            | Self::F16
            | Self::Bool
            | Self::Str
            | Self::Date
            | Self::RegExp
            | Self::TaskGroup
            | Self::Void
            | Self::Null
            | Self::Object
            | Self::Class(_)
            | Self::Interface(_)
            | Self::GenericNumber
            | Self::Enum(_)
            | Self::StringAlias(_)
            | Self::Error => {}
        }
    }

    /// `Generator<T>`.
    #[must_use]
    pub fn generator(yielded: Type) -> Type {
        if yielded == Self::Error {
            return Self::Error;
        }
        Self::Generator(Box::new(yielded))
    }

    /// The handle of an async call that fulfils with `T`.
    #[must_use]
    pub fn async_handle(value: Type) -> Type {
        if value == Self::Error {
            return Self::Error;
        }
        Self::AsyncHandle(Box::new(value))
    }

    /// `{ done: boolean; value: T }`.
    #[must_use]
    pub fn iter_result(value: Type) -> Type {
        if value == Self::Error {
            return Self::Error;
        }
        Self::IterResult(Box::new(value))
    }

    /// `(params) => ret`.
    #[must_use]
    pub fn func(params: Vec<Type>, ret: Type) -> Type {
        if ret == Self::Error || params.contains(&Self::Error) {
            return Self::Error;
        }
        Self::Func(Box::new(FuncType {
            callback_typedef: None,
            params,
            ret,
        }))
    }
}

/// The element traversal shared by container consumers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum IterKind {
    /// Dynamic-array values.
    Array,
    /// Fixed-array values.
    FixedArray,
    /// Set values.
    SetValues,
    /// String code points.
    StringCodePoints,
}

/// Parameter and return types of a function type.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct FuncType {
    /// Mirror C callback identity (compiler.md §274 rule 7).
    pub callback_typedef: Option<String>,
    /// Parameter types, in order.
    pub params: Vec<Type>,
    /// Return type.
    pub ret: Type,
}

// Keep plain function text stable for LIR snapshots and reload declaration hashes.
// Callback identity remains part of both text forms (compiler.md §274 rule 7).
impl std::fmt::Debug for FuncType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut value = f.debug_struct("FuncType");
        if let Some(name) = &self.callback_typedef {
            value.field("callback_typedef", name);
        }
        value
            .field("params", &self.params)
            .field("ret", &self.ret)
            .finish()
    }
}

/// Returns the shared fundamental C boundary kind of a semantic type.
#[must_use]
pub fn boundary_kind(ty: &Type) -> Option<&'static subscript_boundary::Kind> {
    let language = match ty {
        Type::I8 => "i8",
        Type::U8 => "u8",
        Type::I16 => "i16",
        Type::U16 => "u16",
        Type::I32 | Type::Enum(_) | Type::StringAlias(_) => "i32",
        Type::U32 => "u32",
        Type::I64 | Type::Date => "i64",
        Type::U64 => "u64",
        Type::Bool => "boolean",
        Type::F16 => "f16",
        Type::F32 => "f32",
        Type::F64 => "f64",
        _ => return None,
    };
    subscript_boundary::language_kind(language)
}

/// C-ABI size and alignment of every type whose in-memory layout does
/// not depend on a class definition or nested aggregate.
///
/// The checker and backend both use this table; keeping it here makes
/// scalar layout agreement structural rather than test-only.
#[must_use]
pub fn scalar_size_align(ty: &Type) -> Option<(u32, u32)> {
    if let Type::ConstrainedInstance(instance) = ty {
        return scalar_size_align(&instance.instance);
    }
    if let Some(kind) = boundary_kind(ty) {
        return Some((kind.size, kind.align));
    }
    if ty.function_type().is_some() {
        return Some((16, 8));
    }
    Some(match ty {
        Type::Str
        | Type::RegExp
        | Type::TaskGroup
        | Type::Object
        | Type::Array(_)
        | Type::Map(..)
        | Type::Set(_)
        | Type::Worker(..)
        | Type::Inbox(_)
        | Type::Outbox(_)
        | Type::Generator(_)
        | Type::AsyncHandle(_)
        | Type::Nullable(_, _)
        | Type::Null => (8, 8),
        Type::Func(_) => (16, 8),
        Type::Void
        | Type::Error
        | Type::TypeParameter(_)
        | Type::Interface(_)
        | Type::GenericNumber
        | Type::GenericUnion(_) => (0, 1),
        _ => return None,
    })
}

impl Type {
    /// The signature of a bare or nullable function value (compiler.md §122).
    #[must_use]
    pub fn function_type(&self) -> Option<&FuncType> {
        match self {
            Self::Func(signature) => Some(signature),
            Self::Nullable(inner, _) => match inner.as_ref() {
                Self::Func(signature) => Some(signature),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether two function types have one representation at each
    /// parameter and at the result: the same type, or two types that
    /// differ only by an outer `| null` (compiler.md §235 rule 5). A code
    /// generator passes a function value between two such types with no
    /// operation.
    #[must_use]
    pub fn same_function_representation(&self, other: &Type) -> bool {
        fn pair(a: &Type, b: &Type) -> bool {
            let strip = |ty: &Type| match ty {
                Type::Nullable(inner, _) => inner.as_ref().clone(),
                other => other.clone(),
            };
            let (a, b) = (strip(a), strip(b));
            a == b
                || matches!((&a, &b), (Type::Func(_), Type::Func(_)))
                    && a.same_function_representation(&b)
        }
        match (self.function_type(), other.function_type()) {
            (Some(f), Some(g)) => {
                f.params.len() == g.params.len()
                    && f.params.iter().zip(&g.params).all(|(a, b)| pair(a, b))
                    && pair(&f.ret, &g.ret)
            }
            _ => false,
        }
    }

    /// The immediate type arguments, including function parameters and results.
    #[must_use]
    pub fn contained_types(&self) -> Vec<&Type> {
        match self {
            Self::ConstrainedInstance(instance) => vec![&instance.instance],
            Self::GenericUnion(members) => members.iter().collect(),
            Self::FixedArray(inner, _)
            | Self::Array(inner)
            | Self::Set(inner)
            | Self::Inbox(inner)
            | Self::Outbox(inner)
            | Self::Nullable(inner, _)
            | Self::Generator(inner)
            | Self::AsyncHandle(inner)
            | Self::IterResult(inner) => vec![inner],
            Self::Map(key, value) | Self::Worker(key, value) => vec![key, value],
            Self::Func(signature) => signature
                .params
                .iter()
                .chain(std::iter::once(&signature.ret))
                .collect(),
            Self::I8
            | Self::U8
            | Self::I16
            | Self::U16
            | Self::I32
            | Self::U32
            | Self::I64
            | Self::U64
            | Self::F32
            | Self::F64
            | Self::F16
            | Self::Bool
            | Self::Str
            | Self::Date
            | Self::RegExp
            | Self::Void
            | Self::Null
            | Self::TaskGroup
            | Self::Object
            | Self::Class(_)
            | Self::Enum(_)
            | Self::StringAlias(_)
            | Self::Error
            | Self::TypeParameter(_)
            | Self::Interface(_)
            | Self::GenericNumber => Vec::new(),
        }
    }

    /// Returns the mathematical bounds of a sized integer type.
    #[must_use]
    pub fn int_bounds(&self) -> Option<(i128, i128)> {
        Some(match self {
            Type::I8 => (i128::from(i8::MIN), i128::from(i8::MAX)),
            Type::U8 => (0, i128::from(u8::MAX)),
            Type::I16 => (i128::from(i16::MIN), i128::from(i16::MAX)),
            Type::U16 => (0, i128::from(u16::MAX)),
            Type::I32 => (i128::from(i32::MIN), i128::from(i32::MAX)),
            Type::U32 => (0, i128::from(u32::MAX)),
            Type::I64 => (i128::from(i64::MIN), i128::from(i64::MAX)),
            Type::U64 => (0, i128::from(u64::MAX)),
            _ => return None,
        })
    }

    /// Returns the bit width of a sized integer type.
    #[must_use]
    pub fn bit_width(&self) -> Option<u32> {
        Some(match self {
            Type::I8 | Type::U8 => 8,
            Type::I16 | Type::U16 => 16,
            Type::I32 | Type::U32 => 32,
            Type::I64 | Type::U64 => 64,
            _ => return None,
        })
    }

    /// True when the type is an async handle or an array of async handles.
    #[must_use]
    pub fn carries_async_handle(&self) -> bool {
        matches!(self, Type::AsyncHandle(_))
            || matches!(self, Type::Array(element) if matches!(element.as_ref(), Type::AsyncHandle(_)))
    }

    /// True when a value of the type holds an async handle: a handle, or a
    /// dynamic array, a `FixedArray`, or an iterator result whose element
    /// holds one, at any depth (`compiler.md` §188.1 rule 1).
    #[must_use]
    pub fn holds_async_handle(&self) -> bool {
        match self {
            Type::AsyncHandle(_) => true,
            Type::Array(element) | Type::FixedArray(element, _) | Type::IterResult(element) => {
                element.holds_async_handle()
            }
            _ => false,
        }
    }

    /// Returns the element and traversal for a directly iterable container.
    ///
    /// A `Map<K, V>` is not one (`compiler.md` §104.1 rule 1): TypeScript
    /// binds a `[K, V]` pair where this language binds `K`, so no
    /// consumer can obtain a bare-`Map` traversal.
    #[must_use]
    pub fn iteration_element(&self) -> Option<(IterKind, Type)> {
        Some(match self {
            Type::Array(element) => (IterKind::Array, (**element).clone()),
            Type::FixedArray(element, _) => (IterKind::FixedArray, (**element).clone()),
            Type::Set(key) => (IterKind::SetValues, (**key).clone()),
            Type::Str => (IterKind::StringCodePoints, Type::Str),
            _ => return None,
        })
    }

    /// Returns the runtime handle representation, or `None` for a non-handle type.
    #[must_use]
    pub fn handle_kind(&self, classes: &[HandleClass]) -> Option<HandleKind> {
        match self {
            Type::ConstrainedInstance(instance) => instance.instance.handle_kind(classes),
            Type::Str => Some(HandleKind::Str),
            Type::RegExp => Some(HandleKind::RegExp),
            Type::Object => Some(HandleKind::Object),
            Type::Array(_) => Some(HandleKind::Array),
            Type::Map(..) => Some(HandleKind::Map),
            Type::Set(_) => Some(HandleKind::Set),
            Type::Generator(_) => Some(HandleKind::Generator),
            Type::AsyncHandle(_) => Some(HandleKind::AsyncHandle),
            Type::Worker(..) => Some(HandleKind::Worker),
            Type::Inbox(_) => Some(HandleKind::Inbox),
            Type::Outbox(_) => Some(HandleKind::Outbox),
            Type::Func(_) => Some(HandleKind::Func),
            Type::Class(id) => matches!(classes.get(id.0), Some(HandleClass::Reference))
                .then_some(HandleKind::ReferenceClass),
            Type::Nullable(inner, _) => match inner.handle_kind(classes) {
                Some(HandleKind::Func) => Some(HandleKind::NullableFunc),
                Some(kind) => Some(kind),
                None if matches!(
                    inner.as_ref(),
                    Type::Class(id)
                        if matches!(classes.get(id.0), Some(HandleClass::Value | HandleClass::BoundaryValue))
                ) =>
                {
                    Some(HandleKind::ValueBox)
                }
                None => None,
            },
            _ => None,
        }
    }

    /// True for all sized numeric types.
    #[must_use]
    pub fn is_numeric(&self) -> bool {
        matches!(
            self,
            Type::I8
                | Type::U8
                | Type::I16
                | Type::U16
                | Type::I32
                | Type::U32
                | Type::I64
                | Type::U64
                | Type::F16
                | Type::F32
                | Type::F64
        )
    }

    /// True for all sized integer types.
    #[must_use]
    pub fn is_integer(&self) -> bool {
        matches!(
            self,
            Type::I8
                | Type::U8
                | Type::I16
                | Type::U16
                | Type::I32
                | Type::U32
                | Type::I64
                | Type::U64
        )
    }

    /// True for all sized float types, including storage-only `f16`.
    #[must_use]
    pub fn is_float(&self) -> bool {
        matches!(self, Type::F16 | Type::F32 | Type::F64)
    }

    /// True when the zero representation is a value of this type (compiler.md §145).
    /// The consumer's form supplies all inline class fields and alias wire values.
    #[must_use]
    pub fn zero_is_value<'a, I>(
        &self,
        classes: &[HandleClass],
        fields: &impl Fn(ClassId) -> I,
        aliases: &impl Fn(StringAliasId) -> Option<&'a [i32]>,
    ) -> bool
    where
        I: IntoIterator<Item = &'a Type>,
    {
        match self {
            Type::ConstrainedInstance(instance) => {
                instance.instance.zero_is_value(classes, fields, aliases)
            }
            Type::I8
            | Type::U8
            | Type::I16
            | Type::U16
            | Type::I32
            | Type::U32
            | Type::I64
            | Type::U64
            | Type::F16
            | Type::F32
            | Type::F64
            | Type::Bool
            | Type::Date
            | Type::Null
            | Type::Enum(_)
            | Type::Nullable(_, _) => true,
            Type::StringAlias(id) => aliases(*id).is_none_or(|values| values.contains(&0)),
            Type::Str
            | Type::RegExp
            | Type::TaskGroup
            | Type::Object
            | Type::Array(_)
            | Type::Map(_, _)
            | Type::Set(_)
            | Type::Worker(_, _)
            | Type::Inbox(_)
            | Type::Outbox(_)
            | Type::Func(_)
            | Type::Generator(_)
            | Type::AsyncHandle(_) => false,
            Type::Class(id) => match classes.get(id.0) {
                Some(HandleClass::Value | HandleClass::BoundaryValue) => fields(*id)
                    .into_iter()
                    .all(|field| field.zero_is_value(classes, fields, aliases)),
                Some(HandleClass::Reference) | None => false,
            },
            Type::FixedArray(element, len) => {
                *len == 0 || element.zero_is_value(classes, fields, aliases)
            }
            Type::IterResult(value) => value.zero_is_value(classes, fields, aliases),
            // These types have no executable zero representation.
            Type::Void
            | Type::TypeParameter(_)
            | Type::Interface(_)
            | Type::GenericNumber
            | Type::GenericUnion(_)
            | Type::Error => false,
        }
    }

    /// Acceptance filter (S011): can this type appear as the non-null member
    /// of `Ref | null` under the corpus-recorded language surface?
    ///
    /// The runtime represents `RegExp`, `Generator`, and `AsyncHandle`; the
    /// language does not accept them here. An already-nullable type is not a
    /// union member. Each value class has a nullable box (§409). A
    /// counted type at any depth is outside it too: a nullable has no holder
    /// count, so the handles in it have no owner (§217.1 rule 2).
    #[must_use]
    pub fn is_reference_shape(&self, classes: &[HandleClass]) -> bool {
        if matches!(self, Type::Nullable(_, _)) || self.counted_type().is_some() {
            return false;
        }
        Type::Nullable(Box::new(self.clone()), Absence::Null)
            .handle_kind(classes)
            .is_some_and(HandleKind::supports_nullable)
    }

    /// Acceptance filter (S100/S014): does the language treat this non-null
    /// type as a reference class?
    ///
    /// `RegExp`, `Object`, `Array`, `Generator`, `AsyncHandle`, `Worker`,
    /// `Inbox`, `Outbox`, and nullable identity handles are representable at
    /// runtime and are not accepted here. A separate corpus decision can
    /// add one.
    #[must_use]
    pub fn uses_reference_identity(&self, classes: &[HandleClass]) -> bool {
        !matches!(self, Type::Nullable(_, _))
            && self
                .handle_kind(classes)
                .is_some_and(HandleKind::uses_reference_identity)
    }
}

/// Renders a type using a class/enum name lookup supplied by the caller.
///
/// The `Type` enum stores ids, not names; the checker and the HIR module
/// own the tables, so display goes through this helper.
#[must_use]
pub fn display_type(
    ty: &Type,
    class_name: &dyn Fn(ClassId) -> String,
    enum_name: &dyn Fn(EnumId) -> String,
    string_alias_name: &dyn Fn(StringAliasId) -> String,
) -> String {
    match ty {
        Type::I8 => "i8".to_string(),
        Type::U8 => "u8".to_string(),
        Type::I16 => "i16".to_string(),
        Type::U16 => "u16".to_string(),
        Type::I32 => "i32".to_string(),
        Type::U32 => "u32".to_string(),
        Type::I64 => "i64".to_string(),
        Type::U64 => "u64".to_string(),
        Type::F32 => "f32".to_string(),
        Type::F64 => "f64".to_string(),
        Type::F16 => "f16".to_string(),
        Type::Bool => "boolean".to_string(),
        Type::Str => "string".to_string(),
        Type::Date => "Date".to_string(),
        Type::RegExp => "RegExp".to_string(),
        Type::Void => "void".to_string(),
        Type::Null => "null".to_string(),
        Type::TaskGroup => "TaskGroup".to_string(),
        Type::Object => "object".to_string(),
        Type::Class(id) => class_name(*id),
        Type::TypeParameter(parameter) => parameter.name.clone(),
        Type::ConstrainedInstance(instance) => {
            display_type(&instance.instance, class_name, enum_name, string_alias_name)
        }
        Type::Interface(interface) => interface.name.clone(),
        Type::GenericNumber => "number".to_string(),
        Type::GenericUnion(members) => members
            .iter()
            .map(|member| display_type(member, class_name, enum_name, string_alias_name))
            .collect::<Vec<_>>()
            .join(" | "),
        Type::Enum(id) => enum_name(*id),
        Type::StringAlias(id) => string_alias_name(*id),
        Type::FixedArray(elem, n) => format!(
            "FixedArray<{}, {}>",
            display_type(elem, class_name, enum_name, string_alias_name),
            n
        ),
        Type::Array(elem) => {
            let name = display_type(elem, class_name, enum_name, string_alias_name);
            if matches!(
                elem.as_ref(),
                Type::Nullable(_, _) | Type::GenericUnion(_) | Type::Func(_)
            ) {
                format!("({name})[]")
            } else {
                format!("{name}[]")
            }
        }
        Type::Map(key, value) => format!(
            "Map<{}, {}>",
            display_type(key, class_name, enum_name, string_alias_name),
            display_type(value, class_name, enum_name, string_alias_name)
        ),
        Type::Set(key) => format!(
            "Set<{}>",
            display_type(key, class_name, enum_name, string_alias_name)
        ),
        Type::Worker(input, output) => format!(
            "Worker<{}, {}>",
            display_type(input, class_name, enum_name, string_alias_name),
            display_type(output, class_name, enum_name, string_alias_name)
        ),
        Type::Inbox(message) => format!(
            "Inbox<{}>",
            display_type(message, class_name, enum_name, string_alias_name)
        ),
        Type::Outbox(message) => format!(
            "Outbox<{}>",
            display_type(message, class_name, enum_name, string_alias_name)
        ),
        Type::Func(f) => {
            if let Some(name) = &f.callback_typedef {
                return name.clone();
            }
            let params: Vec<String> = f
                .params
                .iter()
                .map(|p| display_type(p, class_name, enum_name, string_alias_name))
                .collect();
            format!(
                "({}) => {}",
                params.join(", "),
                display_type(&f.ret, class_name, enum_name, string_alias_name)
            )
        }
        Type::Nullable(inner, absence) => {
            let name = display_type(inner, class_name, enum_name, string_alias_name);
            let spelling = match absence {
                Absence::Null => "null",
                Absence::Undefined => "undefined",
            };
            if matches!(inner.as_ref(), Type::Func(_)) {
                format!("({name}) | {spelling}")
            } else {
                format!("{name} | {spelling}")
            }
        }
        Type::Generator(y) => format!(
            "Generator<{}>",
            display_type(y, class_name, enum_name, string_alias_name)
        ),
        Type::AsyncHandle(value) => format!(
            "Promise<{}>",
            display_type(value, class_name, enum_name, string_alias_name)
        ),
        Type::IterResult(v) => format!(
            "{{ done: boolean; value: {} }}",
            display_type(v, class_name, enum_name, string_alias_name)
        ),
        Type::Error => "<error>".to_string(),
    }
}

impl fmt::Display for Type {
    /// Displays the type with placeholder names for classes and enums;
    /// use [`display_type`] where real names are available.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = display_type(
            self,
            &|id| format!("<class #{}>", id.0),
            &|id| format!("<enum #{}>", id.0),
            &|id| format!("<string alias #{}>", id.0),
        );
        f.write_str(&s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_function_representation_admits_only_an_outer_null() {
        let class = Type::Class(ClassId(1));
        let f = |params: Vec<Type>, ret: Type| Type::func(params, ret);
        let base = f(vec![class.clone()], class.clone());
        assert!(base.same_function_representation(&f(
            vec![Type::nullable(class.clone())],
            Type::nullable(class.clone())
        )));
        assert!(base.same_function_representation(&Type::nullable(base.clone())));
        assert!(!base.same_function_representation(&f(vec![Type::I64], class.clone())));
        assert!(!base.same_function_representation(&f(vec![], class.clone())));
        assert!(!base.same_function_representation(&class));
    }

    #[test]
    fn generator_done_value_uses_every_inline_zero_component() {
        let classes = [
            HandleClass::Reference,
            HandleClass::Value,
            HandleClass::BoundaryValue,
        ];
        let class_fields = [
            vec![],
            vec![Type::I32, Type::Bool],
            vec![Type::Class(ClassId(0))],
        ];
        let fields = |id: ClassId| class_fields[id.0].iter();
        let wire_values = [None, Some(vec![3, 5]), Some(vec![3, 0])];
        let aliases = |id: StringAliasId| wire_values[id.0].as_deref();
        for ty in [
            Type::Class(ClassId(0)),
            Type::Class(ClassId(2)),
            Type::Str,
            Type::Object,
            Type::Array(Box::new(Type::I32)),
            Type::Generator(Box::new(Type::I32)),
            Type::RegExp,
            Type::Map(Box::new(Type::I32), Box::new(Type::I32)),
            Type::Set(Box::new(Type::I32)),
            Type::Func(Box::new(FuncType {
                callback_typedef: None,
                params: vec![],
                ret: Type::I32,
            })),
            Type::FixedArray(Box::new(Type::Class(ClassId(0))), 2),
            Type::FixedArray(Box::new(Type::Class(ClassId(2))), 2),
            Type::IterResult(Box::new(Type::Str)),
            Type::StringAlias(StringAliasId(1)),
            Type::FixedArray(Box::new(Type::StringAlias(StringAliasId(1))), 2),
        ] {
            assert!(!ty.zero_is_value(&classes, &fields, &aliases), "{ty:?}");
            assert!(Type::Nullable(Box::new(ty), Absence::Null)
                .zero_is_value(&classes, &fields, &aliases));
        }
        for ty in [
            Type::I32,
            Type::Bool,
            Type::Date,
            Type::Enum(EnumId(0)),
            Type::StringAlias(StringAliasId(0)),
            Type::StringAlias(StringAliasId(2)),
            Type::FixedArray(Box::new(Type::StringAlias(StringAliasId(2))), 2),
            Type::Class(ClassId(1)),
            Type::FixedArray(Box::new(Type::Class(ClassId(1))), 2),
            Type::FixedArray(Box::new(Type::Str), 0),
            Type::FixedArray(
                Box::new(Type::Nullable(Box::new(Type::Str), Absence::Null)),
                2,
            ),
        ] {
            assert!(ty.zero_is_value(&classes, &fields, &aliases), "{ty:?}");
        }
    }

    #[test]
    fn composite_constructors_absorb_the_error_type() {
        let e = || Type::Error;
        let i = || Type::I32;
        for poisoned in [
            Type::array(e()),
            Type::fixed_array(e(), 2),
            Type::map(e(), i()),
            Type::map(i(), e()),
            Type::set(e()),
            Type::worker(e(), i()),
            Type::worker(i(), e()),
            Type::inbox(e()),
            Type::outbox(e()),
            Type::nullable(e()),
            Type::generator(e()),
            Type::async_handle(e()),
            Type::iter_result(e()),
            Type::func(vec![i(), e()], i()),
            Type::func(vec![i()], e()),
        ] {
            assert_eq!(poisoned, Type::Error);
        }
        let boxed = || Box::new(Type::I32);
        let pairs = [
            (Type::array(i()), Type::Array(boxed())),
            (Type::fixed_array(i(), 2), Type::FixedArray(boxed(), 2)),
            (Type::map(i(), i()), Type::Map(boxed(), boxed())),
            (Type::set(i()), Type::Set(boxed())),
            (Type::worker(i(), i()), Type::Worker(boxed(), boxed())),
            (Type::inbox(i()), Type::Inbox(boxed())),
            (Type::outbox(i()), Type::Outbox(boxed())),
            (Type::nullable(i()), Type::Nullable(boxed(), Absence::Null)),
            (Type::generator(i()), Type::Generator(boxed())),
            (Type::async_handle(i()), Type::AsyncHandle(boxed())),
            (Type::iter_result(i()), Type::IterResult(boxed())),
            (
                Type::func(vec![i()], i()),
                Type::Func(Box::new(FuncType {
                    callback_typedef: None,
                    params: vec![i()],
                    ret: i(),
                })),
            ),
        ];
        for (built, expected) in pairs {
            assert_eq!(built, expected);
        }
    }

    #[test]
    fn contained_types_cover_the_complete_grammar() {
        let single = Type::I32;
        for ty in [
            Type::Array(Box::new(single.clone())),
            Type::FixedArray(Box::new(single.clone()), 2),
            Type::Set(Box::new(single.clone())),
            Type::Inbox(Box::new(single.clone())),
            Type::Outbox(Box::new(single.clone())),
            Type::Nullable(Box::new(single.clone()), Absence::Null),
            Type::Generator(Box::new(single.clone())),
            Type::AsyncHandle(Box::new(single.clone())),
            Type::IterResult(Box::new(single.clone())),
        ] {
            assert_eq!(ty.contained_types(), vec![&single]);
        }
        for ty in [
            Type::Map(Box::new(Type::I32), Box::new(Type::Str)),
            Type::Worker(Box::new(Type::I32), Box::new(Type::Str)),
        ] {
            assert_eq!(ty.contained_types(), vec![&Type::I32, &Type::Str]);
        }
        let function = Type::Func(Box::new(FuncType {
            callback_typedef: None,
            params: vec![Type::I32, Type::Str],
            ret: Type::Bool,
        }));
        assert_eq!(
            function.contained_types(),
            vec![&Type::I32, &Type::Str, &Type::Bool]
        );
        for ty in [
            Type::I8,
            Type::U8,
            Type::I16,
            Type::U16,
            Type::I32,
            Type::U32,
            Type::I64,
            Type::U64,
            Type::F32,
            Type::F64,
            Type::F16,
            Type::Bool,
            Type::Str,
            Type::Date,
            Type::RegExp,
            Type::Void,
            Type::Null,
            Type::Object,
            Type::Class(ClassId(0)),
            Type::Enum(EnumId(0)),
            Type::StringAlias(StringAliasId(0)),
            Type::Error,
        ] {
            assert!(ty.contained_types().is_empty());
        }
    }

    #[test]
    fn aggregate_limit_matches_the_backend_displacement_range() {
        assert_eq!(MAX_AGGREGATE_BYTES, 2_147_483_647);
        assert_eq!(CRANELIFT_FRAME_ALIGNMENT, 16);
        assert_eq!(MAX_FRAME_BYTES, 2_147_483_632);
        assert_eq!(
            MAX_FRAME_BYTES,
            MAX_AGGREGATE_BYTES & !(CRANELIFT_FRAME_ALIGNMENT - 1)
        );
    }

    #[test]
    fn sized_numerics_are_distinct() {
        assert_ne!(Type::I8, Type::U8);
        assert_ne!(Type::I16, Type::U16);
        assert_ne!(Type::I32, Type::U32);
        assert_ne!(Type::I64, Type::U64);
        assert_ne!(Type::F32, Type::F64);
        assert!(Type::U64.is_integer());
        assert!(Type::F16.is_float());
        assert!(Type::F32.is_float());
        assert!(!Type::Bool.is_numeric());
    }

    #[test]
    fn integer_and_iteration_facts_cover_the_supported_types() {
        let integer_cases = [
            (Type::I8, i128::from(i8::MIN), i128::from(i8::MAX), 8),
            (Type::U8, 0, i128::from(u8::MAX), 8),
            (Type::I16, i128::from(i16::MIN), i128::from(i16::MAX), 16),
            (Type::U16, 0, i128::from(u16::MAX), 16),
            (Type::I32, i128::from(i32::MIN), i128::from(i32::MAX), 32),
            (Type::U32, 0, i128::from(u32::MAX), 32),
            (Type::I64, i128::from(i64::MIN), i128::from(i64::MAX), 64),
            (Type::U64, 0, i128::from(u64::MAX), 64),
        ];
        for (ty, lo, hi, width) in integer_cases {
            assert_eq!(ty.int_bounds(), Some((lo, hi)), "{ty:?}");
            assert_eq!(ty.bit_width(), Some(width), "{ty:?}");
        }
        assert_eq!(Type::F64.int_bounds(), None);
        assert_eq!(Type::F64.bit_width(), None);

        let iteration_cases = [
            (
                Type::Array(Box::new(Type::I32)),
                Some((IterKind::Array, Type::I32)),
            ),
            (
                Type::FixedArray(Box::new(Type::U8), 3),
                Some((IterKind::FixedArray, Type::U8)),
            ),
            (Type::Map(Box::new(Type::Str), Box::new(Type::Bool)), None),
            (
                Type::Set(Box::new(Type::I64)),
                Some((IterKind::SetValues, Type::I64)),
            ),
            (Type::Str, Some((IterKind::StringCodePoints, Type::Str))),
            (Type::Bool, None),
        ];
        for (ty, expected) in iteration_cases {
            assert_eq!(ty.iteration_element(), expected, "{ty:?}");
        }
    }

    #[test]
    fn async_handle_carriage_covers_only_the_handle_and_its_array() {
        assert!(Type::AsyncHandle(Box::new(Type::I32)).carries_async_handle());
        assert!(
            Type::Array(Box::new(Type::AsyncHandle(Box::new(Type::I32)))).carries_async_handle()
        );
        assert!(!Type::Array(Box::new(Type::I32)).carries_async_handle());
        assert!(!Type::I32.carries_async_handle());
    }

    #[test]
    fn async_handle_holding_covers_each_container_at_any_depth() {
        let handle = || Type::AsyncHandle(Box::new(Type::I32));
        let holding = [
            handle(),
            Type::Array(Box::new(handle())),
            Type::Array(Box::new(Type::Array(Box::new(handle())))),
            Type::FixedArray(Box::new(handle()), 2),
            Type::IterResult(Box::new(handle())),
            Type::AsyncHandle(Box::new(Type::Array(Box::new(Type::I32)))),
            Type::Array(Box::new(Type::FixedArray(Box::new(handle()), 1))),
        ];
        for ty in holding {
            assert!(ty.holds_async_handle(), "{ty:?}");
        }
        let not_holding = [
            Type::I32,
            Type::Array(Box::new(Type::I32)),
            Type::Array(Box::new(Type::Array(Box::new(Type::I32)))),
            Type::FixedArray(Box::new(Type::I32), 2),
            Type::IterResult(Box::new(Type::I32)),
            Type::Map(Box::new(Type::I32), Box::new(handle())),
            Type::Set(Box::new(Type::I32)),
            Type::Generator(Box::new(handle())),
            Type::TaskGroup,
        ];
        for ty in not_holding {
            assert!(!ty.holds_async_handle(), "{ty:?}");
        }
    }

    #[test]
    fn nominal_classes_are_distinct_by_id() {
        assert_ne!(Type::Class(ClassId(0)), Type::Class(ClassId(1)));
    }

    #[test]
    fn every_type_variant_has_the_recorded_handle_kind() {
        let function = || {
            Type::Func(Box::new(FuncType {
                callback_typedef: None,
                params: vec![Type::I32],
                ret: Type::Bool,
            }))
        };
        let classes = [
            HandleClass::Value,
            HandleClass::BoundaryValue,
            HandleClass::Reference,
        ];
        let cases = vec![
            (Type::I8, None),
            (Type::U8, None),
            (Type::I16, None),
            (Type::U16, None),
            (Type::I32, None),
            (Type::U32, None),
            (Type::I64, None),
            (Type::U64, None),
            (Type::F32, None),
            (Type::F64, None),
            (Type::F16, None),
            (Type::Bool, None),
            (Type::Str, Some(HandleKind::Str)),
            (Type::Date, None),
            (Type::RegExp, Some(HandleKind::RegExp)),
            (Type::Void, None),
            (Type::Null, None),
            (Type::Object, Some(HandleKind::Object)),
            (Type::Class(ClassId(0)), None),
            (Type::Class(ClassId(1)), None),
            (Type::Class(ClassId(2)), Some(HandleKind::ReferenceClass)),
            (Type::Enum(EnumId(0)), None),
            (Type::StringAlias(StringAliasId(0)), None),
            (Type::FixedArray(Box::new(Type::I32), 2), None),
            (Type::Array(Box::new(Type::I32)), Some(HandleKind::Array)),
            (
                Type::Map(Box::new(Type::I32), Box::new(Type::Bool)),
                Some(HandleKind::Map),
            ),
            (Type::Set(Box::new(Type::I32)), Some(HandleKind::Set)),
            (
                Type::Worker(Box::new(Type::I32), Box::new(Type::Bool)),
                Some(HandleKind::Worker),
            ),
            (Type::Inbox(Box::new(Type::I32)), Some(HandleKind::Inbox)),
            (Type::Outbox(Box::new(Type::I32)), Some(HandleKind::Outbox)),
            (function(), Some(HandleKind::Func)),
            (
                Type::Nullable(Box::new(function()), Absence::Null),
                Some(HandleKind::NullableFunc),
            ),
            (
                Type::Nullable(Box::new(Type::Class(ClassId(0))), Absence::Null),
                Some(HandleKind::ValueBox),
            ),
            (
                Type::Nullable(Box::new(Type::Class(ClassId(1))), Absence::Null),
                Some(HandleKind::ValueBox),
            ),
            (
                Type::Nullable(Box::new(Type::Class(ClassId(2))), Absence::Null),
                Some(HandleKind::ReferenceClass),
            ),
            (
                Type::Generator(Box::new(Type::I32)),
                Some(HandleKind::Generator),
            ),
            (
                Type::AsyncHandle(Box::new(Type::I32)),
                Some(HandleKind::AsyncHandle),
            ),
            (Type::IterResult(Box::new(Type::I32)), None),
            (Type::Error, None),
        ];
        for (ty, expected) in cases {
            assert_eq!(ty.handle_kind(&classes), expected, "{ty:?}");
        }
    }

    #[test]
    fn every_handle_kind_has_the_recorded_filters() {
        let cases = [
            (HandleKind::Str, true, true, false, false, true),
            (HandleKind::RegExp, true, false, false, true, true),
            (HandleKind::Object, true, true, false, true, true),
            (HandleKind::Array, true, true, false, true, true),
            (HandleKind::Map, true, true, true, true, true),
            (HandleKind::Set, true, true, true, true, true),
            (HandleKind::Generator, true, false, false, true, true),
            (HandleKind::AsyncHandle, true, false, false, true, true),
            (HandleKind::Worker, false, true, false, false, false),
            (HandleKind::Inbox, false, true, false, false, false),
            (HandleKind::Outbox, false, true, false, false, false),
            (HandleKind::Func, false, true, false, false, true),
            (HandleKind::ReferenceClass, true, true, true, true, true),
            (HandleKind::NullableFunc, false, true, false, false, true),
            (HandleKind::ValueBox, true, true, false, true, true),
        ];
        for (kind, managed, nullable, identity, lifetime, contains) in cases {
            assert_eq!(kind.is_collector_managed(), managed, "{kind:?}");
            assert_eq!(kind.supports_nullable(), nullable, "{kind:?}");
            assert_eq!(kind.uses_reference_identity(), identity, "{kind:?}");
            assert_eq!(kind.needs_lifetime_trap(), lifetime, "{kind:?}");
            assert_eq!(kind.contains_managed(), contains, "{kind:?}");
        }
    }

    #[test]
    fn every_type_variant_keeps_the_recorded_acceptance_filters() {
        let function = || {
            Type::Func(Box::new(FuncType {
                callback_typedef: None,
                params: vec![Type::I32],
                ret: Type::Bool,
            }))
        };
        let classes = [
            HandleClass::Value,
            HandleClass::BoundaryValue,
            HandleClass::Reference,
        ];
        let cases = vec![
            (Type::I8, false, false),
            (Type::U8, false, false),
            (Type::I16, false, false),
            (Type::U16, false, false),
            (Type::I32, false, false),
            (Type::U32, false, false),
            (Type::I64, false, false),
            (Type::U64, false, false),
            (Type::F32, false, false),
            (Type::F64, false, false),
            (Type::F16, false, false),
            (Type::Bool, false, false),
            (Type::Str, true, false),
            (Type::Date, false, false),
            (Type::RegExp, false, false),
            (Type::Void, false, false),
            (Type::Null, false, false),
            (Type::Object, true, false),
            (Type::Class(ClassId(0)), true, false),
            (Type::Class(ClassId(1)), true, false),
            (Type::Class(ClassId(2)), true, true),
            (Type::Enum(EnumId(0)), false, false),
            (Type::StringAlias(StringAliasId(0)), false, false),
            (Type::FixedArray(Box::new(Type::I32), 2), false, false),
            (Type::Array(Box::new(Type::I32)), true, false),
            (
                Type::Array(Box::new(Type::AsyncHandle(Box::new(Type::Void)))),
                false,
                false,
            ),
            (
                Type::Map(Box::new(Type::I32), Box::new(Type::Bool)),
                true,
                true,
            ),
            (Type::Set(Box::new(Type::I32)), true, true),
            (
                Type::Worker(Box::new(Type::I32), Box::new(Type::Bool)),
                true,
                false,
            ),
            (Type::Inbox(Box::new(Type::I32)), true, false),
            (Type::Outbox(Box::new(Type::I32)), true, false),
            (function(), true, false),
            (
                Type::Nullable(Box::new(function()), Absence::Null),
                false,
                false,
            ),
            (
                Type::Nullable(Box::new(Type::Class(ClassId(0))), Absence::Null),
                false,
                false,
            ),
            (
                Type::Nullable(Box::new(Type::Class(ClassId(1))), Absence::Null),
                false,
                false,
            ),
            (
                Type::Nullable(Box::new(Type::Class(ClassId(2))), Absence::Null),
                false,
                false,
            ),
            (
                Type::Nullable(
                    Box::new(Type::Map(Box::new(Type::I32), Box::new(Type::Bool))),
                    Absence::Null,
                ),
                false,
                false,
            ),
            (Type::Generator(Box::new(Type::I32)), false, false),
            (Type::AsyncHandle(Box::new(Type::I32)), false, false),
            (Type::IterResult(Box::new(Type::I32)), false, false),
            (Type::Error, false, false),
        ];
        for (ty, nullable, identity) in cases {
            assert_eq!(ty.is_reference_shape(&classes), nullable, "{ty:?}");
            assert_eq!(ty.uses_reference_identity(&classes), identity, "{ty:?}");
        }
    }

    #[test]
    fn holds_nullable_view_reads_each_depth() {
        let array = Type::Array(Box::new(Type::I32));
        let nullable = Type::Nullable(Box::new(array.clone()), Absence::Null);
        let callback = Type::Func(Box::new(FuncType {
            callback_typedef: None,
            params: vec![nullable.clone()],
            ret: Type::Void,
        }));
        for ty in [
            nullable.clone(),
            Type::Array(Box::new(nullable.clone())),
            Type::FixedArray(Box::new(nullable), 2),
            callback,
        ] {
            assert!(ty.holds_nullable_view(), "{ty:?}");
        }
        for ty in [
            array,
            Type::Nullable(Box::new(Type::Class(ClassId(0))), Absence::Null),
        ] {
            assert!(!ty.holds_nullable_view(), "{ty:?}");
        }
    }

    #[test]
    fn type_layout_stays_within_the_pinned_size() {
        // The interpreter value layout depends on this size.
        assert_eq!(std::mem::size_of::<Type>(), 24);
        assert_eq!(std::mem::size_of::<Box<TypeParameterType>>(), 8);
        assert_eq!(std::mem::size_of::<Box<[Type]>>(), 16);
    }

    #[test]
    fn generic_types_preserve_identity_results_and_constraints() {
        let parameter = Type::TypeParameter(Box::new(TypeParameterType {
            identity: 7,
            name: "T".into(),
            constraint: Some(Box::new(Type::I32)),
        }));
        let other = Type::TypeParameter(Box::new(TypeParameterType {
            identity: 8,
            name: "T".into(),
            constraint: Some(Box::new(Type::I32)),
        }));
        assert_ne!(parameter, other);
        let Type::TypeParameter(payload) = &parameter else {
            panic!("the parameter keeps its boxed payload");
        };
        assert_eq!(payload.identity, 7);
        assert_eq!(payload.name, "T");
        assert_eq!(payload.constraint.as_deref(), Some(&Type::I32));
        let union = Type::GenericUnion(vec![Type::Bool, parameter.clone()].into_boxed_slice());
        assert_eq!(union.contained_types(), vec![&Type::Bool, &parameter]);
        for (ty, name) in [
            (parameter, "T"),
            (Type::GenericNumber, "number"),
            (union, "boolean | T"),
        ] {
            assert_eq!(
                display_type(&ty, &|_| "".into(), &|_| "".into(), &|_| "".into()),
                name
            );
            assert_eq!(scalar_size_align(&ty), Some((0, 1)));
            assert!(!ty.is_numeric());
        }
    }

    #[test]
    fn array_elements_preserve_type_precedence() {
        let parameter = Type::TypeParameter(Box::new(TypeParameterType {
            identity: 1,
            name: "T".into(),
            constraint: None,
        }));
        for (element, expected) in [
            (
                Type::Nullable(Box::new(parameter.clone()), Absence::Null),
                "(T | null)[]",
            ),
            (
                Type::Nullable(Box::new(Type::Class(ClassId(0))), Absence::Null),
                "(Box | null)[]",
            ),
            (
                Type::GenericUnion(vec![parameter, Type::Bool].into_boxed_slice()),
                "(T | boolean)[]",
            ),
            (
                Type::Func(Box::new(FuncType {
                    callback_typedef: None,
                    params: vec![Type::Class(ClassId(0))],
                    ret: Type::I32,
                })),
                "((Box) => i32)[]",
            ),
        ] {
            assert_eq!(
                display_type(
                    &Type::array(element),
                    &|_| "Box".into(),
                    &|_| "".into(),
                    &|_| "".into()
                ),
                expected
            );
        }
    }

    #[test]
    fn display_covers_compound_types() {
        let names = |_: ClassId| "Vec3".to_string();
        let enums = |_: EnumId| "Status".to_string();
        let aliases = |_: StringAliasId| "Format".to_string();
        assert_eq!(
            display_type(
                &Type::FixedArray(Box::new(Type::F32), 16),
                &names,
                &enums,
                &aliases
            ),
            "FixedArray<f32, 16>"
        );
        assert_eq!(
            display_type(
                &Type::Nullable(Box::new(Type::Class(ClassId(0))), Absence::Null),
                &names,
                &enums,
                &aliases
            ),
            "Vec3 | null"
        );
        assert_eq!(
            display_type(
                &Type::Func(Box::new(FuncType {
                    callback_typedef: None,
                    params: vec![Type::I32],
                    ret: Type::I32
                })),
                &names,
                &enums,
                &aliases
            ),
            "(i32) => i32"
        );
        assert_eq!(
            display_type(
                &Type::Generator(Box::new(Type::I32)),
                &names,
                &enums,
                &aliases
            ),
            "Generator<i32>"
        );
        assert_eq!(
            display_type(
                &Type::StringAlias(StringAliasId(0)),
                &names,
                &enums,
                &aliases
            ),
            "Format"
        );
    }
}

impl Type {
    /// Returns the non-null discriminant type admitted by §428 rule 1.
    pub fn nullable_switch_discriminant(&self) -> Option<&Type> {
        match self {
            Self::Nullable(inner, absence)
                if matches!(inner.as_ref(), Self::Str)
                    || (*absence == Absence::Null
                        && matches!(inner.as_ref(), Self::StringAlias(_))) =>
            {
                Some(inner)
            }
            _ => None,
        }
    }
}
