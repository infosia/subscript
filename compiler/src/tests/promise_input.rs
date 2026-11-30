//! The input site of a Promise aggregate (`specs/blocks/compiler.md` §362
//! rules 13 and 14).

use super::*;
use crate::divergence::Divergence;

const DECLS: &str = "class C { v: i32 = 0; }\n";

/// The one diagnostic of `call` on a parameter `value: <ty>`, and its
/// rendered text.
fn rejection(ty: &str, call: &str) -> (Diagnostic, String) {
    let source = format!(
        "{DECLS}async function probe(value: {ty}): Promise<void> {{ await {call}(value); }}\n\
         export function main(): void {{}}\n"
    );
    let files = [SourceFile::new("test.ts", source.as_str())];
    let diagnostics = check_program(&files).expect_err("the call is rejected");
    assert_eq!(diagnostics.len(), 1, "{ty} {call}: {diagnostics:?}");
    let rendered = render_diagnostics(&files, &diagnostics);
    let diagnostic = diagnostics.into_iter().next().expect("one diagnostic");
    assert_eq!(diagnostic.code, RuleCode::S013, "{diagnostic:?}");
    (diagnostic, rendered)
}

const AGGREGATES: [&str; 2] = ["Promise.all", "Promise.race"];

#[test]
fn s362_an_input_with_no_iteration_protocol_renders_no_block() {
    for call in AGGREGATES {
        // Control: an array that `tsc` iterates keeps the block.
        let (control, rendered) = rejection("i32[]", call);
        assert_eq!(control.divergence, Some(Divergence::PromiseAllInput));
        assert!(rendered.contains("TypeScript accepts"), "{rendered}");
        for (ty, name) in [("i32", "i32"), ("boolean", "boolean"), ("C", "C")] {
            let (diagnostic, rendered) = rejection(ty, call);
            assert_eq!(diagnostic.divergence, None, "{ty} {call}");
            assert_eq!(
                diagnostic.message,
                format!("{call} requires Promise<T>[]; `{name}` is not an array")
            );
            assert!(!rendered.contains("TypeScript accepts"), "{rendered}");
        }
    }
}

#[test]
fn s362_an_iterable_input_keeps_the_block() {
    for call in AGGREGATES {
        for ty in ["i32[]", "string"] {
            let (diagnostic, rendered) = rejection(ty, call);
            assert_eq!(diagnostic.divergence, Some(Divergence::PromiseAllInput));
            assert_eq!(diagnostic.message, format!("{call} requires Promise<T>[]"));
            assert!(rendered.contains("TypeScript accepts"), "{rendered}");
        }
        // Control: a scalar input renders no block in the same shape.
        let (_, rendered) = rejection("i32", call);
        assert!(!rendered.contains("TypeScript accepts"), "{rendered}");
    }
}
