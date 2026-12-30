//! Diagnostic emission retains the named rejection site.
use super::{Checker, Diagnostic, Divergence, Pos, RejectionSite};

impl Checker<'_> {
    // §447 rule 7: show both absence and value tests.
    pub(in crate::check) fn reject_truth_test(
        &mut self,
        site: RejectionSite,
        message: String,
        pos: Pos,
        ty: &crate::types::Type,
    ) {
        use crate::types::Type;
        let mut diagnostic = diagnostic(site, message, pos);
        if let Type::Nullable(inner, absence) = self.apparent_type(ty) {
            let inner = self.apparent_type(&inner);
            if inner == Type::Str {
                diagnostic.example = Some(if absence == crate::types::Absence::Undefined {
                    &OPTIONAL_STRING_TEST
                } else {
                    &NULLABLE_STRING_TEST
                });
            } else if matches!(inner, Type::StringAlias(_)) {
                diagnostic.example = Some(if absence == crate::types::Absence::Undefined {
                    &OPTIONAL_ALIAS_TEST
                } else {
                    &NULLABLE_ALIAS_TEST
                });
            } else if inner.is_numeric() {
                diagnostic.example = Some(&OPTIONAL_NUMBER_TEST);
            }
        }
        self.diags.push(diagnostic);
    }

    pub(in crate::check) fn reject_subset(
        &mut self,
        site: RejectionSite,
        message: impl Into<String>,
        pos: Pos,
    ) {
        self.diags.push(diagnostic(site, message, pos));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RejectionClass {
    Diverges(Divergence),
    TscRejects,
    // A host input error, not a subset rejection (compiler.md §267 rule 5).
    ProgramInput,
}

impl RejectionClass {
    pub(crate) fn divergence(self) -> Option<Divergence> {
        match self {
            Self::Diverges(variant) => Some(variant),
            Self::TscRejects | Self::ProgramInput => None,
        }
    }
}

pub(crate) fn diagnostic(site: RejectionSite, message: impl Into<String>, pos: Pos) -> Diagnostic {
    // A message names a declaration by its source spelling: a hidden
    // local function name (compiler.md §207.1 rule 3) and every other
    // identity marker leave the text.
    let message = crate::hir::source_name(&message.into());
    #[cfg(test)]
    crate::check::rejection_total::record_site(site, &message, &pos);
    let (code, class) = site.class();
    let mut diagnostic = Diagnostic::new(code, message, pos);
    diagnostic.divergence = class.divergence();
    diagnostic.example = site.example();
    if matches!(
        site,
        RejectionSite::FunctionValueArgumentCount
            | RejectionSite::FunctionValueOptionalArgumentCount
    ) {
        diagnostic.note =
            Some("Pass every argument, or call a declaration with a default directly.");
    }
    match site {
        RejectionSite::Api(crate::ambient::ApiRejectionId::DateLocalGetYear, _) => diagnostic.note = Some("Use `date.getUTCFullYear()` to read the UTC year."),
        RejectionSite::Api(crate::ambient::ApiRejectionId::FormGroupBy, _) => diagnostic.note = Some("Object groups have no admitted type. Use `Map.groupBy(items, callback)`."),
        RejectionSite::ContextBytesTypeCount => diagnostic.note = Some("Each byte conversion has one target type. Use `Context.bytesOf<T>(value)`, `Context.bytesInto<T>(value, target, offset)`, or `Context.fromBytes<T>(bytes, offset)`."),
        RejectionSite::NumberMethodArgumentCount => diagnostic.note = Some("Use zero or one argument for `x.toFixed(digits)` and `x.toExponential(digits)`, or exactly one for `x.toString(radix)` and `x.toPrecision(digits)`."),
        RejectionSite::ContextBytesArgumentCount => diagnostic.note = Some("Use one argument for `Context.bytesOf<T>(value)`, three for `Context.bytesInto<T>(value, target, offset)`, or two for `Context.fromBytes<T>(bytes, offset)`."),
        RejectionSite::ArrayFromArgumentCount => diagnostic.note = Some("Use exactly one source argument: `Array.from(source)`."),
        RejectionSite::NumberPredicateCount => diagnostic.note = Some("Use exactly one f64 argument: `Number.isFinite(value)`, `Number.isNaN(value)`, `Number.isInteger(value)`, or `Number.isSafeInteger(value)`."),
        RejectionSite::JsonParseCount => diagnostic.note = Some("Use exactly one text argument: `JSON.parse<T>(text)`."),
        RejectionSite::JsonParseTypeCount => diagnostic.note = Some("JSON parsing has one target type. Use `JSON.parse<T>(text)`."),
        RejectionSite::ForOfKeys => diagnostic.note = Some("FixedArray has no iterator view methods. Iterate values with `for (const value of items)`, or indices with `for (let i: i32 = 0; i < items.length; i++)`."),
        RejectionSite::NullableMemberLoopHead
        | RejectionSite::NullableCallLoopHead
        | RejectionSite::NullableNominalAssignmentLoopHead => diagnostic.note = Some("The narrowing before the loop does not hold in the loop, because the loop stores this location. Copy the value into a `const` local before the loop. Or test the value for null again before this use."),
        RejectionSite::MethodValueTruthTest => diagnostic.note = Some("A method is never null. Call it without the test."),
        RejectionSite::IncompatibleNominalAssignment => diagnostic.note = Some("Classes are nominal. Make an object of the declared class."),
        RejectionSite::DisjointLiteralAliasAssignment => diagnostic.note = Some("Assign a literal member of the target alias."),
        RejectionSite::ImmediateShadowedNameRead => diagnostic.note = Some("A later local declaration hides the outer name. Give the local another name."),
        RejectionSite::ClassReadBeforeDeclaration => diagnostic.note = Some("Move the declaration before the code that uses it."),
        RejectionSite::TaskGroupGeneratorBody => {
            diagnostic.rule = Some("A generator body cannot use a TaskGroup because a dropped iterator has no scope exit.");
        }
        RejectionSite::AsyncArrowCapture => diagnostic.rule = Some("An async arrow owns its captures by value. If a write of a binding can run after the arrow starts, copy the binding into a const or use a class field."),
        RejectionSite::AwaitIndirectCall => diagnostic.note = Some("Call the synchronous function without await, or await a function that returns an async handle."),
        _ => {}
    }
    diagnostic
}

pub(crate) fn async_receiver_diagnostic(pos: Pos) -> Diagnostic {
    let mut diagnostic = diagnostic(
        RejectionSite::AsyncArrowReceiverCapture,
        crate::check::diagnostic_text::RECEIVER_MESSAGE,
        pos,
    );
    diagnostic.rule = Some(crate::check::diagnostic_text::RECEIVER_RULE);
    diagnostic
}

/// A synchronous reaction callback that captures `this` (§186 rule 4).
pub(crate) fn reaction_receiver_diagnostic(method: &str, pos: Pos) -> Diagnostic {
    let mut diagnostic = diagnostic(
        RejectionSite::ReactionReceiverCapture,
        format!("a `.{method}(...)` callback cannot capture `this`; copy the needed field into a `const` first"),
        pos,
    );
    diagnostic.rule = Some(crate::check::diagnostic_text::REACTION_RECEIVER_RULE);
    diagnostic
}

// §447 rule 7: each alternative states which values the test excludes.
const NULLABLE_STRING_TEST: crate::divergence::DivergenceEntry = crate::divergence::DivergenceEntry {
    ts: "function f(s: string | null): void { if (s) {} }",
    subscript: "function f(s: string | null): void { if (s !== null) {} if (s !== null && s !== \"\") {} }",
    why: "A nullable string can contain the empty string. Select an absence test or an absence and empty-string test.",
    collision: "C24",
};
const OPTIONAL_NUMBER_TEST: crate::divergence::DivergenceEntry = crate::divergence::DivergenceEntry {
    ts: "function f(n?: i32): void { if (n) {} }",
    subscript: "function f(n?: i32): void { if (n !== undefined) {} if (n !== undefined && n !== 0) {} }",
    why: "An optional number can contain zero. Select an absence test or an absence and zero test.",
    collision: "C24",
};

const OPTIONAL_STRING_TEST: crate::divergence::DivergenceEntry = crate::divergence::DivergenceEntry {
    ts: "function f(s?: string): void { if (s) {} }",
    subscript: "function f(s?: string): void { if (s !== undefined) {} if (s !== undefined && s !== \"\") {} }",
    why: "An optional string can contain the empty string. Select an absence test or an absence and empty-string test.",
    collision: "C24",
};

const NULLABLE_ALIAS_TEST: crate::divergence::DivergenceEntry =
    crate::divergence::DivergenceEntry {
        ts: "type Tag = \"\" | \"yes\"; function f(t: Tag | null): void { if (t) {} }",
        subscript:
            "type Tag = \"\" | \"yes\"; function f(t: Tag | null): void { if (t !== null) {} }",
        why: "Test the absence of the alias value explicitly.",
        collision: "C24",
    };
const OPTIONAL_ALIAS_TEST: crate::divergence::DivergenceEntry =
    crate::divergence::DivergenceEntry {
        ts: "type Tag = \"\" | \"yes\"; function f(t?: Tag): void { if (t) {} }",
        subscript:
            "type Tag = \"\" | \"yes\"; function f(t?: Tag): void { if (t !== undefined) {} }",
        why: "Test the absence of the alias value explicitly.",
        collision: "C24",
    };

#[cfg(test)]
pub(in crate::check) const TRUTH_EXAMPLES: [crate::divergence::DivergenceEntry; 5] = [
    NULLABLE_STRING_TEST,
    OPTIONAL_NUMBER_TEST,
    OPTIONAL_STRING_TEST,
    NULLABLE_ALIAS_TEST,
    OPTIONAL_ALIAS_TEST,
];
