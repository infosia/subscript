//! The type and the value of an integer or a floating macro
//! (`specs/blocks/compiler.md` §365 rules 1, 2, and 4, §368 rule 8). The C front end gives both: a second parse of
//! the header declares one constant per object-like macro after the end of
//! the header, `static const __auto_type V = (NAME);`, and clang evaluates
//! each declaration. `bind` reads no token of a replacement. `__auto_type`
//! keeps the typedef of the expression, so `((uint64_t)1)` has the type
//! `uint64_t` on each target.

use std::collections::{HashMap, HashSet};

use super::*;

/// The name prefix of the declaration of each macro in the second parse.
const PREFIX: &str = "__subscript_macro_";

/// True when the replacement of a macro definition has no token: the extent
/// of the definition ends at the end of its name.
pub(super) unsafe fn replacement_is_empty(cursor: CXCursor, name: &str) -> bool {
    let start = file_offset(clang_getCursorLocation(cursor));
    let end = file_offset(clang_getRangeEnd(clang_getCursorExtent(cursor)));
    end <= start + name.len() as u32
}

/// The byte offset of a location in its file.
unsafe fn file_offset(location: CXSourceLocation) -> u32 {
    let mut offset: std::os::raw::c_uint = 0;
    clang_getFileLocation(
        location,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        &mut offset,
    );
    offset
}

/// The line of the expansion of a location.
unsafe fn expansion_line(location: CXSourceLocation) -> u32 {
    let mut line: std::os::raw::c_uint = 0;
    clang_getExpansionLocation(
        location,
        std::ptr::null_mut(),
        &mut line,
        std::ptr::null_mut(),
        std::ptr::null_mut(),
    );
    line
}

/// Gives each object-like macro of `macros` that is defined at the end of
/// `source` and whose expression `(NAME)` is an integer or a floating
/// constant, as a
/// [`Constant`] with the C type and the value of that expression, in
/// source order. A name that the header defines more than once has the
/// place of its last definition. Each other macro is not in the result
/// (rule 4). `filename` is the main file name of the first parse.
///
/// A macro whose declaration does not compile does not change the result
/// of another macro. A pass accepts the result of each declaration that
/// clang parsed at the top level with no error on its line, and rejects
/// each top-level declaration that clang marks invalid. Each other
/// declaration goes to the next pass, apart from a first failure that
/// follows only clean declarations. A header takes one pass if no
/// rejected macro spoils a later declaration.
pub(super) unsafe fn macro_constants(
    index: CXIndex,
    filename: &CString,
    source: &str,
    macros: &[Macro],
) -> Result<Vec<Constant>, ParseError> {
    let last: HashMap<&str, usize> = macros
        .iter()
        .enumerate()
        .map(|(position, mac)| (mac.name.as_str(), position))
        .collect();
    let candidates: Vec<&Macro> = macros
        .iter()
        .enumerate()
        .filter(|(position, mac)| {
            last.get(mac.name.as_str()) == Some(position) && !mac.function_like && !mac.empty
        })
        .map(|(_, mac)| mac)
        .collect();

    let mut values: Vec<Option<Constant>> = vec![None; candidates.len()];
    let mut pending: Vec<usize> = (0..candidates.len()).collect();
    while !pending.is_empty() {
        let mut text = String::with_capacity(source.len() + pending.len() * 64);
        text.push_str(source);
        text.push('\n');
        let first_line = text.matches('\n').count() as u32 + 1;
        let mut line_of: HashMap<usize, u32> = HashMap::new();
        for (offset, &k) in pending.iter().enumerate() {
            line_of.insert(k, first_line + offset as u32);
            text.push_str(&format!(
                "static const __auto_type {PREFIX}{k} = ({});\n",
                candidates[k].name
            ));
        }
        let unit = translation_unit(index, filename, &text)?;
        let error_lines = error_lines(unit.0);

        let mut parsed_at_top: HashMap<usize, CXCursor> = HashMap::new();
        for cursor in children(clang_getTranslationUnitCursor(unit.0)) {
            if clang_getCursorKind(cursor) != CXCursor_VarDecl {
                continue;
            }
            let spelling = cursor_spelling(cursor);
            if let Some(k) = spelling
                .strip_prefix(PREFIX)
                .and_then(|digits| digits.parse::<usize>().ok())
            {
                parsed_at_top.insert(k, cursor);
            }
        }

        let mut next: Vec<usize> = Vec::new();
        // True while each declaration of this pass compiled with no error.
        let mut clean = true;
        for &k in &pending {
            let cursor = parsed_at_top.get(&k).copied();
            // An invalid declaration that clang parsed at the top level
            // starts at its own `static`, so its own macro is the cause.
            if cursor.is_some_and(|cursor| clang_isInvalidDeclaration(cursor) != 0) {
                clean = false;
                continue;
            }
            let error_on_line = line_of
                .get(&k)
                .is_some_and(|line| error_lines.contains(line));
            match cursor {
                Some(cursor) if !error_on_line => {
                    values[k] = constant_from_var(cursor).map(|constant| Constant {
                        name: candidates[k].name.clone(),
                        ..constant
                    });
                }
                // The first declaration that fails after only clean
                // declarations fails for its own macro. A later one can
                // fail for an earlier macro, so it goes to the next pass.
                _ if clean => clean = false,
                _ => next.push(k),
            }
        }
        // Each pass rejects at least its first failed declaration, so the
        // loop ends.
        pending = next;
    }
    Ok(values.into_iter().flatten().collect())
}

/// The expansion line of each diagnostic of `tu` with the severity error or
/// fatal.
unsafe fn error_lines(tu: CXTranslationUnit) -> HashSet<u32> {
    let mut lines = HashSet::new();
    for i in 0..clang_getNumDiagnostics(tu) {
        let diag = clang_getDiagnostic(tu, i);
        if clang_getDiagnosticSeverity(diag) >= CXDiagnostic_Error {
            lines.insert(expansion_line(clang_getDiagnosticLocation(diag)));
        }
        clang_disposeDiagnostic(diag);
    }
    lines
}
