//! A non-null fact holds from one top-level statement to the next
//! (compiler.md §380 rules 1 to 6). Each row is the top level of a module,
//! and each row has a control of the same shape that gives the other
//! result. A test reads the checker result only; the three tiers are not
//! in this file, because no lowering changes (§380 rule 7). Each row runs
//! the checker one time, and the same call checks the row against its
//! `tsc` result.
//!
//! Cost (debug): 50 checker calls for 46 rows, the diagnostic pair, and
//! the module pair in the test process, measured 0.05 s; no native build.

use subscript_compiler::{check_program, divergence::Divergence, Diagnostic, RuleCode, SourceFile};

const PRELUDE: &str = r#"class A { x: i32 = 1; }
function mk(): A | null { return new A(); }
function note(): void {}
class H { a: A | null = null; }
"#;

/// The result of a row here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Here {
    /// Accepted.
    Accepted,
    /// Rejected with S011 for a value that can be null, as `tsc` rejects
    /// it.
    Nullable,
    /// Rejected with S011 at a read after a call or a store ended the
    /// fact of a shared location: the site of collisions.md C17. `tsc`
    /// accepts such a read after a call, and it rejects it after a lambda
    /// that it does not follow.
    Shared,
}

/// The programs of this section, each measured with `tsc` 5.9.2: (name,
/// the top level of the module after the prelude, the `tsc` result, the
/// result here). A row with a name that ends in `-control` is the control
/// of the row before it.
const ROWS: &[(&str, &str, Option<&str>, Here)] = &[
    // The ten rows of the table of the section.
    (
        "t-default-store",
        r#"let gt: A | null = mk(); gt = new A(); print(`${gt.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-default-store-control",
        r#"let gt: A | null = mk(); gt = mk(); print(`${gt.x}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    (
        "t-default-test",
        r#"let gt: A | null = mk(); if (gt === null) { gt = new A(); } print(`${gt.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-default-test-control",
        r#"let gt: A | null = mk(); if (gt === null) { gt = mk(); } print(`${gt.x}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    (
        "t-let-declaration",
        r#"let gt: A | null = new A(); print(`${gt.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-let-declaration-control",
        r#"let gt: A | null = mk(); print(`${gt.x}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    (
        "t-const-declaration",
        r#"const gc: A | null = new A(); print(`${gc.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-const-declaration-control",
        r#"const gc: A | null = mk(); print(`${gc.x}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    (
        "t-field-of-a-const",
        r#"const h = new H(); h.a = new A(); print(`${h.a.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-field-of-a-const-control",
        r#"const h = new H(); h.a = mk(); print(`${h.a.x}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    (
        "t-annotated-local",
        r#"let gt: A | null = mk(); gt = new A(); const v: i32 = gt.x; print(`${v}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-annotated-local-control",
        r#"let gt: A | null = mk(); gt = mk(); const v: i32 = gt.x; print(`${v}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    (
        "t-test-of-a-const",
        r#"const gc: A | null = mk(); if (gc !== null) { print(`${gc.x}`); }"#,
        None,
        Here::Accepted,
    ),
    (
        "t-test-of-a-const-control",
        r#"const gc: A | null = mk(); if (gc === null) { print("none"); } print(`${gc.x}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    (
        "t-call-between",
        r#"let gt: A | null = mk(); gt = new A(); note(); print(`${gt.x}`);"#,
        None,
        Here::Shared,
    ),
    (
        "t-call-between-control",
        r#"let gt: A | null = mk(); gt = new A(); print(`${gt.x}`); note();"#,
        None,
        Here::Accepted,
    ),
    (
        "t-in-a-function",
        r#"let gt: A | null = mk(); function f(): void { gt = new A(); print(`${gt.x}`); } f();"#,
        None,
        Here::Accepted,
    ),
    (
        "t-in-a-function-control",
        r#"let gt: A | null = mk(); function f(): void { gt = new A(); note(); print(`${gt.x}`); } f();"#,
        None,
        Here::Shared,
    ),
    // Rule 3: a store of a value that can be null ends the fact.
    (
        "t-nullable-store",
        r#"let gt: A | null = new A(); gt = mk(); print(`${gt.x}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    (
        "t-nullable-store-control",
        r#"let gt: A | null = new A(); gt = new A(); print(`${gt.x}`);"#,
        None,
        Here::Accepted,
    ),
    // Rule 4: a function declaration, an interface, and a type alias run
    // no code.
    (
        "t-function-declaration",
        r#"let gt: A | null = mk(); gt = new A(); function q(): void { gt = null; } print(`${gt.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-function-declaration-control",
        r#"let gt: A | null = mk(); gt = new A(); function q(): void { gt = null; } q(); print(`${gt.x}`);"#,
        None,
        Here::Shared,
    ),
    (
        "t-interface-and-alias",
        r#"let gt: A | null = mk(); gt = new A(); interface I { size(): i32; } type T = i32; const t: T = 1; print(`${gt.x} ${t}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-interface-and-alias-control",
        r#"let gt: A | null = mk(); gt = new A(); interface I { size(): i32; } type T = i32; note(); const t: T = 1; print(`${gt.x} ${t}`);"#,
        None,
        Here::Shared,
    ),
    // Rule 4: a static initializer runs at the class declaration.
    (
        "t-static-initializer-call",
        r#"function one(): i32 { return 1; } let gt: A | null = mk(); gt = new A(); class K { static k: i32 = one(); } print(`${gt.x}`);"#,
        None,
        Here::Shared,
    ),
    (
        "t-static-initializer-call-control",
        r#"function one(): i32 { return 1; } let gt: A | null = mk(); gt = new A(); class K { k: i32 = one(); } print(`${gt.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-static-literal",
        r#"let gt: A | null = mk(); gt = new A(); class K { static k: i32 = 1; } print(`${gt.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-static-literal-control",
        r#"let gt: A | null = mk(); gt = new A(); class K { static k: A | null = mk(); } print(`${gt.x}`);"#,
        None,
        Here::Shared,
    ),
    // A fact from a test with an early exit form at the top level.
    (
        "t-early-exit",
        r#"let gt: A | null = mk(); if (gt === null) { throw new Error("none"); } print(`${gt.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-early-exit-control",
        r#"let gt: A | null = mk(); if (gt === null) { print("none"); } print(`${gt.x}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    // A fact made in a block or in a loop body, and read after it.
    (
        "t-block",
        r#"let gt: A | null = mk(); { gt = new A(); } print(`${gt.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-block-control",
        r#"let gt: A | null = mk(); { gt = mk(); } print(`${gt.x}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    (
        "t-loop-body",
        r#"let gt: A | null = mk(); while (true) { gt = new A(); break; } print(`${gt.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "t-loop-body-control",
        r#"let gt: A | null = mk(); for (let i = 0; i < 2; i++) { gt = new A(); } print(`${gt.x}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    // Rules 3 and 4: programs where the global is null at the read
    // (`node` stops there). Each control reads before the code that
    // stores `null`.
    (
        "u-static-store",
        r#"let gt: A | null = new A(); function clr(): i32 { gt = null; return 1; } class K { static k: i32 = clr(); } print(`${gt.x}`);"#,
        None,
        Here::Shared,
    ),
    (
        "u-static-store-control",
        r#"let gt: A | null = new A(); function clr(): i32 { gt = null; return 1; } print(`${gt.x}`); class K { static k: i32 = clr(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "u-lambda-called-at-once",
        r#"let gt: A | null = new A(); ((): void => { gt = null; })(); print(`${gt.x}`);"#,
        Some("TS18047"),
        Here::Shared,
    ),
    (
        "u-lambda-called-at-once-control",
        r#"let gt: A | null = new A(); print(`${gt.x}`); ((): void => { gt = null; })();"#,
        None,
        Here::Accepted,
    ),
    (
        "u-callback",
        r#"let gt: A | null = new A(); const xs: i32[] = [1]; xs.forEach((v: i32): void => { gt = null; }); print(`${gt.x}`);"#,
        None,
        Here::Shared,
    ),
    (
        "u-callback-control",
        r#"let gt: A | null = new A(); print(`${gt.x}`); const xs: i32[] = [1]; xs.forEach((v: i32): void => { gt = null; });"#,
        None,
        Here::Accepted,
    ),
    (
        "u-loop",
        r#"let gt: A | null = new A(); for (let i = 0; i < 2; i++) { print(`${gt.x}`); gt = null; }"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    (
        "u-loop-control",
        r#"let gt: A | null = new A(); for (let i = 0; i < 2; i++) { gt = new A(); print(`${gt.x}`); gt = null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "u-try",
        r#"let gt: A | null = new A(); try { gt = null; throw new Error("e"); } catch (e) { print("c"); } print(`${gt.x}`);"#,
        Some("TS18047"),
        Here::Nullable,
    ),
    (
        "u-try-control",
        r#"let gt: A | null = new A(); try { gt = new A(); } catch (e) { gt = new A(); } print(`${gt.x}`);"#,
        None,
        Here::Accepted,
    ),
    (
        "u-hoisted-function",
        r#"let gt: A | null = mk(); gt = new A(); print(`${q()}`); print(`${gt.x}`); function q(): i32 { gt = null; return 1; }"#,
        None,
        Here::Shared,
    ),
    (
        "u-hoisted-function-control",
        r#"let gt: A | null = mk(); gt = new A(); print(`${gt.x}`); print(`${q()}`); function q(): i32 { gt = null; return 1; }"#,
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
    if found.is_empty() {
        return Some(Here::Accepted);
    }
    if found.iter().any(|d| d.code != RuleCode::S011) {
        return None;
    }
    if found
        .iter()
        .all(|d| d.divergence == Some(Divergence::SharedLocationNarrowing))
    {
        return Some(Here::Shared);
    }
    found
        .iter()
        .all(|d| d.divergence.is_none())
        .then_some(Here::Nullable)
}

/// True when the result here agrees with the `tsc` result: a program
/// accepted here is accepted by `tsc` (design invariant 5). A rejection
/// that `tsc` accepts is the divergence of collisions.md C17.
fn follows_tsc(here: Here, tsc: Option<&str>) -> bool {
    match here {
        Here::Accepted => tsc.is_none(),
        Here::Nullable => tsc.is_some(),
        Here::Shared => true,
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

// Rules 1, 2, 3, and 5: the ten rows of the table of the section, each
// with a control.
// Cost (debug): 18 checker calls; no native build.
#[test]
fn the_rows_of_the_table() {
    for prefix in [
        "t-default-store",
        "t-default-test",
        "t-let-declaration",
        "t-const-declaration",
        "t-field-of-a-const",
        "t-annotated-local",
        "t-test-of-a-const",
        "t-call-between",
        "t-in-a-function",
    ] {
        rows_with_prefix(prefix, 2);
    }
}

// Rule 3: a store of a value that can be null ends the fact.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn a_nullable_store_ends_the_fact() {
    rows_with_prefix("t-nullable-store", 2);
}

// Rule 4: a function declaration, an interface, a type alias, and a class
// with no static member run no code; a static initializer with a call
// ends the fact, and a literal one does not.
// Cost (debug): 8 checker calls; no native build.
#[test]
fn a_declaration_ends_the_fact_only_if_it_runs_code() {
    rows_with_prefix("t-function-declaration", 2);
    rows_with_prefix("t-interface-and-alias", 2);
    rows_with_prefix("t-static-initializer-call", 2);
    rows_with_prefix("t-static-literal", 2);
}

// Rule 1: a fact from a test with an early exit, and a fact made in a
// block or in a loop body and read after it.
// Cost (debug): 6 checker calls; no native build.
#[test]
fn the_top_level_flow_keeps_a_fact_across_a_statement() {
    rows_with_prefix("t-early-exit", 2);
    rows_with_prefix("t-block", 2);
    rows_with_prefix("t-loop-body", 2);
}

// Rules 3 and 4: each program where the global is null at the read is
// rejected.
// Cost (debug): 12 checker calls; no native build.
#[test]
fn a_read_where_the_global_is_null_is_rejected() {
    rows_with_prefix("u-", 12);
}

// Rule 3: the diagnostic at a read after a call at the top level is the
// diagnostic of the same read in a function body. The carried fact keeps
// the record of the call that ended it.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn a_call_at_the_top_level_gives_the_diagnostic_of_a_function_body() {
    let row = |name: &str| {
        ROWS.iter()
            .find(|(row, ..)| *row == name)
            .map(|(_, top_level, ..)| diagnostics(top_level))
            .unwrap_or_default()
    };
    let top = row("t-call-between");
    let body = row("t-in-a-function-control");
    assert_eq!(top.len(), 1, "{top:?}");
    assert_eq!(body.len(), 1, "{body:?}");
    assert_eq!(top[0].message, body[0].message);
    assert_eq!(top[0].divergence, body[0].divergence);
    assert_eq!(top[0].divergence, Some(Divergence::SharedLocationNarrowing));
}

// Rule 1: a fact does not go to another module. `lib.ts` reads its own
// global after its declaration; the entry module reads the imported
// global with no fact (`tsc` 5.9.2: TS18047), and its control tests it.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn a_fact_does_not_go_to_another_module() {
    let lib = "export class A { x: i32 = 1; }\n\
               export let gt: A | null = new A();\n\
               print(`lib: ${gt.x}`);\n";
    let files = |main: &str| {
        check_program(&[
            SourceFile::entry("main.ts", main),
            SourceFile::new("lib.ts", lib),
        ])
        .err()
        .unwrap_or_default()
    };
    let read = files(
        "import { gt } from \"./lib\";\nprint(`main: ${gt.x}`);\nexport function main(): void {}\n",
    );
    assert_eq!(classify(&read), Some(Here::Nullable), "{read:?}");
    assert_eq!(read[0].pos.file, "main.ts");
    let control = files(
        "import { gt } from \"./lib\";\nif (gt !== null) { print(`main: ${gt.x}`); }\n\
         export function main(): void {}\n",
    );
    assert_eq!(classify(&control), Some(Here::Accepted), "{control:?}");
}
