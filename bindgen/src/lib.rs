#![warn(missing_docs)]
//! Mirror generator (this project's own `bindgen`,
//! `specs/blocks/compiler.md` §12.2).
//!
//! Reads a C interop header and emits the ambient `.d.ts` boundary mirror
//! per the Q13 boundary typing rules (`specs/blocks/collisions.md` §2),
//! already decided and binding:
//!
//! - opaque handle typedef (`typedef struct X_T *X`) → branded empty
//!   `interface X`;
//! - `/* @subscript-external X */` → retain `X` at every use site and
//!   emit no declaration for it; directives are collected across the whole
//!   header and may follow the first use (§48);
//! - `/* @subscript-cenum C Alias */` → replace direct foreign-function
//!   parameter/return uses of the declared `int32_t` or enum typedef `C`
//!   with the ambient wire-mapped alias `Alias`, declaring neither alias nor
//!   an annotated enum (§51);
//! - struct-pointer / nullable-struct-pointer field → `X | null`;
//! - `(pointer, count)` array-pair descriptor struct → `T[]` at use
//!   sites (no named type emitted);
//! - length-carrying string-view struct (`{ const char*; size_t; }`) →
//!   `string` at use sites (no named type emitted);
//! - enum → an ambient `declare enum` carrying its constant values;
//! - scalar typedef (`typedef <intN> X;` or `typedef float X;` + `static
//!   const X …`) → a type alias of the sized scalar plus one `declare
//!   const NAME: X & V;` per member, where `V` is the C value in that
//!   scalar (§13.2, §364 rule 9, §368 rule 7);
//! - file-scope constant whose canonical C type is a sized integer type,
//!   `float`, or `double` → `declare const NAME: T & V;` in source order,
//!   where `T` is the type that a function signature gives the C type
//!   (§364 rule 10, §368 rule 7), else the scalar of the canonical C type
//!   by its kind, its width, and its sign on the target (§369 rules 1 and
//!   2); the `V` of a float value is the shortest decimal text that reads
//!   back to the same value of `T`, with no exponent (§368 rule 9); a value
//!   that is not finite, and a constant of plain `char`, `_Bool`, an enum
//!   type, a pointer, `long double`, or a 128-bit integer are not in the
//!   mirror (§364 rule 11, §368 rule 10, §369 rule 2);
//! - object-like `#define` of the main file whose expression `(NAME)` at
//!   the end of the header is an integer or a floating constant →
//!   `declare const NAME: T & V;`, one block in source order after the
//!   plain constants (§365, §368 rule 8). clang gives the C type and the
//!   value, and `T` is the type of a plain constant of that C type, or the
//!   scalar alias of the mirror. A function-like macro, an empty macro (an
//!   include guard), a macro that `#undef` removes, a macro of another
//!   expression or of a C type with no type of the form, and a macro with
//!   the name of another mirror declaration are not in the mirror;
//! - a constant or a macro whose name is a reserved word of TypeScript
//!   (`true`, `false`, `let`, …) is not in the mirror (§365 rule 5a);
//! - descriptor-embedded `(count, pointer)` array pair inside a struct
//!   (`size_t <n>Count; const T* <n>;`) → the pointer field becomes `T[]`
//!   with the count elided (§13.2);
//! - adjacent scalar or const registered-handle array-pair function
//!   parameters (`size_t <n>Count, [const] E* <n>`) → one `E[]` parameter,
//!   with the count parameter elided (§27/§34); mutable handles and every
//!   unsupported pair-looking parameter position fail loud;
//! - callback userdata slot (`void*`) → `object | null`;
//! - the supported function-pointer typedef
//!   `(string view, void*, void*) -> void` → a `type` alias; a reachable
//!   callback of every other shape is rejected, while an unreferenced
//!   host-only typedef is omitted (§23.3a);
//! - absorbed string views and descriptors are parameter-only: returning
//!   either aggregate by value is rejected because return provenance has
//!   no mirror vocabulary;
//! - callbacks cross only as mirrored struct fields; direct callback
//!   parameters/returns, callback descriptor elements, and callback fields
//!   in function-free headers are rejected;
//! - every other struct → a boundary `declare class` (C-layout value
//!   struct whose fields may carry the boundary types above);
//! - an explicitly selected completion function (§178) → `Promise<T>`,
//!   with its trailing runtime endpoint omitted and its C result in provenance;
//! - each C function → an ambient `declare function` with the mapped
//!   signature.
//!
//! The output is global ambient (no `import`/`export`), like the
//! language prelude, so its declarations are visible to every program
//! file. It carries a "do not edit" header; regenerating from the same
//! header reproduces it byte-for-byte (the regeneration test).
//!
//! # C provenance directives
//!
//! When a header declares at least one foreign function, the mirror begins
//! with fixed-shape TypeScript comments carrying every C spelling that C
//! emission needs after boundary shapes have been absorbed:
//!
//! ```text
//! // @subscript-c-header include="engine.h"
//! // @subscript-c-external type="EngineDevice"
//! // @subscript-c-cenum typedef="EngineFrameFormat" alias="GPUTextureFormat"
//! // @subscript-c-descriptor function="engineWorldReplaceEntities" parameter="engineStates" aggregate="EngineEntityStateView" element="EngineEntityState" const=true
//! // @subscript-c-scalar-pair function="engineFillBytes" parameter="engineData" element="uint8_t" const=false
//! // @subscript-c-string-view function="engineWorldSetName" parameter="engineName" aggregate="EngineStringView"
//! // @subscript-c-callback typedef="EngineEventCallback" aggregate="EngineStringView" data="engineData" len="engineLen"
//! // @subscript-c-callback-lifetime aggregate="EngineEventInfo"
//! // @subscript-c-completion function="engineRead" result="int32_t"
//! ```
//!
//! The callback-lifetime record names one boundary aggregate that takes
//! the explicit callback lifetime (`specs/blocks/compiler.md` §111 rule
//! 1). The binder input selects it; a header alone never produces it. A
//! mirror carries at most one such record for one aggregate, at the
//! position of that aggregate's C struct declaration. An aggregate
//! without the record has the Context lifetime.
//!
//! Descriptor, scalar-pair, and string-view records name a foreign
//! `function` and its absorbed `parameter`. Callback parameters have no
//! aggregate record:
//! the runtime trampoline uses its own layout-identical string-view struct,
//! so no C emission site consumes that name. Quoted values use
//! JSON-compatible escaping for quotes, backslashes, and control
//! characters. Descriptor/scalar-pair `const` is `true` when the element
//! pointer is const and `false` for a mutable out-array. A consumer may
//! assume one header record, exactly one record per absorbed standalone
//! function parameter, and one callback record per reachable C
//! function-pointer typedef. Descriptor-embedded count/pointer fields have
//! no provenance record because C emission fills their enclosing aggregate
//! positionally.
//! Malformed, duplicate, or missing directives are ingestion errors; a
//! consumer must not reconstruct a C name from a language type.
//!
//! The generator names no external project; every type it recognizes is
//! a declared boundary type, a standard C scalar, or the runtime endpoint. It depends only on
//! `std`. Errors are returned as `Result`, never panics.

mod callback_lifetime;
mod clangfe;
mod completion;
mod cparse;
mod emit;
mod read_lowering;

pub use clangfe::{parse, Alias, CEnumMapping, Constant, ConstantValue, Macro, Parsed};
pub use cparse::{CField, Decl, ParseError};
pub use read_lowering::StructPasses;

/// The binder input beyond the header text and its include spelling.
///
/// The default value selects nothing, so a default run produces the
/// mirror that the header alone defines.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct BindOptions {
    /// Source file path for quoted includes (compiler.md §265 rules 1–3).
    pub source_path: Option<std::path::PathBuf>,
    /// Aggregates that take the explicit callback lifetime, in selection
    /// order (`specs/blocks/compiler.md` §111 rule 1).
    pub explicit_callback_lifetimes: Vec<String>,
    /// Function names and C result spellings selected by `--completion` (§178).
    pub completions: Vec<(String, String)>,
}

impl BindOptions {
    /// Returns options that select no aggregate.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the source file path (compiler.md §265 rules 1–3).
    #[must_use]
    pub fn with_source_path(mut self, path: impl Into<std::path::PathBuf>) -> Self {
        self.source_path = Some(path.into());
        self
    }

    /// Adds one completion function and its C result spelling (§178 rules 4–6).
    ///
    /// The binder rejects a function that it receives two times.
    #[must_use]
    pub fn with_completion(
        mut self,
        function: impl Into<String>,
        result: impl Into<String>,
    ) -> Self {
        self.completions.push((function.into(), result.into()));
        self
    }

    /// Adds one aggregate to the explicit-lifetime selection.
    ///
    /// The binder rejects a name that it receives two times.
    #[must_use]
    pub fn with_explicit_callback_lifetime(mut self, aggregate: impl Into<String>) -> Self {
        self.explicit_callback_lifetimes.push(aggregate.into());
        self
    }
}

/// Generates the ambient `.d.ts` mirror text for a C interop header.
///
/// The header is parsed by the libclang-based frontend
/// ([`clangfe`], `specs/blocks/compiler.md` §13.1).
///
/// # Errors
///
/// Returns a [`ParseError`] when libclang cannot be loaded, when the
/// header fails to parse, when it uses a construct the frontend does not
/// model, when an absorbed descriptor/string-view appears in return
/// position, when a callback appears in an unsupported boundary position,
/// when an external-type directive is unused or conflicts with a local type
/// definition, when a CEnum directive violates its typedef/base/use/collision
/// restrictions, or when a callback typedef reachable from the boundary
/// differs from the supported `(string view, void*, void*) -> void` shape.
pub fn generate(header: &str) -> Result<String, ParseError> {
    generate_for_header(header, "header.h")
}

/// Generates a mirror whose banner and provenance use `include_spelling`.
///
/// `include_spelling` is the basename a host writes inside `#include`,
/// never a filesystem path. The CLI derives it from its input path; this
/// entry point lets in-memory callers supply the same fact explicitly.
///
/// # Errors
///
/// Returns a [`ParseError`] under the same conditions as [`generate`], or
/// when `include_spelling` is empty or contains a path separator or control
/// character.
pub fn generate_for_header(header: &str, include_spelling: &str) -> Result<String, ParseError> {
    generate_with_options(header, include_spelling, &BindOptions::new())
}

/// Generates a mirror from the header, the include spelling, and `options`.
///
/// With the default [`BindOptions`] the output equals
/// [`generate_for_header`] byte for byte.
///
/// # Errors
///
/// Returns a [`ParseError`] under the same conditions as
/// [`generate_for_header`], or when one selected explicit-lifetime
/// aggregate is absent from the header, is absorbed into a boundary type,
/// carries no callback field, or is selected two times.
/// Also rejects completion selections that violate §178 rules 4–6.
pub fn generate_with_options(
    header: &str,
    include_spelling: &str,
    options: &BindOptions,
) -> Result<String, ParseError> {
    if include_spelling.is_empty()
        || include_spelling.contains(['/', '\\'])
        || include_spelling.chars().any(char::is_control)
    {
        return Err(ParseError(format!(
            "header include spelling `{include_spelling}` must be a nonempty basename"
        )));
    }
    let parsed = clangfe::parse_at(header, options.source_path.as_deref())?;
    emit::emit_for_header(
        &parsed,
        include_spelling,
        &options.explicit_callback_lifetimes,
        &options.completions,
    )
}

/// Returns the pass decision (`specs/blocks/compiler.md` §187 rule 3) for
/// each boundary struct that `header` defines, in declaration order: the
/// binder's view of the structs, given to the pass functions of the
/// boundary crate that both code-generation tiers call.
///
/// # Errors
///
/// Returns a [`ParseError`] when libclang cannot parse the header, or when
/// a struct holds a malformed count-first pair.
pub fn boundary_passes(header: &str) -> Result<Vec<StructPasses>, ParseError> {
    let parsed = clangfe::parse(header)?;
    read_lowering::boundary_passes(&parsed)
}

#[cfg(test)]
mod source_path_tests {
    use super::{generate_with_options, BindOptions};
    use std::path::PathBuf;

    struct TestDir(PathBuf);

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    // compiler.md §265 rules 1–4 and acceptance 5: text input uses the supplied source directory.
    #[test]
    fn source_path_resolves_sibling_include() {
        let unique = format!(
            "subscript-s265-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let directory = TestDir(std::env::temp_dir().join(&unique));
        std::fs::create_dir(&directory.0).unwrap();
        let sibling = format!("{unique}.h");
        assert!(!std::env::current_dir().unwrap().join(&sibling).exists());
        std::fs::write(
            directory.0.join(&sibling),
            "typedef int SiblingInt;\nvoid sibling_only(void);\n",
        )
        .unwrap();
        let header = format!(
            "#include \"{sibling}\"\n/* @subscript-external SiblingInt */\nSiblingInt api(SiblingInt value);\n"
        );
        let options = BindOptions::new().with_source_path(directory.0.join("api.h"));
        let mirror = generate_with_options(&header, "api.h", &options).unwrap();
        assert!(mirror.contains("api"), "{mirror}");
        assert!(!mirror.contains("sibling_only"), "{mirror}");
        assert!(!mirror.contains("type SiblingInt"), "{mirror}");
        let error = generate_with_options(&header, "api.h", &BindOptions::new()).unwrap_err();
        assert!(
            error.0.contains(&format!("'{sibling}' file not found")),
            "{error}"
        );
    }
}

#[cfg(test)]
mod graph_test {
    use crate::{
        clangfe::Parsed,
        cparse::{CField, Decl},
        emit::Kind,
    };
    use std::collections::HashMap;
    thread_local! { pub static CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }
    pub fn measure(mut run: impl FnMut(&Parsed, &HashMap<String, Kind>)) {
        for depth in [16, 20, 24] {
            let mut parsed = Parsed::default();
            let mut registry = HashMap::new();
            for i in 0..=depth {
                let name = format!("S{i}");
                registry.insert(name.clone(), Kind::Boundary);
                let fields = if i == depth {
                    vec![]
                } else {
                    (0..2)
                        .map(|j| CField {
                            base: format!("S{}", i + 1),
                            name: format!("f{j}"),
                            pointer: false,
                            is_const: false,
                            nullable: false,
                            array_len: None,
                        })
                        .collect()
                };
                parsed.decls.push(Decl::Struct { name, fields });
            }
            CALLS.set(0);
            let start = std::time::Instant::now();
            run(&parsed, &registry);
            eprintln!(
                "depth={depth} calls={} time={:?}",
                CALLS.get(),
                start.elapsed()
            );
            if depth == 24 {
                assert!(CALLS.get() <= 4 * (depth + 1));
            }
        }
    }
}
