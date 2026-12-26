use super::*;

/// A resolved function signature.
#[derive(Debug, Clone)]
pub(crate) struct FnSig<'p> {
    /// The cached result pattern before caller substitution (compiler.md §335 rule 1b).
    pub result_template: Option<Type>,
    /// True when the source signature declares type parameters.
    pub generic: bool,
    pub params: Vec<ParamSig<'p>>,
    /// Return type; `Generator<Y>` for generators once the yield type is
    /// inferred from the body.
    pub ret: Type,
    pub is_generator: bool,
    /// True for a Q34 poll-driven async function. `ret` is the fulfilled
    /// type inside the required source-level `Promise<ret>` annotation.
    pub is_async: bool,
    /// True once the generator yield type is known (compiler.md §418 rule 7).
    pub yield_known: bool,
}
