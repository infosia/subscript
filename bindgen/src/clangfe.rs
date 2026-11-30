//! libclang-based C frontend (`specs/blocks/compiler.md` §13.1). It is the
//! shipped frontend for [`crate::generate`]. It parses a real C header —
//! including preprocessor `#define`s, function/nullable attribute macros,
//! doc comments, `typedef`, nested structs, function-pointer typedefs,
//! `static const` constants, enums, and scalar (flag) typedefs — into the
//! [`CField`]/[`Decl`] internal representation that
//! [`crate::emit`](../emit/index.html) consumes, plus the production-C
//! facts in [`Parsed`].
//!
//! # libclang location
//!
//! The `clang-sys` `runtime` feature dlopens libclang at run time. The
//! shared library is located by `clang-sys`'s own search, which honours
//! the `LIBCLANG_PATH` environment variable first and otherwise searches
//! the platform defaults (on macOS this includes the Command Line Tools
//! directory `…/CommandLineTools/usr/lib`). As a documented fallback, when
//! `LIBCLANG_PATH` is unset this module points it at that Command Line
//! Tools directory *only when the library actually exists there*, so the
//! path never breaks a machine that keeps libclang elsewhere (set
//! `LIBCLANG_PATH` to override). A missing libclang is a returned error,
//! never a panic.

// The clang-sys cursor/type-kind constants (`CXType_Record`,
// `CXCursor_TypedefDecl`, …) are external binding names, not ours; matching
// them in patterns trips the style-only `non_upper_case_globals` lint. This
// allow is scoped to this frontend module and covers only those names.
#![allow(non_upper_case_globals)]

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::Path;
use std::sync::Once;

use clang_sys::*;

use crate::cparse::{CField, Decl, ParseError};

mod macro_value;
#[cfg(test)]
mod tests;

/// Everything the frontend extracts from a header: the boundary
/// declarations consumed by the emitter, plus the production-C facts
/// (macros, constants, scalar/flag typedef aliases, doc comments).
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct Parsed {
    /// Boundary declarations in source order (the emitter's input).
    pub decls: Vec<Decl>,
    /// Type names supplied by `@subscript-external` header comments, in
    /// directive order. They remain references in the mirror and never
    /// produce declarations there (compiler.md §48).
    pub externals: Vec<String>,
    /// C typedef-to-ambient-alias mappings supplied by
    /// `@subscript-cenum <typedef> <alias>` header comments, in directive
    /// order. The emitter references the alias and declares neither it nor
    /// an annotated enum typedef (compiler.md §51).
    pub cenums: Vec<CEnumMapping>,
    /// Named struct/union/enum tags defined in the main file. The emitter
    /// does not consume bare tag declarations, but external-type validation
    /// uses this list to reject a name owned by the same header.
    pub local_type_definitions: Vec<String>,
    /// `#define` macros defined in the main file, in source order.
    pub macros: Vec<Macro>,
    /// File-scope constants (`static const …`, `const …`) with an integer
    /// or a floating value, in source order.
    pub constants: Vec<Constant>,
    /// Object-like macros of the main file whose expression `(NAME)` at
    /// the end of the header is an integer or a floating constant, with the
    /// C type and
    /// the value that clang gives that expression, in source order
    /// (compiler.md §365 rules 1 and 2).
    pub macro_constants: Vec<Constant>,
    /// Scalar `typedef`s that are not structs/enums/handles/function
    /// pointers — e.g. a flag typedef `typedef uint64_t XFlags;`.
    pub aliases: Vec<Alias>,
    /// Raw doc comments keyed by the declared name they document.
    pub docs: Vec<(String, String)>,
    /// `typedef` declarations from included headers that are not system
    /// headers, in source order. The emitter emits none of them. The read
    /// scan classifies an external struct (§48) by its definition here
    /// (`specs/blocks/compiler.md` §187 rule 3).
    pub included_decls: Vec<Decl>,
    /// Scalar `typedef` aliases from the same included headers.
    pub included_aliases: Vec<Alias>,
    /// Names of the included `typedef`s that the frontend does not model.
    pub included_unmodeled: Vec<String>,
}

/// A `#define` macro definition seen in the main file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Macro {
    /// Macro name.
    pub name: String,
    /// True for a function-like macro (`#define F(x) …`).
    pub function_like: bool,
    /// True for a macro with an empty replacement, such as an include
    /// guard (compiler.md §365 rule 4).
    pub empty: bool,
}

/// A file-scope integer or float constant.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Constant {
    /// Declared name.
    pub name: String,
    /// Base type spelling (`const`/`struct` stripped), e.g. `int`,
    /// `SubFlags`, `float`.
    pub type_base: String,
    /// The evaluated value.
    pub value: ConstantValue,
    /// The language scalar of the canonical C type, by its kind, its width,
    /// and its sign on the target (compiler.md §369 rule 2): `i8`–`i64`,
    /// `u8`–`u64`, `f32`, or `f64`. `None` for each canonical type that
    /// gives no scalar: plain `char`, `_Bool`, an enum type, a pointer,
    /// `long double`, and a 128-bit integer.
    pub canonical_scalar: Option<&'static str>,
}

/// The value of a [`Constant`], as clang evaluates it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ConstantValue {
    /// An integer value, as the two's-complement bits of the C value.
    Integer(i64),
    /// A floating value, as a `double` (compiler.md §368 rules 7 and 8).
    /// A `float` constant has a value of `float`, which a `double` holds
    /// exactly.
    Float(f64),
}

impl Constant {
    /// The value `V` of this constant in the mirror form `declare const X:
    /// T & V;` (compiler.md §364 rules 9 and 10, §368 rule 9), where
    /// `scalar` is the language scalar of `T`. An unsigned scalar gives the
    /// unsigned value of its width, and a signed scalar gives the signed
    /// value of its width. A float value with the scalar `f32` or `f64` gives
    /// the shortest decimal text that reads back to the same value of the
    /// scalar, with no exponent. Each other pair gives `None`: a value that
    /// is not finite, and a scalar that is not in the form (§364 rule 11,
    /// §368 rule 10).
    pub(crate) fn mirror_value(&self, scalar: &str) -> Option<String> {
        let value = match self.value {
            ConstantValue::Integer(value) => value,
            ConstantValue::Float(value) => return float_mirror_value(value, scalar),
        };
        let bits = value as u64;
        let value = match scalar {
            "u8" => (bits as u8).to_string(),
            "u16" => (bits as u16).to_string(),
            "u32" => (bits as u32).to_string(),
            "u64" => bits.to_string(),
            "i8" => (bits as u8 as i8).to_string(),
            "i16" => (bits as u16 as i16).to_string(),
            "i32" => (bits as u32 as i32).to_string(),
            "i64" => value.to_string(),
            _ => return None,
        };
        Some(value)
    }
}

/// The text `V` of the float value `value` at the scalar `f32` or `f64`
/// (compiler.md §368 rules 9 and 10). `Display` of `f32` and `f64` gives
/// the shortest decimal text that reads back to the same value, with no
/// exponent. A value that is not finite, and each other scalar, give
/// `None`.
fn float_mirror_value(value: f64, scalar: &str) -> Option<String> {
    let text = match scalar {
        "f32" => {
            let single = value as f32;
            single.is_finite().then(|| single.to_string())?
        }
        "f64" => value.is_finite().then(|| value.to_string())?,
        _ => return None,
    };
    Some(text)
}

/// A scalar `typedef` alias (`typedef <base> <name>;`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Alias {
    /// Alias name.
    pub name: String,
    /// Immediate underlying type spelling as written, e.g. `uint64_t`
    /// (the first link of [`Alias::chain`]).
    pub underlying: String,
    /// The typedef chain under this alias, from the immediate underlying
    /// type to the canonical builtin, each spelling stripped of
    /// `const`/`struct`/… (compiler.md §14.1). A two-level flag alias
    /// `typedef uint32_t B; typedef B X;` records `["B", "uint32_t",
    /// "unsigned int"]` for `X`, so the emitter can follow the chain to the
    /// first spelling that maps to a language integer. Empty for a pointer
    /// alias.
    pub chain: Vec<String>,
}

/// One validated `@subscript-cenum` mapping.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CEnumMapping {
    /// Typedef spelling declared and used by the C header.
    pub typedef_name: String,
    /// Ambient wire-mapped alias referenced by the generated mirror.
    pub alias: String,
}

/// Parses `source` as a C header via libclang.
///
/// The `source` is presented to libclang as an in-memory (unsaved) file,
/// so no temporary file is written; system/builtin headers such as
/// `<stdint.h>` resolve from libclang's own resource directory.
/// An undeclared `subscript_rt_completion` gets a private forward typedef.
/// Other unknown types remain errors unless an external directive selects them.
///
/// # Errors
///
/// Returns [`ParseError`] when libclang cannot be loaded, when the
/// translation unit fails to parse, or when a declaration uses a construct
/// the frontend does not model.
pub fn parse(source: &str) -> Result<Parsed, ParseError> {
    parse_at(source, None)
}

/// Parses with the source file path (compiler.md §265 rules 1–4).
pub(crate) fn parse_at(source: &str, path: Option<&Path>) -> Result<Parsed, ParseError> {
    ensure_libclang()?;
    let externals = external_directives(source)?;
    let cenums = cenum_directives(source)?;
    // SAFETY: libclang is loaded (checked above). Every raw handle created
    // below is disposed before this function returns, and no borrowed
    // pointer outlives the object it points into.
    unsafe {
        // A header may rely on another header to supply an external typedef,
        // so first retain the real parse whenever it is already complete.
        // Otherwise a private preamble gives libclang enough shape to retain
        // the external spelling at each use site. The synthetic declarations
        // are removed below and therefore can never reach mirror emission.
        let (mut parsed, injected) = if externals.is_empty() {
            (parse_with_completion(source, path)?, false)
        } else {
            match parse_with_completion(source, path) {
                Ok(parsed) => (parsed, false),
                Err(_) => (
                    parse_with_completion(
                        &source_with_external_preamble(source, &externals),
                        path,
                    )?,
                    true,
                ),
            }
        };

        if injected {
            parsed.decls.retain(|decl| {
                decl_type_name(decl).is_none_or(|name| !externals.iter().any(|ext| ext == name))
            });
            parsed
                .aliases
                .retain(|alias| !externals.iter().any(|ext| ext == &alias.name));
            parsed
                .docs
                .retain(|(name, _)| !externals.iter().any(|ext| ext == name));
        }
        if !externals.is_empty() {
            if let Some(name) = externals.iter().find(|name| {
                parsed
                    .decls
                    .iter()
                    .any(|decl| decl_type_name(decl) == Some(name.as_str()))
                    || parsed.aliases.iter().any(|alias| &alias.name == *name)
                    || parsed
                        .local_type_definitions
                        .iter()
                        .any(|defined| defined == *name)
            }) {
                return Err(ParseError(format!(
                    "external type `{name}` is also defined in this header; a type cannot be both external and local"
                )));
            }

            if let Some(name) = externals
                .iter()
                .find(|name| !external_is_used(&parsed, name))
            {
                return Err(ParseError(format!(
                    "external type `{name}` is not used by any declaration in this header"
                )));
            }
        }
        validate_cenum_mappings(&parsed, &cenums, &externals)?;
        parsed.externals = externals;
        parsed.cenums = cenums;
        Ok(parsed)
    }
}

/// Extracts fixed-shape external-type directives from C line and block
/// comments. The scan covers the whole source before parsing, so a directive
/// may follow its first use. Comment-looking text inside string and character
/// literals is ignored.
fn external_directives(source: &str) -> Result<Vec<String>, ParseError> {
    let comments = comment_bodies(source);

    let mut names = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for comment in comments {
        for line in directive_lines(comment) {
            let Some(rest) = line.strip_prefix("@subscript-external") else {
                continue;
            };
            if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
                continue;
            }
            let mut fields = rest.split_whitespace();
            let Some(name) = fields.next() else {
                return Err(ParseError(
                    "`@subscript-external` requires one C type name".to_string(),
                ));
            };
            if fields.next().is_some() || !is_c_identifier(name) {
                return Err(ParseError(format!(
                    "`@subscript-external` requires exactly one C identifier, found `{}`",
                    rest.trim()
                )));
            }
            if !seen.insert(name.to_string()) {
                return Err(ParseError(format!(
                    "duplicate `@subscript-external` directive for `{name}`"
                )));
            }
            names.push(name.to_string());
        }
    }
    Ok(names)
}

/// Extracts fixed-shape CEnum typedef mappings from the same standalone
/// comment positions as [`external_directives`].
fn cenum_directives(source: &str) -> Result<Vec<CEnumMapping>, ParseError> {
    let mut mappings = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for comment in comment_bodies(source) {
        for line in directive_lines(comment) {
            let Some(rest) = line.strip_prefix("@subscript-cenum") else {
                continue;
            };
            if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
                continue;
            }
            let mut fields = rest.split_whitespace();
            let Some(typedef_name) = fields.next() else {
                return Err(ParseError(
                    "`@subscript-cenum` requires a C typedef name and an alias name".to_string(),
                ));
            };
            let Some(alias) = fields.next() else {
                return Err(ParseError(
                    "`@subscript-cenum` requires a C typedef name and an alias name".to_string(),
                ));
            };
            if fields.next().is_some() || !is_c_identifier(typedef_name) || !is_c_identifier(alias)
            {
                return Err(ParseError(format!(
                    "`@subscript-cenum` requires exactly two identifiers, found `{}`",
                    rest.trim()
                )));
            }
            if !seen.insert(typedef_name.to_string()) {
                return Err(ParseError(format!(
                    "duplicate `@subscript-cenum` directive for typedef `{typedef_name}`"
                )));
            }
            mappings.push(CEnumMapping {
                typedef_name: typedef_name.to_string(),
                alias: alias.to_string(),
            });
        }
    }
    Ok(mappings)
}

/// Returns every C line/block comment body while ignoring comment-looking
/// bytes inside string and character literals.
fn comment_bodies(source: &str) -> Vec<&str> {
    let bytes = source.as_bytes();
    let mut comments = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'"' | b'\'' => {
                let quote = bytes[index];
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index = (index + 2).min(bytes.len());
                    } else if bytes[index] == quote {
                        index += 1;
                        break;
                    } else {
                        index += 1;
                    }
                }
            }
            b'/' if bytes.get(index + 1) == Some(&b'/') => {
                let start = index + 2;
                index = start;
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
                comments.push(&source[start..index]);
            }
            b'/' if bytes.get(index + 1) == Some(&b'*') => {
                let start = index + 2;
                index = start;
                while index + 1 < bytes.len() && !(bytes[index] == b'*' && bytes[index + 1] == b'/')
                {
                    index += 1;
                }
                if index + 1 < bytes.len() {
                    comments.push(&source[start..index]);
                    index += 2;
                } else {
                    comments.push(&source[start..]);
                    index = bytes.len();
                }
            }
            _ => index += 1,
        }
    }

    comments
}

fn directive_lines(comment: &str) -> impl Iterator<Item = &str> {
    comment.lines().map(|line| {
        let line = line.trim();
        line.strip_prefix('*').map(str::trim_start).unwrap_or(line)
    })
}

fn is_c_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|ch| ch == '_' || ch.is_ascii_alphabetic())
        && chars.all(|ch| ch == '_' || ch.is_ascii_alphanumeric())
}

fn source_with_external_preamble(source: &str, externals: &[String]) -> String {
    let mut augmented = String::new();
    for name in externals {
        augmented.push_str(&format!(
            "typedef struct __subscript_external_{name}_T *{name};\n"
        ));
    }
    augmented.push_str(source);
    augmented
}

fn decl_type_name(decl: &Decl) -> Option<&str> {
    match decl {
        Decl::Enum { name, .. }
        | Decl::Struct { name, .. }
        | Decl::Handle { name }
        | Decl::FnPtr { name, .. } => Some(name),
        Decl::Func { .. } => None,
    }
}

fn external_is_used(parsed: &Parsed, external: &str) -> bool {
    parsed.decls.iter().any(|decl| match decl {
        Decl::Struct { fields, .. } => fields.iter().any(|field| field.base == external),
        Decl::FnPtr { ret, params, .. } | Decl::Func { ret, params, .. } => {
            ret.base == external || params.iter().any(|param| param.base == external)
        }
        Decl::Enum { .. } | Decl::Handle { .. } => false,
    })
}

/// Validates every CEnum restriction (`specs/blocks/compiler.md` §51)
/// before the emitter erases the C typedef declaration or substitutes its
/// ambient alias.
fn validate_cenum_mappings(
    parsed: &Parsed,
    mappings: &[CEnumMapping],
    externals: &[String],
) -> Result<(), ParseError> {
    for mapping in mappings {
        let typedef_name = mapping.typedef_name.as_str();
        let enum_typedef = parsed
            .decls
            .iter()
            .any(|decl| matches!(decl, Decl::Enum { name, .. } if name == typedef_name));
        let scalar_alias = parsed
            .aliases
            .iter()
            .find(|alias| alias.name == typedef_name);
        let other_typedef = parsed.decls.iter().find(|decl| {
            decl_type_name(decl) == Some(typedef_name) && !matches!(decl, Decl::Enum { .. })
        });

        if !enum_typedef && scalar_alias.is_none() && other_typedef.is_none() {
            return Err(ParseError(format!(
                "`@subscript-cenum` names typedef `{typedef_name}`, but no such typedef is declared in this header"
            )));
        }
        if !enum_typedef {
            let base = scalar_alias
                .map(|alias| alias.underlying.as_str())
                .or_else(|| other_typedef.map(typedef_decl_kind))
                .unwrap_or("<unknown>");
            if scalar_alias.is_none_or(|alias| alias.underlying != "int32_t") {
                return Err(ParseError(format!(
                    "`@subscript-cenum` typedef `{typedef_name}` has base `{base}`; expected exactly `int32_t` or an enum typedef"
                )));
            }
        }

        if let Some(site) = cenum_alias_collision_site(parsed, externals, &mapping.alias) {
            return Err(ParseError(format!(
                "`@subscript-cenum` alias `{}` for typedef `{typedef_name}` collides with {site}",
                mapping.alias
            )));
        }

        if let Some(site) = cenum_other_use_site(parsed, typedef_name) {
            return Err(ParseError(format!(
                "`@subscript-cenum` typedef `{typedef_name}` is used at {site}; supported uses are direct bound-function parameters/returns, direct struct members, and recognized array-pair elements"
            )));
        }

        let supported_uses = parsed
            .decls
            .iter()
            .filter_map(|decl| match decl {
                Decl::Func { ret, params, .. } => Some(
                    usize::from(cenum_direct_field(ret, typedef_name))
                        + params
                            .iter()
                            .filter(|param| cenum_direct_field(param, typedef_name))
                            .count(),
                ),
                Decl::Struct { fields, .. } => Some(
                    fields
                        .iter()
                        .enumerate()
                        .filter(|(index, field)| {
                            cenum_supported_struct_field(fields, *index, field, typedef_name)
                        })
                        .count(),
                ),
                _ => None,
            })
            .sum::<usize>();
        if supported_uses == 0 {
            return Err(ParseError(format!(
                "`@subscript-cenum` typedef `{typedef_name}` has zero uses in supported boundary positions"
            )));
        }
    }
    Ok(())
}

fn typedef_decl_kind(decl: &Decl) -> &'static str {
    match decl {
        Decl::Struct { .. } => "record",
        Decl::Handle { .. } => "pointer",
        Decl::FnPtr { .. } => "function pointer",
        Decl::Enum { .. } => "enum",
        Decl::Func { .. } => "<not a typedef>",
    }
}

fn cenum_direct_field(field: &CField, typedef_name: &str) -> bool {
    field.base == typedef_name && !field.pointer && field.array_len.is_none()
}

fn cenum_supported_struct_field(
    fields: &[CField],
    index: usize,
    field: &CField,
    typedef_name: &str,
) -> bool {
    if field.base != typedef_name || field.array_len.is_some() {
        return false;
    }
    if !field.pointer {
        return true;
    }
    let standalone_descriptor = index == 0
        && fields.len() == 2
        && fields[1].base == "size_t"
        && !fields[1].pointer
        && fields[1].array_len.is_none();
    if standalone_descriptor {
        return true;
    }
    let Some(count) = index.checked_sub(1).and_then(|count| fields.get(count)) else {
        return false;
    };
    !count.pointer
        && count.array_len.is_none()
        && count.base == "size_t"
        && (count
            .name
            .strip_suffix("Count")
            .is_some_and(|name| !name.is_empty() && name == field.name)
            || count
                .name
                .strip_suffix("_count")
                .is_some_and(|name| !name.is_empty() && name == field.name))
}

/// Returns the first forbidden use site of an annotated typedef. The source
/// model preserves the C owner and member/parameter names, so every error
/// points at the declaration that must be changed.
fn cenum_other_use_site(parsed: &Parsed, typedef_name: &str) -> Option<String> {
    for decl in &parsed.decls {
        match decl {
            Decl::Struct { name, fields } => {
                if let Some((_, field)) = fields.iter().enumerate().find(|(index, field)| {
                    field.base == typedef_name
                        && !cenum_supported_struct_field(fields, *index, field, typedef_name)
                }) {
                    let shape = if field.array_len.is_some() {
                        " array element"
                    } else if field.pointer {
                        " pointer target"
                    } else {
                        ""
                    };
                    return Some(format!("struct `{name}` member `{}`{shape}", field.name));
                }
            }
            Decl::FnPtr { name, ret, params } => {
                if ret.base == typedef_name {
                    return Some(format!("callback typedef `{name}` return position"));
                }
                if let Some(param) = params.iter().find(|param| param.base == typedef_name) {
                    return Some(format!(
                        "callback typedef `{name}` parameter `{}`",
                        param.name
                    ));
                }
            }
            Decl::Func { name, ret, params } => {
                if ret.base == typedef_name && !cenum_direct_field(ret, typedef_name) {
                    let shape = if ret.array_len.is_some() {
                        "array element"
                    } else {
                        "pointer target"
                    };
                    return Some(format!("foreign function `{name}` return {shape}"));
                }
                if let Some(param) = params.iter().find(|param| {
                    param.base == typedef_name && !cenum_direct_field(param, typedef_name)
                }) {
                    let shape = if param.array_len.is_some() {
                        "array element"
                    } else {
                        "pointer target"
                    };
                    return Some(format!(
                        "foreign function `{name}` parameter `{}` {shape}",
                        param.name
                    ));
                }
            }
            Decl::Enum { .. } | Decl::Handle { .. } => {}
        }
    }

    for alias in &parsed.aliases {
        if alias.name != typedef_name
            && (spelling_mentions_identifier(&alias.underlying, typedef_name)
                || alias
                    .chain
                    .iter()
                    .any(|base| spelling_mentions_identifier(base, typedef_name)))
        {
            return Some(format!("typedef `{}` base", alias.name));
        }
    }
    if let Some(constant) = parsed
        .constants
        .iter()
        .find(|constant| constant.type_base == typedef_name)
    {
        return Some(format!("file-scope constant `{}`", constant.name));
    }
    None
}

fn spelling_mentions_identifier(spelling: &str, identifier: &str) -> bool {
    spelling
        .split(|ch: char| !(ch == '_' || ch.is_ascii_alphanumeric()))
        .any(|token| token == identifier)
}

/// Names the first declaration/reference whose spelling would collide with
/// the ambient alias used by the mirror.
fn cenum_alias_collision_site(
    parsed: &Parsed,
    externals: &[String],
    alias: &str,
) -> Option<String> {
    for decl in &parsed.decls {
        match decl {
            Decl::Enum { name, members } => {
                if name == alias {
                    return Some(format!("header typedef `{name}`"));
                }
                if let Some((member, _)) = members.iter().find(|(member, _)| member == alias) {
                    return Some(format!("header enum member `{member}`"));
                }
            }
            Decl::Struct { name, fields } => {
                if name == alias {
                    return Some(format!("header typedef `{name}`"));
                }
                if let Some(field) = fields.iter().find(|field| field.name == alias) {
                    return Some(format!("header struct member `{}.{}`", name, field.name));
                }
                if alias == "constructor" {
                    return Some(format!("bind-emitted constructor for struct `{name}`"));
                }
            }
            Decl::Handle { name } => {
                if name == alias {
                    return Some(format!("header typedef `{name}`"));
                }
                if alias == format!("__sub_handle_{name}") {
                    return Some(format!("bind-emitted brand for handle `{name}`"));
                }
            }
            Decl::FnPtr { name, params, .. } => {
                if name == alias {
                    return Some(format!("header typedef `{name}`"));
                }
                if let Some(param) = params.iter().find(|param| param.name == alias) {
                    return Some(format!(
                        "header callback parameter `{}.{}`",
                        name, param.name
                    ));
                }
            }
            Decl::Func { name, params, .. } => {
                if name == alias {
                    return Some(format!("header function `{name}`"));
                }
                if let Some(param) = params.iter().find(|param| param.name == alias) {
                    return Some(format!(
                        "header function parameter `{}.{}`",
                        name, param.name
                    ));
                }
            }
        }
    }
    if let Some(declared) = parsed
        .aliases
        .iter()
        .find(|declared| declared.name == alias)
    {
        return Some(format!("header typedef `{}`", declared.name));
    }
    if let Some(constant) = parsed
        .constants
        .iter()
        .find(|constant| constant.name == alias)
    {
        return Some(format!("header constant `{}`", constant.name));
    }
    if let Some(mac) = parsed.macros.iter().find(|mac| mac.name == alias) {
        return Some(format!("header macro `{}`", mac.name));
    }
    if let Some(tag) = parsed
        .local_type_definitions
        .iter()
        .find(|name| name.as_str() == alias)
    {
        return Some(format!("header type tag `{tag}`"));
    }
    if externals.iter().any(|external| external == alias) {
        return Some(format!("bind-emitted external type reference `{alias}`"));
    }
    None
}

/// Loads libclang on the current thread if it is not already loaded.
fn ensure_libclang() -> Result<(), ParseError> {
    // Point `LIBCLANG_PATH` at the platform default once, only if the user
    // has not set it and libclang actually lives there. `clang-sys`
    // already searches these defaults; this makes the fallback explicit
    // and never references a path that does not exist on this machine.
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        if std::env::var_os("LIBCLANG_PATH").is_none() {
            for dir in DEFAULT_LIBCLANG_DIRS {
                if dir_has_libclang(dir) {
                    std::env::set_var("LIBCLANG_PATH", dir);
                    break;
                }
            }
        }
    });

    if clang_createIndex::is_loaded() {
        return Ok(());
    }
    load().map_err(|e| {
        ParseError(format!(
            "libclang could not be loaded ({e}); set LIBCLANG_PATH to the \
             directory containing the libclang shared library"
        ))
    })
}

/// Platform default directories to try when `LIBCLANG_PATH` is unset. Kept
/// deliberately short; `clang-sys` performs the broader search.
const DEFAULT_LIBCLANG_DIRS: &[&str] = &[
    // macOS Command Line Tools.
    "/Library/Developer/CommandLineTools/usr/lib",
    // Common Linux locations.
    "/usr/lib",
    "/usr/lib/llvm/lib",
];

/// True when a directory contains a libclang shared library under any of
/// the platform-specific names.
fn dir_has_libclang(dir: &str) -> bool {
    const NAMES: &[&str] = &["libclang.dylib", "libclang.so", "libclang.dll"];
    NAMES.iter().any(|n| Path::new(dir).join(n).exists())
}

/// Resolves an undeclared runtime endpoint without accepting other unknown types.
unsafe fn parse_with_completion(source: &str, path: Option<&Path>) -> Result<Parsed, ParseError> {
    match parse_inner(source, path) {
        Err(error)
            if error
                .0
                .contains("unknown type name 'subscript_rt_completion'") =>
        {
            let mut parsed = parse_inner(
                &format!(
                    "typedef struct __subscript_completion subscript_rt_completion;\n{source}"
                ),
                path,
            )?;
            parsed
                .decls
                .retain(|decl| decl_type_name(decl) != Some(crate::completion::ENDPOINT));
            parsed
                .local_type_definitions
                .retain(|name| name != crate::completion::ENDPOINT);
            Ok(parsed)
        }
        result => result,
    }
}

/// The unsafe core: builds a translation unit and walks it. Callers must
/// have loaded libclang.
unsafe fn parse_inner(source: &str, path: Option<&Path>) -> Result<Parsed, ParseError> {
    let index = clang_createIndex(0, 0);
    if index.is_null() {
        return Err(ParseError("libclang: could not create an index".into()));
    }
    let _index = IndexGuard(index);

    // compiler.md §265 rules 1–4: the main file path supplies the quoted-include directory.
    // isFromMainFile separates header declarations from included-file declarations.
    let filename = CString::new(
        path.unwrap_or_else(|| Path::new("header.h"))
            .as_os_str()
            .as_encoded_bytes(),
    )
    .map_err(|_| ParseError("header path contains a NUL byte".into()))?;
    let unit = translation_unit(index, &filename, source)?;
    let tu = unit.0;

    // Fail loud on a fatal parse error (e.g. a missing include); warnings
    // are tolerated.
    if let Some(msg) = first_fatal_diagnostic(tu) {
        return Err(ParseError(format!("libclang: {msg}")));
    }

    let root = clang_getTranslationUnitCursor(tu);
    let mut parsed = Parsed::default();
    let mut included = Parsed::default();
    for cursor in children(root) {
        if is_from_main_file(cursor) {
            visit_top_level(cursor, &mut parsed)?;
        } else if clang_getCursorKind(cursor) == CXCursor_TypedefDecl
            && clang_Location_isInSystemHeader(clang_getCursorLocation(cursor)) == 0
            && visit_typedef(cursor, &mut included).is_err()
        {
            // A typedef that this header does not reach needs no model.
            // The read scan fails loud if it reaches one of these names.
            parsed.included_unmodeled.push(cursor_spelling(cursor));
        }
    }
    parsed.included_decls = included.decls;
    parsed.included_aliases = included.aliases;
    parsed.macro_constants =
        macro_value::macro_constants(index, &filename, source, &parsed.macros)?;
    Ok(parsed)
}

/// Parses `contents` as the main file `filename` with the options of each
/// parse of this frontend. The caller keeps `index` alive while the
/// returned unit lives.
unsafe fn translation_unit(
    index: CXIndex,
    filename: &CString,
    contents: &str,
) -> Result<TuGuard, ParseError> {
    let text = CString::new(contents)
        .map_err(|_| ParseError("header source contains a NUL byte".into()))?;
    let mut unsaved = CXUnsavedFile {
        Filename: filename.as_ptr(),
        Contents: text.as_ptr(),
        Length: contents.len() as std::os::raw::c_ulong,
    };
    // Parse as C11; request a detailed preprocessing record so `#define`
    // macros are represented as cursors.
    let args: [CString; 3] = [
        CString::new("-x").expect("no NUL in literal"),
        CString::new("c").expect("no NUL in literal"),
        CString::new("-std=c11").expect("no NUL in literal"),
    ];
    let arg_ptrs: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
    let tu = clang_parseTranslationUnit(
        index,
        filename.as_ptr(),
        arg_ptrs.as_ptr(),
        arg_ptrs.len() as std::os::raw::c_int,
        &mut unsaved,
        1,
        CXTranslationUnit_DetailedPreprocessingRecord,
    );
    if tu.is_null() {
        return Err(ParseError("libclang: failed to parse the header".into()));
    }
    Ok(TuGuard(tu))
}

/// Handles one top-level cursor, appending to `parsed`.
unsafe fn visit_top_level(cursor: CXCursor, parsed: &mut Parsed) -> Result<(), ParseError> {
    match clang_getCursorKind(cursor) {
        CXCursor_TypedefDecl => visit_typedef(cursor, parsed)?,
        CXCursor_FunctionDecl => {
            let name = cursor_spelling(cursor);
            let mut ret = strip_name(field_from_type(
                clang_getCursorResultType(cursor),
                String::new(),
            ));
            ret.nullable |= cursor_return_contains_nullable(cursor, &name);
            let params = function_params(cursor);
            record_doc(cursor, &name, parsed);
            parsed.decls.push(Decl::Func { name, ret, params });
        }
        CXCursor_VarDecl => {
            if let Some(constant) = constant_from_var(cursor) {
                parsed.constants.push(constant);
            }
        }
        CXCursor_MacroDefinition => {
            let name = cursor_spelling(cursor);
            // Each main-file macro is kept. The macro pass reads only the
            // object-like macros with a replacement (compiler.md §365).
            let empty = macro_value::replacement_is_empty(cursor, &name);
            parsed.macros.push(Macro {
                name,
                function_like: clang_Cursor_isMacroFunctionLike(cursor) != 0,
                empty,
            });
        }
        CXCursor_StructDecl | CXCursor_UnionDecl | CXCursor_EnumDecl
            if clang_isCursorDefinition(cursor) != 0 =>
        {
            let name = cursor_spelling(cursor);
            if !name.is_empty() {
                parsed.local_type_definitions.push(name);
            }
        }
        // Bare struct/enum/union definitions are reached through their
        // typedef; record ownership above but emit only the typedef cursor
        // to avoid a duplicate. Other cursor kinds (macro expansions,
        // `#include` markers, attributes) carry no boundary declaration.
        _ => {}
    }
    Ok(())
}

/// Classifies a `typedef` by its underlying (canonical) type and appends
/// the matching declaration or alias.
unsafe fn visit_typedef(cursor: CXCursor, parsed: &mut Parsed) -> Result<(), ParseError> {
    let name = cursor_spelling(cursor);
    let under = clang_getTypedefDeclUnderlyingType(cursor);
    let canon = clang_getCanonicalType(under);
    match canon.kind {
        CXType_Enum => {
            record_doc(cursor, &name, parsed);
            let decl = type_definition_or_declaration(canon);
            let members = enum_members(decl);
            parsed.decls.push(Decl::Enum { name, members });
        }
        CXType_Record => {
            record_doc(cursor, &name, parsed);
            let decl = type_definition_or_declaration(canon);
            validate_record_layout(&name, cursor, canon, decl)?;
            let fields = struct_fields(decl);
            parsed.decls.push(Decl::Struct { name, fields });
        }
        CXType_Pointer => {
            let pointee = clang_getCanonicalType(clang_getPointeeType(canon));
            match pointee.kind {
                // `typedef struct X_T *X;` — opaque handle.
                CXType_Record => {
                    let decl = type_definition_or_declaration(pointee);
                    validate_record_layout(&name, cursor, pointee, decl)?;
                    record_doc(cursor, &name, parsed);
                    parsed.decls.push(Decl::Handle { name });
                }
                // `typedef R (*X)(params);` — function pointer.
                CXType_FunctionProto => {
                    record_doc(cursor, &name, parsed);
                    let mut ret =
                        strip_name(field_from_type(clang_getResultType(pointee), String::new()));
                    ret.nullable |= cursor_return_contains_nullable(cursor, &name);
                    let params = typedef_params(cursor);
                    parsed.decls.push(Decl::FnPtr { name, ret, params });
                }
                // Pointer to a scalar/other — record as a plain alias with
                // no integer chain (a pointer never maps to a language
                // integer; its use site fails loud).
                _ => parsed.aliases.push(Alias {
                    name,
                    underlying: type_spelling(under),
                    chain: Vec::new(),
                }),
            }
        }
        // Scalar typedef, including flag typedefs (`typedef uintN XFlags`)
        // and multi-level flag aliases (`typedef uint32_t B; typedef B X`,
        // §14.1). The chain is followed so the emitter can resolve any
        // depth that bottoms out in a mapped integer.
        _ => parsed.aliases.push(Alias {
            name,
            underlying: type_spelling(under),
            chain: typedef_chain(under),
        }),
    }
    Ok(())
}

/// Gets the definition for member and layout reads. Keeps the declaration
/// when no definition exists, so an opaque handle stays incomplete.
unsafe fn type_definition_or_declaration(ty: CXType) -> CXCursor {
    let decl = clang_getTypeDeclaration(ty);
    let definition = clang_getCursorDefinition(decl);
    if clang_Cursor_isNull(definition) != 0 {
        decl
    } else {
        definition
    }
}

/// Collects the typedef chain under a scalar typedef's immediate underlying
/// type, from that immediate type down to the canonical builtin, each as a
/// stripped base spelling (compiler.md §14.1). Each link is one typedef
/// level: `typedef uint32_t B; typedef B X;` yields `["B", "uint32_t",
/// "unsigned int"]` under `X`. The walk is bounded so a pathological input
/// cannot loop.
unsafe fn typedef_chain(under: CXType) -> Vec<String> {
    let mut chain = Vec::new();
    let mut t = under;
    for _ in 0..64 {
        chain.push(base_spelling(t));
        let decl = clang_getTypeDeclaration(t);
        if clang_getCursorKind(decl) != CXCursor_TypedefDecl {
            break;
        }
        t = clang_getTypedefDeclUnderlyingType(decl);
    }
    chain
}

/// Reads the members (name, value) of an enum declaration, in order.
unsafe fn enum_members(decl: CXCursor) -> Vec<(String, i64)> {
    let mut members = Vec::new();
    for child in children(decl) {
        if clang_getCursorKind(child) == CXCursor_EnumConstantDecl {
            let name = cursor_spelling(child);
            let value = clang_getEnumConstantDeclValue(child) as i64;
            members.push((name, value));
        }
    }
    members
}

/// Rejects records whose C layout the language cannot reproduce.
unsafe fn validate_record_layout(
    name: &str,
    typedef_cursor: CXCursor,
    record_ty: CXType,
    decl: CXCursor,
) -> Result<(), ParseError> {
    if clang_getCursorKind(decl) == CXCursor_UnionDecl {
        return Err(ParseError(format!(
            "record `{name}` is a union; the language cannot reproduce union layout"
        )));
    }

    let decl_children = children(decl);
    if children(typedef_cursor)
        .iter()
        .chain(decl_children.iter())
        .any(|child| clang_getCursorKind(*child) == CXCursor_PackedAttr)
    {
        return Err(ParseError(format!(
            "record `{name}` uses packed layout; the language cannot reproduce its field offsets"
        )));
    }
    if children(typedef_cursor)
        .iter()
        .chain(decl_children.iter())
        .any(|child| clang_getCursorKind(*child) == CXCursor_AlignedAttr)
    {
        let align = clang_Type_getAlignOf(record_ty);
        return Err(ParseError(format!(
            "record `{name}` is explicitly aligned to {align} bytes; the language cannot reproduce that alignment"
        )));
    }

    let mut natural_align = 1i64;
    for child in &decl_children {
        if clang_getCursorKind(*child) != CXCursor_FieldDecl {
            continue;
        }
        let field_name = cursor_spelling(*child);
        if clang_Cursor_isBitField(*child) != 0 {
            return Err(ParseError(format!(
                "record `{name}` contains bitfield member `{field_name}`; the language cannot reproduce bitfield layout"
            )));
        }
        if children(*child)
            .iter()
            .any(|attr| clang_getCursorKind(*attr) == CXCursor_AlignedAttr)
        {
            return Err(ParseError(format!(
                "record `{name}` contains explicitly aligned member `{field_name}`; the language cannot reproduce its field offsets"
            )));
        }
        let align = clang_Type_getAlignOf(clang_getCursorType(*child));
        if align > 0 {
            natural_align = natural_align.max(align);
        }
    }
    let record_align = clang_Type_getAlignOf(record_ty);
    if record_align > 0 && record_align < natural_align {
        return Err(ParseError(format!(
            "record `{name}` uses packed layout; the language cannot reproduce its field offsets"
        )));
    }
    if record_align > natural_align {
        return Err(ParseError(format!(
            "record `{name}` is over-aligned to {record_align} bytes; the language cannot reproduce that alignment"
        )));
    }
    Ok(())
}

/// Reads the fields of a struct declaration, in order.
unsafe fn struct_fields(decl: CXCursor) -> Vec<CField> {
    let mut fields = Vec::new();
    for child in children(decl) {
        if clang_getCursorKind(child) == CXCursor_FieldDecl {
            let name = cursor_spelling(child);
            fields.push(field_from_cursor(child, name));
        }
    }
    fields
}

/// Reads a function declaration's parameters (from `ParmDecl` cursors so
/// the parameter names are preserved), in order.
unsafe fn function_params(cursor: CXCursor) -> Vec<CField> {
    let n = clang_Cursor_getNumArguments(cursor);
    if n < 0 {
        return Vec::new();
    }
    (0..n as u32)
        .map(|i| {
            let arg = clang_Cursor_getArgument(cursor, i);
            field_from_cursor(arg, cursor_spelling(arg))
        })
        .collect()
}

/// Reads a function-pointer typedef's parameters from the `ParmDecl`
/// children of the typedef cursor (which carry the parameter names).
unsafe fn typedef_params(cursor: CXCursor) -> Vec<CField> {
    let mut params = Vec::new();
    for child in children(cursor) {
        if clang_getCursorKind(child) == CXCursor_ParmDecl {
            let name = cursor_spelling(child);
            params.push(field_from_cursor(child, name));
        }
    }
    params
}

/// Builds a field from a declaration cursor. Some libclang builds return
/// `CXTypeNullability_Invalid` and omit a top-level nullability attribute
/// from `clang_getTypeSpelling`, while retaining the `_Nullable` token in
/// the cursor's type extent. Nested attributed types remain visible through
/// [`field_from_type`], so the two sources are combined.
unsafe fn field_from_cursor(cursor: CXCursor, name: String) -> CField {
    let mut field = field_from_type(clang_getCursorType(cursor), name);
    field.nullable |= cursor_contains_nullable(cursor);
    field
}

/// Builds a [`CField`] from a clang type and a declared name, reproducing
/// exactly the base spelling and `const`/pointer/array flags that `cparse`
/// produced, so the emitter's output is byte-identical.
unsafe fn field_from_type(ty: CXType, name: String) -> CField {
    let nullable = type_contains_nullable(ty);
    let mut t = ty;
    let mut array_len = None;
    if t.kind == CXType_ConstantArray {
        let n = clang_getArraySize(t);
        if n >= 0 {
            array_len = Some(n as u32);
        }
        t = clang_getArrayElementType(t);
    }
    let mut pointer = false;
    let is_const;
    if t.kind == CXType_Pointer {
        pointer = true;
        let pointee = clang_getPointeeType(t);
        is_const = clang_isConstQualifiedType(pointee) != 0;
        t = pointee;
    } else {
        is_const = clang_isConstQualifiedType(t) != 0;
    }
    CField {
        base: base_spelling(t),
        is_const,
        nullable,
        pointer,
        array_len,
        name,
    }
}

/// True when libclang exposes `_Nullable` on this type or on a nested
/// pointer/array element. Checking each layer closes the silent-ignore path
/// for both direct handle fields and pair elements such as
/// `const H _Nullable *items`.
unsafe fn type_contains_nullable(ty: CXType) -> bool {
    if clang_Type_getNullability(ty) == CXTypeNullability_Nullable {
        return true;
    }
    let canonical = clang_getCanonicalType(ty);
    if clang_Type_getNullability(canonical) == CXTypeNullability_Nullable {
        return true;
    }
    // The gate's libclang preserves `_Nullable` in the CXType spelling for
    // typedef-sugar and nested attributed types even though
    // `clang_Type_getNullability` returns Invalid for those same types.
    // This is still type metadata supplied by libclang (not a source-text
    // scan), and covers both `_Nullable H` and `H _Nullable`, which clang
    // normalizes to the latter spelling.
    if type_spelling(ty)
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .any(|token| token == "_Nullable")
    {
        return true;
    }
    match ty.kind {
        CXType_Pointer => type_contains_nullable(clang_getPointeeType(ty)),
        CXType_ConstantArray
        | CXType_IncompleteArray
        | CXType_VariableArray
        | CXType_DependentSizedArray => type_contains_nullable(clang_getArrayElementType(ty)),
        _ => false,
    }
}

/// True when a declaration cursor's libclang token stream contains the
/// `_Nullable` attribute.
unsafe fn cursor_contains_nullable(cursor: CXCursor) -> bool {
    cursor_tokens(cursor)
        .iter()
        .any(|token| token == "_Nullable")
}

/// True when `_Nullable` occurs in the return-type tokens preceding a
/// function/function-pointer typedef's declared name.
unsafe fn cursor_return_contains_nullable(cursor: CXCursor, name: &str) -> bool {
    cursor_tokens(cursor)
        .into_iter()
        .take_while(|token| token != name)
        .any(|token| token == "_Nullable")
}

/// Token spellings in one cursor extent, supplied by libclang.
unsafe fn cursor_tokens(cursor: CXCursor) -> Vec<String> {
    let tu = clang_Cursor_getTranslationUnit(cursor);
    if tu.is_null() {
        return Vec::new();
    }
    let mut raw = std::ptr::null_mut();
    let mut len = 0;
    clang_tokenize(tu, clang_getCursorExtent(cursor), &mut raw, &mut len);
    if raw.is_null() || len == 0 {
        return Vec::new();
    }
    let slice = std::slice::from_raw_parts(raw, len as usize);
    let tokens = slice
        .iter()
        .map(|token| cxstring(clang_getTokenSpelling(tu, *token)))
        .collect();
    clang_disposeTokens(tu, raw, len);
    tokens
}

/// The base type name with leading `const`/`struct`/`union`/`enum`/
/// `volatile` and any trailing `const` removed. `_Bool`/`bool` and `void`
/// are normalised to the spellings the emitter's scalar table expects.
unsafe fn base_spelling(t: CXType) -> String {
    match t.kind {
        // `<stdbool.h>` makes `bool` a macro for `_Bool`; the emitter's
        // scalar table keys on `bool`.
        CXType_Bool => return "bool".to_string(),
        CXType_Void => return "void".to_string(),
        // Plain `char` is target-dependent. Preserve the ambiguous source
        // spelling instead of importing libclang's host-default target
        // signedness (compiler.md §16.1).
        CXType_Char_S | CXType_Char_U => return "char".to_string(),
        _ => {}
    }
    let mut s = type_spelling(t);
    let mut changed = true;
    while changed {
        changed = false;
        for kw in ["const ", "struct ", "union ", "enum ", "volatile "] {
            if let Some(rest) = s.strip_prefix(kw) {
                s = rest.trim_start().to_string();
                changed = true;
            }
        }
    }
    if let Some(rest) = s.strip_suffix(" const") {
        s = rest.trim_end().to_string();
    }
    s
}

/// Builds a [`Constant`] from a file-scope `VarDecl` whose type has the
/// `const` qualifier and whose initializer evaluates to an integer or to a
/// floating value (compiler.md §368 rules 7 and 8); returns `None`
/// otherwise. A variable with no `const` qualifier is not a
/// constant (compiler.md §364 rule 10).
unsafe fn constant_from_var(cursor: CXCursor) -> Option<Constant> {
    let ty = clang_getCursorType(cursor);
    if clang_isConstQualifiedType(ty) == 0
        && clang_isConstQualifiedType(clang_getCanonicalType(ty)) == 0
    {
        return None;
    }
    let eval = clang_Cursor_Evaluate(cursor);
    if eval.is_null() {
        return None;
    }
    let kind = clang_EvalResult_getKind(eval);
    let value = if kind == CXEval_Int {
        Some(ConstantValue::Integer(
            clang_EvalResult_getAsLongLong(eval) as i64
        ))
    } else if kind == CXEval_Float {
        Some(ConstantValue::Float(clang_EvalResult_getAsDouble(eval)))
    } else {
        None
    };
    clang_EvalResult_dispose(eval);
    let value = value?;
    Some(Constant {
        name: cursor_spelling(cursor),
        type_base: base_spelling(ty),
        value,
        canonical_scalar: canonical_scalar(ty),
    })
}

/// The language scalar of the canonical type of `ty` (compiler.md §369
/// rule 2). A signed or an unsigned integer type other than plain `char`
/// gives the sized type of its width and its sign on the target, as clang
/// gives them. `float` gives `f32`, and `double` gives `f64`. Each other
/// canonical type gives `None`.
unsafe fn canonical_scalar(ty: CXType) -> Option<&'static str> {
    let canonical = clang_getCanonicalType(ty);
    let signed = match canonical.kind {
        CXType_SChar | CXType_Short | CXType_Int | CXType_Long | CXType_LongLong => true,
        CXType_UChar | CXType_UShort | CXType_UInt | CXType_ULong | CXType_ULongLong => false,
        CXType_Float => return Some("f32"),
        CXType_Double => return Some("f64"),
        _ => return None,
    };
    match (clang_Type_getSizeOf(canonical), signed) {
        (1, true) => Some("i8"),
        (2, true) => Some("i16"),
        (4, true) => Some("i32"),
        (8, true) => Some("i64"),
        (1, false) => Some("u8"),
        (2, false) => Some("u16"),
        (4, false) => Some("u32"),
        (8, false) => Some("u64"),
        _ => None,
    }
}

/// Records a declaration's raw doc comment, if any, keyed by `name`.
unsafe fn record_doc(cursor: CXCursor, name: &str, parsed: &mut Parsed) {
    let doc = cxstring(clang_Cursor_getRawCommentText(cursor));
    if !doc.is_empty() {
        parsed.docs.push((name.to_string(), doc));
    }
}

/// Clears the name of a return-type field.
fn strip_name(mut f: CField) -> CField {
    f.name.clear();
    f
}

/// Returns the first fatal-error diagnostic message, if any.
unsafe fn first_fatal_diagnostic(tu: CXTranslationUnit) -> Option<String> {
    let n = clang_getNumDiagnostics(tu);
    for i in 0..n {
        let diag = clang_getDiagnostic(tu, i);
        let sev = clang_getDiagnosticSeverity(diag);
        let msg = if sev >= CXDiagnostic_Error {
            Some(cxstring(clang_formatDiagnostic(diag, 0)))
        } else {
            None
        };
        clang_disposeDiagnostic(diag);
        if let Some(msg) = msg {
            return Some(msg);
        }
    }
    None
}

/// Collects the direct children of a cursor (no recursion).
unsafe fn children(cursor: CXCursor) -> Vec<CXCursor> {
    let mut out: Vec<CXCursor> = Vec::new();
    clang_visitChildren(
        cursor,
        collect_child,
        &mut out as *mut Vec<CXCursor> as CXClientData,
    );
    out
}

/// Visitor callback for [`children`]: pushes each child and does not
/// recurse.
extern "C" fn collect_child(
    cursor: CXCursor,
    _parent: CXCursor,
    data: CXClientData,
) -> CXChildVisitResult {
    // SAFETY: `data` is the `&mut Vec<CXCursor>` passed by `children`,
    // valid for the whole traversal; the visitor runs synchronously on the
    // same thread.
    let out = unsafe { &mut *(data as *mut Vec<CXCursor>) };
    out.push(cursor);
    CXChildVisit_Continue
}

/// True when a cursor's location is in the translation unit's main file.
unsafe fn is_from_main_file(cursor: CXCursor) -> bool {
    clang_Location_isFromMainFile(clang_getCursorLocation(cursor)) != 0
}

/// The spelling (name) of a cursor.
unsafe fn cursor_spelling(cursor: CXCursor) -> String {
    cxstring(clang_getCursorSpelling(cursor))
}

/// The spelling of a type.
unsafe fn type_spelling(t: CXType) -> String {
    cxstring(clang_getTypeSpelling(t))
}

/// Converts a `CXString` to an owned Rust `String` and disposes it.
unsafe fn cxstring(s: CXString) -> String {
    let ptr = clang_getCString(s);
    let out = if ptr.is_null() {
        String::new()
    } else {
        CStr::from_ptr(ptr).to_string_lossy().into_owned()
    };
    clang_disposeString(s);
    out
}

/// Disposes a `CXIndex` on drop.
struct IndexGuard(CXIndex);
impl Drop for IndexGuard {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a live index created by `clang_createIndex`
        // and disposed exactly once, here, after the TU it owns.
        unsafe { clang_disposeIndex(self.0) };
    }
}

/// Disposes a `CXTranslationUnit` on drop.
struct TuGuard(CXTranslationUnit);
impl Drop for TuGuard {
    fn drop(&mut self) {
        // SAFETY: `self.0` is a live TU from `clang_parseTranslationUnit`,
        // disposed exactly once, here, before its owning index.
        unsafe { clang_disposeTranslationUnit(self.0) };
    }
}
