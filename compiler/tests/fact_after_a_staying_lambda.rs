//! A staying lambda that does not write a binding keeps its fact
//! (compiler.md §377 rules 1 to 7). Each form has a control of the same
//! shape that gives the other result. A test reads the checker result
//! only; the three tiers are not in this file.
//!
//! Cost (debug): 30 checker calls in the test process, measured 0.06 s; no
//! native build.

use subscript_compiler::{check_program, Diagnostic, RuleCode, SourceFile};

const PRELUDE: &str = "class A { x: i32 = 1; }\n\
function mk(): A | null { return new A(); }\n\
function make(n: i32[], k: i32): A { return new A(); }\n\
class H { c: A | null = new A(); }\n\
@ValueType class V { x: i32 = 0; bump(): void { this.x += 10; } set(v: i32): void { this.x = v; } }\n";

/// The source with `function` after the prelude and an empty `main`.
fn source(function: &str) -> String {
    format!("{PRELUDE}{function}\nexport function main(): void {{}}\n")
}

fn diagnostics(source: &str) -> Vec<Diagnostic> {
    check_program(&[SourceFile::new("fact.ts", source)])
        .err()
        .unwrap_or_default()
}

/// The programs of this section, each measured with `tsc` 5.9.2: (name,
/// the function, the `tsc` result, the codes here). Each row with a name
/// that ends in `-writes` is the control of the row before it. No row
/// is accepted here and rejected by `tsc` (compiler.md §377.2 item 5).
const ROWS: &[(&str, &str, Option<&str>, &[RuleCode])] = &[
    // Rule 1, the first row of the problem: the write before the test.
    ("r1-write-before", "function f(xs: i32[]): i32 { let a: A | null = null; a = mk(); if (a === null) { return -1; } let s: i32 = 0; xs.forEach((x: i32): void => { s += a.x + x; }); return s + a.x; }", None, &[]),
    ("r1-write-before-writes", "function f(xs: i32[]): i32 { let a: A | null = null; a = mk(); if (a === null) { return -1; } let s: i32 = 0; xs.forEach((x: i32): void => { s += x; a = mk(); }); return s + a.x; }", None, &[RuleCode::S011]),
    // Rule 1, the second row: the write after the read.
    ("r1-write-after", "function f(xs: i32[]): i32 { let a: A | null = mk(); let n: i32 = 0; if (a !== null) { xs.forEach((x: i32): void => { n += a === null ? 0 : 1; }); n = n + a.x; a = mk(); } return n; }", None, &[]),
    ("r1-write-after-writes", "function f(xs: i32[]): i32 { let a: A | null = mk(); let n: i32 = 0; if (a !== null) { xs.forEach((x: i32): void => { n += 1; a = null; }); n = n + a.x; a = mk(); } return n; }", None, &[RuleCode::S011]),
    // Rule 1, the third row: a lambda in a loop.
    ("r1-loop", "function f(xs: i32[]): i32 { let a: A | null = mk(); let n: i32 = 0; if (a !== null) { for (const x of xs) { xs.forEach((y: i32): void => { n += a === null ? 0 : y; }); n = n + a.x + x; } } a = mk(); return n; }", None, &[]),
    ("r1-loop-writes", "function f(xs: i32[]): i32 { let a: A | null = mk(); let n: i32 = 0; if (a !== null) { for (const x of xs) { xs.forEach((y: i32): void => { n += y; a = mk(); }); n = n + a.x + x; } } a = mk(); return n; }", None, &[RuleCode::S011]),
    // Rule 1, the fourth row: a lambda that the program calls at once.
    ("r1-at-once", "function f(): i32 { let a: A | null = mk(); let n: i32 = 0; if (a !== null) { const r: i32 = ((): i32 => (a === null ? 0 : 1))(); n = r + a.x; } a = mk(); return n; }", None, &[]),
    ("r1-at-once-writes", "function f(): i32 { let a: A | null = mk(); let n: i32 = 0; if (a !== null) { const r: i32 = ((): i32 => { a = mk(); return 1; })(); n = r + a.x; } a = mk(); return n; }", Some("TS18047"), &[RuleCode::S011]),
    // Rule 1: a write in a nested staying lambda is in the lambda.
    ("r1-nested", "function f(xs: i32[]): i32 { let a: A | null = mk(); let n: i32 = 0; if (a !== null) { xs.forEach((x: i32): void => { xs.forEach((y: i32): void => { n += a === null ? 0 : y; }); }); n = n + a.x; } a = mk(); return n; }", None, &[]),
    ("r1-nested-writes", "function f(xs: i32[]): i32 { let a: A | null = mk(); let n: i32 = 0; if (a !== null) { xs.forEach((x: i32): void => { xs.forEach((y: i32): void => { n += y; a = mk(); }); }); n = n + a.x; } a = mk(); return n; }", None, &[RuleCode::S011]),
    // Rule 1: a write of another binding in the lambda.
    ("r1-other-binding", "function f(xs: i32[]): i32 { let a: A | null = mk(); let b: A | null = mk(); if (a !== null) { xs.forEach((x: i32): void => { b = a === null ? null : mk(); }); return a.x; } a = mk(); return 0; }", None, &[]),
    ("r1-other-binding-writes", "function f(xs: i32[]): i32 { let a: A | null = mk(); let b: A | null = mk(); if (a !== null) { xs.forEach((x: i32): void => { a = b === null ? null : mk(); }); return a.x; } a = mk(); return 0; }", None, &[RuleCode::S011]),
    // Rule 1: a path store of a value type binding in the lambda does not
    // end a fact of another binding.
    ("r1-path-store", "function f(xs: i32[]): i32 { let a: A | null = mk(); let v = new V(); v = new V(); if (a !== null) { xs.forEach((x: i32): void => { v.x = x; n(a === null); }); return a.x + v.x; } a = mk(); return 0; } function n(c: boolean): void {}", None, &[]),
    ("r1-path-store-writes", "function f(xs: i32[]): i32 { let a: A | null = mk(); let v = new V(); v = new V(); if (a !== null) { xs.forEach((x: i32): void => { v.x = x; a = mk(); }); return a.x + v.x; } a = mk(); return 0; } function n(c: boolean): void {}", None, &[RuleCode::S011]),
    // Rule 1: a store expression of the binding that holds the lambda is
    // not a write in the lambda. The read in the argument after the
    // lambda keeps the fact.
    ("r1-store-holds-lambda", "function f(xs: i32[]): i32 { let a: A | null = mk(); if (a !== null) { a = make(xs.map((x: i32): i32 => (a === null ? 0 : 1)), a.x); return a.x; } return 0; }", None, &[]),
    ("r1-store-holds-lambda-writes", "function f(xs: i32[]): i32 { let a: A | null = mk(); if (a !== null) { a = make(xs.map((x: i32): i32 => { a = null; return 1; }), a.x); return a.x; } return 0; }", None, &[RuleCode::S011]),
    // Rule 2: the loop summary. The read is before the lambda in the
    // body, so only the summary of the loop can end the fact.
    ("r2-loop-reads", "function f(xs: i32[]): i32 { let a: A | null = mk(); let n: i32 = 0; if (a !== null) { for (const x of xs) { n = n + a.x; xs.forEach((y: i32): void => { n += a === null ? 0 : y; }); } } a = mk(); return n; }", None, &[]),
    ("r2-loop-writes", "function f(xs: i32[]): i32 { let a: A | null = mk(); let n: i32 = 0; if (a !== null) { for (const x of xs) { n = n + a.x; xs.forEach((y: i32): void => { n += y; a = mk(); }); } } a = mk(); return n; }", None, &[RuleCode::S011]),
    // Rule 3: the body of a lambda with a write after it starts with no
    // fact. The control has the write before the test.
    ("r3-body-write-after", "function f(xs: i32[]): i32 { let a: A | null = mk(); let n: i32 = 0; if (a !== null) { xs.forEach((x: i32): void => { n = n + a.x; }); n = n + a.x; a = mk(); } return n; }", Some("TS18047"), &[RuleCode::S011]),
    ("r3-body-write-before", "function f(xs: i32[]): i32 { let a: A | null = null; a = mk(); let n: i32 = 0; if (a !== null) { xs.forEach((x: i32): void => { n = n + a.x; }); n = n + a.x; } return n; }", None, &[]),
    // Rule 5: a fact of a field path of a binding that a staying lambda
    // captures by reference ends at the lambda. The control has no
    // lambda.
    ("r5-field-path", "function f(xs: i32[]): i32 { let h: H = new H(); h = new H(); let n: i32 = 0; if (h.c !== null) { xs.forEach((x: i32): void => { n += x; n += h.c === null ? 0 : 1; }); n = n + h.c.x; } return n; }", None, &[RuleCode::S011]),
    ("r5-field-path-no-lambda", "function f(xs: i32[]): i32 { let h: H = new H(); h = new H(); let n: i32 = 0; if (h.c !== null) { n += xs.length; n = n + h.c.x; } return n; }", None, &[]),
];

/// The codes of the row `name`.
fn row_codes(name: &str) -> Vec<RuleCode> {
    let (_, function, _, _) = ROWS
        .iter()
        .find(|(row, ..)| *row == name)
        .unwrap_or_else(|| panic!("no row `{name}`"));
    diagnostics(&source(function))
        .iter()
        .map(|d| d.code)
        .collect()
}

/// Asserts the codes of each row with the prefix `prefix`, and that the
/// prefix selects `count` rows.
fn rows_with_prefix(prefix: &str, count: usize) {
    let rows: Vec<_> = ROWS
        .iter()
        .filter(|(name, ..)| name.starts_with(prefix))
        .collect();
    assert_eq!(rows.len(), count, "{prefix}");
    for (name, _, _, codes) in rows {
        assert_eq!(&row_codes(name), codes, "{name}");
    }
}

// Rule 1: each row of the problem, a write in a nested staying lambda, a
// write of another binding, a path store of a value type binding, and a
// store expression that holds the lambda. Each row has a control in which
// the lambda writes the binding.
// Cost (debug): 16 checker calls; no native build.
#[test]
fn rule_1_a_fact_ends_only_at_a_lambda_that_writes_the_binding() {
    rows_with_prefix("r1-", 16);
}

// Rule 2: the loop summary reads a lambda as a store only for a binding
// that the lambda writes.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_2_the_loop_summary_reads_only_a_lambda_that_writes() {
    rows_with_prefix("r2-", 2);
}

// Rule 3: the fact at the start of the lambda body does not change. The
// S011 is in the lambda body, and the read after the lambda keeps the
// fact.
// Cost (debug): 3 checker calls; no native build.
#[test]
fn rule_3_the_fact_at_the_start_of_the_lambda_body_does_not_change() {
    rows_with_prefix("r3-", 2);
    let (_, function, _, _) = ROWS
        .iter()
        .find(|(name, ..)| *name == "r3-body-write-after")
        .unwrap_or_else(|| panic!("no row"));
    let found = diagnostics(&source(function));
    let column = function
        .find("n = n + a.x; });")
        .map(|at| at as u32 + "n = n + ".len() as u32 + 1);
    assert_eq!(found.len(), 1, "{found:?}");
    let line = PRELUDE.lines().count() as u32 + 1;
    assert_eq!((found[0].pos.line, Some(found[0].pos.col)), (line, column));
}

// Rule 4: the null fact does not change. A store of `null` in a callback
// leaves the null fact of the local, and a member use is S011; the
// control has the store in the flow of the function.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_4_the_null_fact_does_not_change() {
    let stored = "function f(xs: i32[]): i32 { let a: A | null = null; xs.forEach((x: i32): void => { a = mk(); }); return a.x; }";
    assert_eq!(
        diagnostics(&source(stored))
            .iter()
            .map(|d| d.code)
            .collect::<Vec<_>>(),
        [RuleCode::S011]
    );
    let in_flow = "function f(xs: i32[]): i32 { let a: A | null = null; xs.forEach((x: i32): void => { print(`${x}`); }); a = new A(); return a.x; }";
    assert!(diagnostics(&source(in_flow)).is_empty());
}

// Rule 5: a fact of a field path ends at a lambda that captures the
// binding by reference; the control has no lambda.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_5_a_fact_of_a_field_path_does_not_change() {
    rows_with_prefix("r5-", 2);
}

/// The `writes` flag of each capture of `name` in the HIR of the
/// accepted `source`, in the order of the HIR text, with its
/// `by_reference` flag.
fn capture_flags(source: &str, name: &str) -> Vec<(bool, bool)> {
    let module = check_program(&[SourceFile::new("fact.ts", source)])
        .unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
    let text = format!("{module:?}");
    let marker = format!("Capture {{ name: \"{name}\",");
    let flag = |rest: &str, field: &str| {
        rest.find(field)
            .map(|at| rest[at + field.len()..].starts_with("true"))
    };
    text.match_indices(&marker)
        .filter_map(|(start, _)| {
            let rest = &text[start..];
            Some((flag(rest, "by_reference: ")?, flag(rest, "writes: ")?))
        })
        .collect()
}

// Rule 7: the capture record states that the lambda holds a write site
// of the binding. A path store whose call holds the lambda in an
// argument is not in the lambda; the control calls the method in the
// lambda. A store expression of a reference binding that holds the
// lambda is not in it either. A write in a nested lambda is in each
// lambda that holds it. A capture by value has no write.
// Cost (debug): 5 checker calls; no native build.
#[test]
fn rule_7_the_capture_record_states_a_write_in_the_lambda() {
    let path = "function f(xs: i32[]): i32 { let v = new V(); v = new V(); v.set(xs.reduce((acc: i32, x: i32): i32 => acc + v.x + x, 0)); return v.x; }";
    assert_eq!(capture_flags(&source(path), "v"), [(true, false)]);
    let path_writes = "function f(xs: i32[]): i32 { let v = new V(); v = new V(); v.set(xs.reduce((acc: i32, x: i32): i32 => { v.bump(); return acc + x; }, 0)); return v.x; }";
    assert_eq!(capture_flags(&source(path_writes), "v"), [(true, true)]);
    let holds = ROWS
        .iter()
        .find(|(name, ..)| *name == "r1-store-holds-lambda")
        .map_or("", |row| row.1);
    assert_eq!(capture_flags(&source(holds), "a"), [(true, false)]);
    let nested = "function f(xs: i32[]): i32 { let a: A | null = mk(); xs.forEach((x: i32): void => { xs.forEach((y: i32): void => { a = mk(); }); }); return a === null ? 0 : 1; }";
    assert_eq!(
        capture_flags(&source(nested), "a"),
        [(true, true), (true, true)]
    );
    let by_value = "function f(xs: i32[]): i32 { let a: A | null = null; a = mk(); const g = (): i32 => (a === null ? 0 : 1); return g(); }";
    assert_eq!(capture_flags(&source(by_value), "a"), [(false, false)]);
}

// Each row against `tsc` 5.9.2: a row that `tsc` rejects is rejected here
// (compiler.md §377.2 item 5).
// Cost (debug): no checker call; the codes come from the table.
#[test]
fn no_row_is_accepted_here_and_rejected_by_tsc() {
    for (name, _, tsc, codes) in ROWS {
        assert!(
            tsc.is_none() || !codes.is_empty(),
            "{name}: accepted here, and `tsc` rejects it"
        );
    }
}
