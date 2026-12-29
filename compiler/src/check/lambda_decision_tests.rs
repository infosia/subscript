//! Default checks share identities and class instances (§443.1a).
use super::*;
thread_local! {
    static COUNTS: RefCell<Vec<(usize, usize, usize)>> = const { RefCell::new(Vec::new()) };
}
pub(super) fn record(c: &Checker<'_>) {
    COUNTS.with(|counts| {
        counts
            .borrow_mut()
            .push((c.next_lambda_id, c.classes.len(), c.diags.len()))
    });
}
/// This test checks six small programs without an engine subprocess.
#[test]
fn defaults_check_once_in_both_forms() {
    for (default, annotation) in [
        ("[1, 2].map((v: i32): i32 => v).length", "i32"),
        ("new Box<i32>(2)", "Box<i32>"),
        ("missing", "i32"),
    ] {
        let mut results = Vec::new();
        for annotated in [false, true] {
            COUNTS.with(|counts| counts.borrow_mut().clear());
            let ann = if annotated {
                format!(": {annotation}")
            } else {
                String::new()
            };
            let source = format!("class Box<T> {{ value: T; constructor(value: T) {{ this.value = value; }} }} export function main(): void {{ const L = (b{ann} = {default}): void => {{}}; }}");
            let result = crate::check_program(&[crate::SourceFile::entry("decision.ts", source)]);
            if default == "missing" {
                assert_eq!(result.unwrap_err().len(), 1);
            } else {
                assert!(result.is_ok(), "{result:?}");
            }
            results.push(COUNTS.with(|counts| counts.borrow().last().copied()));
        }
        assert_eq!(results[0], results[1], "{default}");
    }
}
