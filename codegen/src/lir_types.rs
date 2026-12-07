//! Shared LIR type classifications used by both code-generation tiers.

use std::collections::HashSet;

use subscript_compiler::{hir, lir as l};
use subscript_compiler::{ClassId, Type};
use subscript_runtime::TrapKind;

fn internal(message: impl AsRef<str>) -> String {
    format!("internal error: {}", message.as_ref())
}

pub(crate) fn runtime_trap_kind(kind: &l::TrapKind) -> Option<TrapKind> {
    Some(match kind {
        l::TrapKind::Allocation => TrapKind::AllocationFailure,
        l::TrapKind::Call | l::TrapKind::Raise(_) => return None,
        l::TrapKind::Unreachable => TrapKind::UnreachableReached,
        l::TrapKind::DivisionByZero => TrapKind::DivisionByZero,
        l::TrapKind::IndexRead | l::TrapKind::IndexWrite => TrapKind::IndexOutOfBounds,
        l::TrapKind::NullNarrowing => TrapKind::NullNarrowing,
        l::TrapKind::GeneratorDoneValue => TrapKind::GeneratorDoneValue,
        l::TrapKind::SharedNullNarrowing => TrapKind::SharedNullNarrowing,
        l::TrapKind::ClassMismatch(_) => TrapKind::ClassMismatch,
        l::TrapKind::DevOnlyLifetime(_) => TrapKind::UseAfterDelete,
        l::TrapKind::DevOnlyRelease(_) => TrapKind::DoubleDelete,
        l::TrapKind::DevReloadOnlyStaleCoroutine => TrapKind::StaleCoroutine,
        l::TrapKind::WireEnumValue(_) => TrapKind::WireEnumUnknownValue,
        l::TrapKind::DisposeRaisedDuringExit => TrapKind::DisposeRaisedDuringExit,
    })
}

fn runtime_trap_matches_lir(runtime: TrapKind, lir: &l::TrapKind) -> bool {
    if runtime_trap_kind(lir) == Some(runtime) {
        return true;
    }
    match runtime {
        TrapKind::DoubleDelete | TrapKind::InvalidDelete => {
            matches!(lir, l::TrapKind::DevOnlyRelease(_))
        }
        TrapKind::CallbackUserdataFreed
        | TrapKind::EmptyPop
        | TrapKind::StringSlice
        | TrapKind::Internal
        | TrapKind::DateRange
        | TrapKind::StrRange
        | TrapKind::NumberRange
        | TrapKind::JsonNumber
        | TrapKind::JsonCycle
        | TrapKind::Regex
        | TrapKind::RegexBudget
        | TrapKind::TaskGroup
        | TrapKind::WorkerTrapped
        | TrapKind::PromiseRaceEmpty => *lir == l::TrapKind::Call,
        _ => false,
    }
}

/// What [`runtime_trap_site`] answers for one recorded trap kind
/// (§112 rule 2). The three answers are apart, because the interpreter
/// reports a different position for each one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrapSite<'s> {
    /// The LIR trap site of the running function that carries this
    /// kind. Its own position is the report.
    Site(&'s l::Trap),
    /// This kind has no script site, so the report carries the reserved
    /// entry of §112 rule 1.
    NoScriptSite,
    /// No site of the running function carries this kind, so the report
    /// keeps the instruction that ran.
    NoMatch,
}

/// The LIR trap site the interpreter reports for one recorded runtime
/// trap kind.
///
/// This map is not a position table (§112 rule 2): a LIR trap site
/// carries its own position, and no recorded id resolves here. A kind
/// that matches no site by name takes the `Call` site as the fallback
/// arm.
pub(crate) fn runtime_trap_site(runtime: TrapKind, sites: &[l::Trap]) -> TrapSite<'_> {
    if runtime == TrapKind::CallbackRegistrationEnded {
        // §112 rule 2: a fire through a registration the host released
        // enters no script code, so this kind has no LIR site. The arm
        // names the kind, and it answers before the fallback arm.
        return TrapSite::NoScriptSite;
    }
    sites
        .iter()
        .find(|site| runtime_trap_matches_lir(runtime, &site.kind))
        .or_else(|| sites.iter().find(|site| site.kind == l::TrapKind::Call))
        .map_or(TrapSite::NoMatch, TrapSite::Site)
}

/// Whether `pop()` or `shift()` on an array of `element` gives the
/// absent value on an empty array instead of the trap (compiler.md
/// §196.1). The result is then `element` made nullable; a nullable
/// `element` keeps its own type and the trap.
pub(crate) fn removal_gives_absent(element: &Type, result: Option<&l::ValueType>) -> bool {
    matches!(result, Some(l::ValueType::Data(Type::Nullable(inner, _))) if **inner == *element)
}

pub(crate) fn data_type(ty: &l::ValueType) -> Result<&Type, String> {
    match ty {
        l::ValueType::Data(ty) => Ok(ty),
        other => Err(internal(format!("expected a data type, found {other:?}"))),
    }
}

pub(crate) fn value_type(function: &l::Function, id: l::ValueId) -> Result<&l::ValueType, String> {
    function
        .values
        .get(id.0 as usize)
        .filter(|value| value.id == id)
        .map(|value| &value.ty)
        .ok_or_else(|| internal(format!("value {} is missing", id.0)))
}

pub(crate) fn operand_type(
    function: &l::Function,
    operand: &l::Operand,
) -> Result<l::ValueType, String> {
    Ok(match operand {
        l::Operand::Value(value) => value_type(function, *value)?.clone(),
        l::Operand::Constant(constant) => l::ValueType::Data(constant.ty.clone()),
    })
}

/// The operand type required by a foreign parameter declaration (compiler.md §324 rule 5).
pub(crate) fn foreign_parameter_type(declared: &Type) -> l::ValueType {
    match declared {
        Type::FixedArray(..) => l::ValueType::Address(l::AddressType {
            pointee: declared.clone(),
            array_base: None,
        }),
        _ => l::ValueType::Data(declared.clone()),
    }
}

pub(crate) fn foreign_parameter_type_matches(
    module: &l::Module,
    actual: &l::ValueType,
    declared: &Type,
) -> bool {
    if matches!(declared, Type::FixedArray(..)) {
        return matches!(actual, l::ValueType::Address(address) if &address.pointee == declared);
    }
    if actual == &l::ValueType::Data(declared.clone()) {
        return true;
    }
    let l::ValueType::Address(address) = actual else {
        return false;
    };
    value_box_class(module, declared).is_some_and(|class| {
        module
            .classes
            .get(class.0)
            .is_some_and(|definition| definition.is_boundary)
            && address.pointee == Type::Class(class)
    })
}

pub(crate) fn explicit_parameters(function: &l::Function) -> impl Iterator<Item = &l::Parameter> {
    function
        .parameters
        .iter()
        .filter(|parameter| parameter.kind == l::ParameterKind::Explicit)
}

/// The captures that a lambda borrows from a stack environment. A lambda
/// that owns its environment has none (`compiler.md` §181, §186 rule 4).
pub(crate) fn borrowed_capture_parameters(
    function: &l::Function,
) -> impl Iterator<Item = &l::Parameter> {
    function
        .parameters
        .iter()
        .filter(|parameter| parameter.kind == l::ParameterKind::Capture)
}

pub(crate) fn capture_parameters(function: &l::Function) -> impl Iterator<Item = &l::Parameter> {
    function.parameters.iter().filter(|parameter| {
        matches!(
            parameter.kind,
            l::ParameterKind::Capture | l::ParameterKind::OwnedEnvironment
        )
    })
}

pub(crate) fn lir_class_is_value(module: &l::Module, class: ClassId) -> bool {
    module
        .classes
        .get(class.0)
        .is_some_and(|definition| definition.id == class && definition.is_value)
}

pub(crate) trait ValueBoxModule {
    fn is_value_box_class(&self, class: ClassId) -> bool;
}

impl ValueBoxModule for l::Module {
    fn is_value_box_class(&self, class: ClassId) -> bool {
        self.classes
            .get(class.0)
            .is_some_and(|definition| definition.id == class && definition.is_value)
    }
}

impl ValueBoxModule for hir::Module {
    fn is_value_box_class(&self, class: ClassId) -> bool {
        self.classes
            .get(class.0)
            .is_some_and(|definition| definition.is_value)
    }
}

pub(crate) fn value_box_class(module: &impl ValueBoxModule, ty: &Type) -> Option<ClassId> {
    let Type::Nullable(inner, _) = ty else {
        return None;
    };
    let Type::Class(class) = inner.as_ref() else {
        return None;
    };
    module.is_value_box_class(*class).then_some(*class)
}

/// The runtime kind of an array element: the one table of
/// `hir::ArrElemKind::of` (§218.1 rule 3).
pub(crate) fn array_element_kind(module: &l::Module, ty: &Type) -> Result<u32, String> {
    subscript_compiler::hir::ArrElemKind::of(ty, &|class| lir_class_is_value(module, class))
        .map(subscript_compiler::hir::ArrElemKind::code)
        .ok_or_else(|| format!("internal error: array element type {ty:?} has no runtime kind"))
}

pub(crate) fn array_format_kind(ty: &Type) -> Result<u32, String> {
    Ok(match ty {
        Type::I32 | Type::Enum(_) => 0,
        Type::U32 => 1,
        Type::I64 => 2,
        Type::U64 => 3,
        Type::F32 => 4,
        Type::F64 => 5,
        Type::Bool => 6,
        Type::Str => 7,
        Type::I8 => 8,
        Type::U8 => 9,
        Type::I16 => 10,
        Type::U16 => 11,
        Type::F16 => 12,
        other => {
            return Err(format!(
                "internal error: array element {other:?} is not formattable"
            ));
        }
    })
}

pub(crate) fn association_key_kind(module: &l::Module, ty: &Type) -> Result<u32, String> {
    Ok(match ty {
        Type::I8
        | Type::U8
        | Type::I16
        | Type::U16
        | Type::I32
        | Type::U32
        | Type::I64
        | Type::U64
        | Type::Bool
        | Type::Enum(_)
        | Type::Date => 0,
        Type::F32 => 1,
        Type::F64 => 2,
        Type::Str => 3,
        Type::Class(class) if !lir_class_is_value(module, *class) => 4,
        other => {
            return Err(format!(
                "internal error: Map/Set key type {other:?} has no runtime kind"
            ));
        }
    })
}

fn boundary_class(module: &l::Module, class: ClassId) -> Result<&l::Class, String> {
    module
        .classes
        .get(class.0)
        .filter(|definition| definition.id == class)
        .ok_or_else(|| format!("internal error: boundary class {} is missing", class.0))
}

fn boundary_class_contains_pointer_inner(
    module: &l::Module,
    class: ClassId,
    visiting: &mut HashSet<ClassId>,
) -> Result<bool, String> {
    let definition = boundary_class(module, class)?;
    if !definition.is_value || !visiting.insert(class) {
        return Ok(false);
    }
    let mut result = false;
    for field in &definition.fields {
        result = match &field.ty {
            Type::Nullable(inner, _) => {
                matches!(inner.as_ref(), Type::Class(inner) if lir_class_is_value(module, *inner))
            }
            Type::Class(inner) if lir_class_is_value(module, *inner) => {
                boundary_class_contains_pointer_inner(module, *inner, visiting)?
            }
            Type::Array(element) => match element.as_ref() {
                Type::Class(inner) if lir_class_is_value(module, *inner) => {
                    boundary_class_contains_pointer_inner(module, *inner, visiting)?
                }
                _ => false,
            },
            _ => false,
        };
        if result {
            break;
        }
    }
    visiting.remove(&class);
    Ok(result)
}

pub(crate) fn boundary_class_contains_pointer(
    module: &l::Module,
    class: ClassId,
) -> Result<bool, String> {
    boundary_class_contains_pointer_inner(module, class, &mut HashSet::new())
}

/// Each function value whose content reaches a `Return` of `function`: a returned
/// operand, an edge argument of a block parameter in the set, and the
/// operand of a `Copy` whose result is in the set. A function value in the
/// set keeps the environment that it got: a copy into storage of the frame
/// does not outlive the return (compiler.md §371 rule 5b).
pub(crate) fn returned_function_values(
    function: &l::Function,
) -> std::collections::HashSet<l::ValueId> {
    let mut work = Vec::new();
    for block in &function.blocks {
        if let l::Terminator::Return {
            value: Some(l::Operand::Value(value)),
            ..
        } = &block.terminator
        {
            work.push(*value);
        }
    }
    let is_function_value = |value: l::ValueId| {
        function.values.get(value.0 as usize).is_some_and(
            |value| matches!(&value.ty, l::ValueType::Data(ty) if ty.function_type().is_some()),
        )
    };
    work.retain(|value| is_function_value(*value));
    function_value_sources(function, work)
}

/// The function values that reach one of `roots` through a `Copy` or a
/// block parameter, with the roots.
pub(crate) fn function_value_sources(
    function: &l::Function,
    mut work: Vec<l::ValueId>,
) -> std::collections::HashSet<l::ValueId> {
    let mut returned = std::collections::HashSet::new();
    let is_function_value = |value: l::ValueId| {
        function.values.get(value.0 as usize).is_some_and(
            |value| matches!(&value.ty, l::ValueType::Data(ty) if ty.function_type().is_some()),
        )
    };
    if work.is_empty() {
        return returned;
    }
    // One pass gives the sources of each value: the operand of a `Copy`
    // and the edge arguments of a block parameter.
    let mut sources: std::collections::HashMap<l::ValueId, Vec<l::ValueId>> =
        std::collections::HashMap::new();
    for block in &function.blocks {
        for instruction in &block.instructions {
            if let (Some(result), l::InstructionKind::Copy, Some(l::Operand::Value(source))) = (
                instruction.result,
                &instruction.kind,
                instruction.operands.first(),
            ) {
                sources.entry(result).or_default().push(*source);
            }
        }
        for target in block.terminator.targets() {
            let parameters = &function.blocks[target.block.0 as usize].parameters;
            for (argument, parameter) in target.arguments.iter().zip(parameters) {
                if let l::Operand::Value(source) = argument {
                    sources.entry(*parameter).or_default().push(*source);
                }
            }
        }
    }
    while let Some(value) = work.pop() {
        if !is_function_value(value) || !returned.insert(value) {
            continue;
        }
        if let Some(values) = sources.get(&value) {
            work.extend(values.iter().copied());
        }
    }
    returned
}

#[cfg(test)]
mod tests {
    use subscript_compiler::StringAliasId;

    use super::*;

    #[test]
    fn every_lir_trap_kind_has_its_recorded_runtime_kind() {
        let cases = [
            (l::TrapKind::Allocation, Some(TrapKind::AllocationFailure)),
            (l::TrapKind::Call, None),
            (l::TrapKind::Raise(l::RaiseEdge::Propagate), None),
            (l::TrapKind::Unreachable, Some(TrapKind::UnreachableReached)),
            (l::TrapKind::DivisionByZero, Some(TrapKind::DivisionByZero)),
            (l::TrapKind::IndexRead, Some(TrapKind::IndexOutOfBounds)),
            (l::TrapKind::IndexWrite, Some(TrapKind::IndexOutOfBounds)),
            (l::TrapKind::NullNarrowing, Some(TrapKind::NullNarrowing)),
            (
                l::TrapKind::SharedNullNarrowing,
                Some(TrapKind::SharedNullNarrowing),
            ),
            (
                l::TrapKind::ClassMismatch(ClassId(2)),
                Some(TrapKind::ClassMismatch),
            ),
            (
                l::TrapKind::DevOnlyLifetime(0),
                Some(TrapKind::UseAfterDelete),
            ),
            (l::TrapKind::DevOnlyRelease(0), Some(TrapKind::DoubleDelete)),
            (
                l::TrapKind::DevReloadOnlyStaleCoroutine,
                Some(TrapKind::StaleCoroutine),
            ),
            (
                l::TrapKind::WireEnumValue(StringAliasId(3)),
                Some(TrapKind::WireEnumUnknownValue),
            ),
            (
                l::TrapKind::DisposeRaisedDuringExit,
                Some(TrapKind::DisposeRaisedDuringExit),
            ),
        ];
        assert_eq!(cases.len(), 15);
        for (lir, runtime) in cases {
            assert_eq!(runtime_trap_kind(&lir), runtime, "{lir:?}");
        }

        let call = l::Trap {
            kind: l::TrapKind::Call,
            pos: subscript_compiler::Pos::new("call.ts", 7, 11),
        };
        assert_eq!(
            runtime_trap_site(TrapKind::UnreachableReached, &[call]),
            TrapSite::Site(&l::Trap {
                kind: l::TrapKind::Call,
                pos: subscript_compiler::Pos::new("call.ts", 7, 11),
            })
        );
    }

    /// §112 rule 2: the map from a recorded kind to a LIR trap site
    /// answers three ways, and the interpreter reports a different
    /// position for each. The map is not a position table: each site
    /// carries its own position, and no recorded id resolves here.
    ///
    /// Cost: under 1 ms. The test builds two site lists and reads them.
    #[test]
    fn the_trap_site_map_answers_a_site_no_script_site_or_no_match() {
        let call = l::Trap {
            kind: l::TrapKind::Call,
            pos: subscript_compiler::Pos::new("call.ts", 7, 11),
        };
        let lifetime = l::Trap {
            kind: l::TrapKind::DevOnlyRelease(0),
            pos: subscript_compiler::Pos::new("call.ts", 9, 3),
        };
        let sites = [call.clone(), lifetime.clone()];

        // (1) A site: the kind matches one by name, not through the
        // fallback arm.
        assert_eq!(
            runtime_trap_site(TrapKind::CallbackUserdataFreed, &sites),
            TrapSite::Site(&call),
            "callback-userdata-freed maps by name"
        );
        // The firing control for the fallback arm: a kind that matches
        // no site by name still answers the `Call` site.
        assert_eq!(
            runtime_trap_site(TrapKind::EmptyPop, &sites),
            TrapSite::Site(&call),
            "a call-only kind reaches the fallback arm"
        );

        // (2) No script site: the kind answers before the fallback arm,
        // although this list holds the `Call` site that arm reads.
        assert!(
            sites.iter().any(|site| site.kind == l::TrapKind::Call),
            "the fallback arm has a site to answer with"
        );
        assert_eq!(
            runtime_trap_site(TrapKind::CallbackRegistrationEnded, &sites),
            TrapSite::NoScriptSite,
            "§112 rule 2 answers no script site for this kind"
        );

        // (3) No match: the kind matches no site, and no `Call` site
        // exists for the fallback arm.
        assert_eq!(
            runtime_trap_site(TrapKind::EmptyPop, std::slice::from_ref(&lifetime)),
            TrapSite::NoMatch,
            "a kind with no site and no fallback answers no match"
        );
        // The firing control: the same kind over the same list with the
        // `Call` site added answers that site.
        assert_eq!(
            runtime_trap_site(TrapKind::EmptyPop, &[lifetime, call]),
            TrapSite::Site(&l::Trap {
                kind: l::TrapKind::Call,
                pos: subscript_compiler::Pos::new("call.ts", 7, 11),
            })
        );
    }

    /// compiler.md §196.1: a result that is the element made nullable
    /// gives the absent value; a nullable element keeps the trap.
    ///
    /// Cost: under 1 ms. The test compares four type pairs.
    #[test]
    fn removal_gives_absent_only_for_the_element_made_nullable() {
        let class = Type::Class(ClassId(0));
        let nullable = Type::Nullable(Box::new(class.clone()), subscript_compiler::Absence::Null);
        let data = |ty: &Type| l::ValueType::Data(ty.clone());
        assert!(removal_gives_absent(&class, Some(&data(&nullable))));
        assert!(!removal_gives_absent(&class, Some(&data(&class))));
        assert!(!removal_gives_absent(&nullable, Some(&data(&nullable))));
        assert!(!removal_gives_absent(&Type::I32, Some(&data(&Type::I32))));
        assert!(!removal_gives_absent(&class, None));
    }
}
