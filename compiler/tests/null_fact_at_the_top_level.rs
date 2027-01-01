//! The null fact holds at the top level of a module (compiler.md §379
//! rules 1 to 4). Each row is the top level of a module, and each row has
//! a control of the same shape that gives the other result. A test reads
//! the checker result only; the three tiers are not in this file. Each
//! row runs the checker one time, and the same call checks the row
//! against its `tsc` result.
//!
//! Cost (debug): 27 checker calls for 26 rows in the test process,
//! measured 0.05 s; no native build.

use subscript_compiler::{check_program, divergence::Divergence, Diagnostic, RuleCode, SourceFile};

const PRELUDE: &str = r#"class A { x: i32 = 1; }
function mk(): A | null { return new A(); }
class H { a: A | null = null; }
function fh(h: H): void { h.a = mk(); }
class S { static s: A | null = mk(); }
function fs(): void { S.s = mk(); }
"#;

/// The result of a row here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Here {
    /// Accepted.
    Accepted,
    /// Rejected with the null fact message, and a site has the class of a
    /// form that `tsc` rejects.
    Member,
    /// Rejected with this code and no null fact message.
    Other(RuleCode),
}

/// The programs of this section, each measured with `tsc` 5.9.2: (name,
/// the top level of the module after the prelude, the `tsc` result, the
/// result here). A row with a name that ends in `-control` is the control
/// of the row before it.
const ROWS: &[(&str, &str, Option<&str>, Here)] = &[
    // The six rows of the table of the section.
    (
        "t-declaration",
        r#"let gt: A | null = null; function fl(): void { gt = mk(); } fl(); if (gt !== null) { print(`${gt.x}`); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "t-declaration-control",
        r#"let gt: A | null = mk(); function fl(): void { gt = mk(); } fl(); if (gt !== null) { print(`${gt.x}`); }"#,
        None,
        Here::Accepted,
    ),
    (
        "t-store",
        r#"let gt: A | null = mk(); function fl(): void { gt = mk(); } gt = null; fl(); if (gt !== null) { print(`${gt.x}`); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "t-store-control",
        r#"let gt: A | null = mk(); function fl(): void { gt = mk(); } gt = mk(); fl(); if (gt !== null) { print(`${gt.x}`); }"#,
        None,
        Here::Accepted,
    ),
    (
        "t-field-of-a-const",
        r#"const h = new H(); function fl(): void { fh(h); } h.a = null; fl(); if (h.a !== null) { print(`${h.a.x}`); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "t-field-of-a-const-control",
        r#"const h = new H(); function fl(): void { fh(h); } h.a = mk(); fl(); if (h.a !== null) { print(`${h.a.x}`); }"#,
        None,
        Here::Accepted,
    ),
    (
        "t-null-as",
        r#"let gt: A | null = null as A | null; function fl(): void { gt = mk(); } fl(); if (gt !== null) { print(`${gt.x}`); }"#,
        None,
        Here::Accepted,
    ),
    (
        "t-null-as-control",
        r#"let gt: A | null = null; function fl(): void { gt = mk(); } fl(); if (gt !== null) { print(`${gt.x}`); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "t-then-a-value",
        r#"let gt: A | null = null; gt = mk(); if (gt !== null) { print(`${gt.x}`); }"#,
        None,
        Here::Accepted,
    ),
    (
        "t-then-a-value-control",
        r#"let gt: A | null = null; function fl(): void { gt = mk(); } gt = mk(); gt = null; fl(); if (gt !== null) { print(`${gt.x}`); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "t-test-in-a-function",
        r#"let gt: A | null = null; function fl(): void { gt = mk(); } function f(): void { fl(); if (gt !== null) { print(`${gt.x}`); } } f();"#,
        None,
        Here::Accepted,
    ),
    (
        "t-test-in-a-function-control",
        r#"let gt: A | null = null; function fl(): void { gt = mk(); } function f(): void { gt = null; fl(); if (gt !== null) { print(`${gt.x}`); } } f();"#,
        Some("TS2339"),
        Here::Member,
    ),
    // A store of null on one arm of an `if` gives no fact.
    (
        "t-one-arm",
        r#"let gt: A | null = mk(); function fl(): void { gt = mk(); } const on = mk() !== null; if (on) { gt = null; } fl(); if (gt !== null) { print(`${gt.x}`); }"#,
        None,
        Here::Accepted,
    ),
    (
        "t-one-arm-control",
        r#"let gt: A | null = mk(); function fl(): void { gt = mk(); } const on = mk() !== null; if (on) { gt = null; } else { gt = null; } fl(); if (gt !== null) { print(`${gt.x}`); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    // A loop with a store in its body has no fact at its head.
    (
        "t-loop",
        r#"let gt: A | null = null; for (let i = 0; i < 2; i++) { if (gt !== null) { print(`${gt.x}`); } gt = mk(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "t-loop-control",
        r#"let gt: A | null = null; function fl(): void { gt = mk(); } for (let i = 0; i < 2; i++) { fl(); if (gt !== null) { print(`${gt.x}`); } }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "t-after-a-loop",
        r#"let gt: A | null = null; for (let i = 0; i < 2; i++) { gt = mk(); } if (gt !== null) { print(`${gt.x}`); }"#,
        None,
        Here::Accepted,
    ),
    (
        "t-after-a-loop-control",
        r#"let gt: A | null = null; function fl(): void { gt = mk(); } for (let i = 0; i < 2; i++) { fl(); } if (gt !== null) { print(`${gt.x}`); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    // A copy between two globals: a declaration and a store.
    (
        "t-copy-declaration",
        r#"let g1: A | null = null; let g2: A | null = g1; function fl(): void { g2 = mk(); } fl(); if (g2 !== null) { print(`${g2.x}`); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "t-copy-declaration-control",
        r#"let g1: A | null = mk(); let g2: A | null = g1; function fl(): void { g2 = mk(); } fl(); if (g2 !== null) { print(`${g2.x}`); }"#,
        None,
        Here::Accepted,
    ),
    (
        "t-copy-store",
        r#"let g1: A | null = null; let g2: A | null = mk(); function fl(): void { g2 = mk(); } g2 = g1; fl(); if (g2 !== null) { print(`${g2.x}`); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "t-copy-store-control",
        r#"let g1: A | null = null; let g2: A | null = mk(); function fl(): void { g2 = mk(); } g1 = mk(); g2 = g1; fl(); if (g2 !== null) { print(`${g2.x}`); }"#,
        None,
        Here::Accepted,
    ),
    // A static field at the top level.
    (
        "t-static-field",
        r#"S.s = null; fs(); if (S.s !== null) { print(`${S.s.x}`); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "t-static-field-control",
        r#"S.s = mk(); fs(); if (S.s !== null) { print(`${S.s.x}`); }"#,
        None,
        Here::Accepted,
    ),
    // A local of a block at the top level keeps the rule of §378, and its
    // fact ends with the block.
    (
        "t-block-local",
        r#"function fl(): void {} { let a: A | null = null; fl(); if (a !== null) { print(`${a.x}`); } }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "t-block-local-control",
        r#"function fl(): void {} { let a: A | null = null; } { let a: A | null = mk(); fl(); if (a !== null) { print(`${a.x}`); } }"#,
        None,
        Here::Accepted,
    ),
];

/// The source of the row: the prelude, the top level, and an empty
/// `main`.
fn source(top_level: &str) -> String {
    format!("{PRELUDE}{top_level}\nexport function main(): void {{}}\n")
}

fn diagnostics(top_level: &str) -> Vec<Diagnostic> {
    check_program(&[SourceFile::new("top.ts", source(top_level).as_str())])
        .err()
        .unwrap_or_default()
}

/// The result here of the diagnostics `found`, or `None` if `found` is no
/// result of [`Here`].
fn classify(found: &[Diagnostic]) -> Option<Here> {
    let null_fact = |d: &Diagnostic| {
        d.code == RuleCode::S011
            && d.message.contains("TypeScript keeps the null fact")
            && d.message.contains("null as T | null")
    };
    let Some(first) = found.first() else {
        return Some(Here::Accepted);
    };
    if found.iter().all(null_fact) {
        return (found.iter().any(|d| d.divergence.is_none())
            && found.iter().all(|d| {
                d.divergence.is_none() || d.divergence == Some(Divergence::NullFactRead)
            }))
        .then_some(Here::Member);
    }
    found
        .iter()
        .all(|d| d.code == first.code && !null_fact(d))
        .then_some(Here::Other(first.code))
}

/// True when the result here agrees with the `tsc` result: a rejection
/// with the class of a form that `tsc` rejects is a row that `tsc`
/// rejects.
fn follows_tsc(here: Here, tsc: Option<&str>) -> bool {
    match here {
        Here::Accepted => tsc.is_none(),
        Here::Member | Here::Other(_) => tsc.is_some(),
    }
}

/// Runs the checker on each row with the prefix `prefix`, and asserts
/// that the prefix selects `count` rows. The result of each row is the
/// result that the row states, and it follows `tsc`.
fn rows_with_prefix(prefix: &str, count: usize) {
    let rows: Vec<_> = ROWS
        .iter()
        .filter(|(name, ..)| name.starts_with(prefix))
        .collect();
    assert_eq!(rows.len(), count, "{prefix}");
    for (name, top_level, tsc, here) in rows {
        let found = diagnostics(top_level);
        let result = classify(&found);
        assert_eq!(result, Some(*here), "{name}: {found:?}");
        if let Some(result) = result {
            assert!(
                follows_tsc(result, *tsc),
                "{name}: {result:?} here, `tsc` {tsc:?}"
            );
        }
    }
}

// Rules 1 to 3: the six rows of the table of the section, each with a
// control.
// Cost (debug): 12 checker calls; no native build.
#[test]
fn the_rows_of_the_table() {
    for prefix in [
        "t-declaration",
        "t-store",
        "t-field-of-a-const",
        "t-null-as",
        "t-then-a-value",
        "t-test-in-a-function",
    ] {
        rows_with_prefix(prefix, 2);
    }
}

// Rule 1: the join of an `if`, and the loop summary.
// Cost (debug): 6 checker calls; no native build.
#[test]
fn the_top_level_joins_and_loops_follow_the_flow() {
    rows_with_prefix("t-one-arm", 2);
    rows_with_prefix("t-loop", 2);
    rows_with_prefix("t-after-a-loop", 2);
}

// Rules 1 and 2: a copy between two globals, in a declaration and in a
// store.
// Cost (debug): 4 checker calls; no native build.
#[test]
fn a_copy_between_two_globals_gives_the_fact() {
    rows_with_prefix("t-copy-", 4);
}

// Rule 1: a static field, and a local of a block at the top level.
// Cost (debug): 4 checker calls; no native build.
#[test]
fn a_static_field_and_a_block_local_at_the_top_level() {
    rows_with_prefix("t-static-field", 2);
    rows_with_prefix("t-block-local", 2);
}

// Rule 4: the message and the position of the first row. The position is
// the place at the read.
// Cost (debug): 1 checker call; no native build.
#[test]
fn the_message_names_the_place_and_the_line_of_the_declaration() {
    let top_level = ROWS
        .iter()
        .find(|(name, ..)| *name == "t-declaration")
        .map(|(_, top_level, ..)| *top_level)
        .unwrap_or_default();
    let line = PRELUDE.lines().count() as u32 + 1;
    let found = diagnostics(top_level);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].message,
        format!(
            "TypeScript keeps the null fact for `gt` from the store at line {line}. Calls do not change that fact. Equality operands, declared parameter arguments, annotated bindings, declared field or binding stores, and direct returns accept the narrowed place. Inferred `const` copies and switch subjects also accept it. Template spans, string addition operands, and truth tests of nullable types with no false value also accept it. Write `null as T | null` in that store."
        )
    );
    let column = top_level
        .find("gt.x")
        .map(|at| at as u32 + 1)
        .unwrap_or_default();
    assert_eq!((found[0].pos.line, found[0].pos.col), (line, column));
    assert_eq!(found[0].divergence, None);
}
