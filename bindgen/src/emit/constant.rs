//! The type and the name of a constant of the mirror
//! (`specs/blocks/compiler.md` §364 rules 9–11, §365 rules 3, 3a, 5, 5a,
//! and 6, §368 rules 7–10).

use std::collections::HashSet;

use super::{flag_alias_scalar, lang_scalar};
use crate::clangfe::{Constant, Parsed};

/// The language scalar of a constant that is not of a scalar alias of the
/// mirror. The type that a function signature gives the C type comes
/// first (§364 rule 10). A constant of `long`, `unsigned long`,
/// `long long`, or `unsigned long long` then has the sized type of its
/// width and its sign on the target (§365 rule 3a). A function signature
/// does not read this function.
pub(super) fn constant_scalar(c: &Constant) -> Option<&'static str> {
    if let Some(scalar) = lang_scalar(&c.type_base) {
        return Some(scalar);
    }
    let width = c.long_width?;
    match (width.bits, width.signed) {
        (8, true) => Some("i8"),
        (16, true) => Some("i16"),
        (32, true) => Some("i32"),
        (64, true) => Some("i64"),
        (8, false) => Some("u8"),
        (16, false) => Some("u16"),
        (32, false) => Some("u32"),
        (64, false) => Some("u64"),
        _ => None,
    }
}

/// True when `name` is a valid name of a constant of the mirror: it is not
/// a reserved word of TypeScript (§365 rule 5a). The list is the
/// `ReservedWord` production of ECMAScript and the words that strict mode
/// reserves, from <https://tc39.es/ecma262/#sec-keywords-and-reserved-words>.
/// `true`, `false`, and `null` are in the `ReservedWord` production.
pub(super) fn is_declaration_name(name: &str) -> bool {
    const RESERVED: &[&str] = &[
        // ReservedWord.
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "debugger",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "export",
        "extends",
        "false",
        "finally",
        "for",
        "function",
        "if",
        "import",
        "in",
        "instanceof",
        "new",
        "null",
        "return",
        "super",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "typeof",
        "var",
        "void",
        "while",
        "with",
        "yield",
        // Reserved in strict mode code.
        "implements",
        "interface",
        "let",
        "package",
        "private",
        "protected",
        "public",
        "static",
    ];
    !RESERVED.contains(&name)
}

/// The block of the integer and the floating macros (§365 rules 3, 5, 5a,
/// and 6, §368 rule 8), in
/// source order. `T` is the scalar alias of the mirror when the C type is
/// one (rule 3), else the type of [`constant_scalar`]. A macro with the
/// name of another declaration of the mirror (`declared`), or with a
/// reserved name, is not emitted. `None` when no macro is in the mirror.
pub(super) fn macro_block(
    parsed: &Parsed,
    alias_names: &HashSet<&str>,
    declared: &HashSet<&str>,
) -> Option<String> {
    let macros: Vec<String> = parsed
        .macro_constants
        .iter()
        .filter(|c| !declared.contains(c.name.as_str()) && is_declaration_name(&c.name))
        .filter_map(|c| {
            let (ty, scalar) = match parsed.aliases.iter().find(|a| a.name == c.type_base) {
                Some(alias) if alias_names.contains(alias.name.as_str()) => {
                    (alias.name.as_str(), flag_alias_scalar(alias)?)
                }
                _ => {
                    let scalar = constant_scalar(c)?;
                    (scalar, scalar)
                }
            };
            let value = c.mirror_value(scalar)?;
            Some(format!("declare const {}: {ty} & {value};", c.name))
        })
        .collect();
    (!macros.is_empty()).then(|| macros.join("\n"))
}
