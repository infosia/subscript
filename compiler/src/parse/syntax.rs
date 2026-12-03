//! Early syntax errors remain deferred until the checker succeeds (compiler.md §341 rule 4c).
use oxc_ast::ast;

use super::assignment::{BindingAssignment, PathCandidates};
use super::{position, SourcePosition};
use crate::diag::Pos;
use std::collections::HashMap;

pub(super) fn ignored(message: &str, dts: bool) -> bool {
    matches!(
        message,
        "'using' declaration cannot appear in the bare case statement."
            | "'await using' declaration cannot appear in the bare case statement."
    ) || (dts && message == "Missing initializer in const declaration")
}

/// The early syntax errors of one file. The same semantic model gives the
/// assignment fact of each binding (compiler.md §371 rule 1) and the path
/// candidates of the file (compiler.md §375 rule 9).
pub(super) fn check(
    program: &ast::Program<'_>,
    source: &SourcePosition,
    dts: bool,
    assignments: &mut HashMap<Pos, BindingAssignment>,
    paths: &mut PathCandidates,
) -> Vec<(String, Pos)> {
    let built = oxc_semantic::SemanticBuilder::new()
        .with_check_syntax_error(true)
        .with_build_nodes(!dts)
        .build(program);
    if !dts {
        super::assignment::facts(&built.semantic, source, assignments);
        super::assignment::path_candidates(&built.semantic, source, paths);
        super::called_lambda::record(
            &built.semantic,
            source,
            &mut paths.called,
            assignments,
            &paths.bindings,
        );
    }
    built
        .diagnostics
        .iter()
        .filter(|error| !ignored(error.message.as_ref(), dts))
        .map(|error| {
            let offset = error.labels.first().map_or(0, |label| label.offset());
            (
                error.message.to_string(),
                position(source, source.base + offset),
            )
        })
        .collect()
}
