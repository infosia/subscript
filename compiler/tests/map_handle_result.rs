//! compiler.md §373 rule 10: `map` takes a callback result that is a
//! handle, and each other counted position of §171 rule 5a stays
//! rejected.
//!
//! Each rejected form has the accepted form of rule 1 as its control,
//! in the same program text with one line changed.
//!
//! Cost: twenty-three checker runs on short programs; no code generation and
//! no external process.

use subscript_compiler::{check_program, Diagnostic, RuleCode, SourceFile};

fn program(line: &str) -> String {
    format!(
        "async function work(x: i32): Promise<i32> {{ return x; }}
function* gen(x: i32): Generator<i32> {{ yield x; }}
export async function main(): Promise<void> {{
  const xs: i32[] = [1];
  const fx: FixedArray<i32, 1> = [1];
  const jobs: Promise<i32>[] = [work(1)];
  {line}
  await Promise.all(jobs);
}}
"
    )
}

fn check(line: &str) -> Result<(), Vec<Diagnostic>> {
    let source = program(line);
    check_program(&[SourceFile::new("map-handle-result.ts", source.as_str())]).map(|_| ())
}

/// The control of each row: rule 1 accepts a handle result on a dynamic
/// array and on a `FixedArray`, for each callback form of rule 3.
#[test]
fn a_handle_result_is_accepted_for_each_callback_form() {
    for line in [
        "await Promise.all(xs.map(work));",
        "await Promise.all(xs.map((x: i32): Promise<i32> => work(x)));",
        "await Promise.all(xs.map(async (x: i32): Promise<i32> => (await work(x)) + 1));",
        "const f: (x: i32) => Promise<i32> = work; await Promise.all(xs.map(f));",
        "await Promise.all(fx.map(work));",
        "const held: Promise<i32>[] = xs.map(work); await Promise.all(held);",
    ] {
        check(line).unwrap_or_else(|errors| panic!("{line}: {errors:?}"));
    }
}

/// Each other position of §171 rule 5a keeps its S014 diagnostic.
#[test]
fn each_other_counted_position_stays_rejected() {
    for (line, message) in [
        (
            "jobs.map((j: Promise<i32>): i32 => 1);",
            "`map` cannot carry a counted element type (§171)",
        ),
        (
            "const a = jobs.map((j: Promise<i32>): Promise<i32> => j);",
            "`map` cannot carry a counted element type (§171)",
        ),
        (
            "xs.map((x: i32): Promise<i32>[] => [work(x)]);",
            "`map` cannot carry a counted callback result (§171)",
        ),
        (
            "xs.map((x: i32): FixedArray<Promise<i32>, 1> => [work(x)]);",
            "`map` cannot carry a counted callback result (§171)",
        ),
        (
            "const m = fx.map((x: i32): Promise<i32>[] => [work(x)]);",
            "`map` cannot carry a counted callback result (§171)",
        ),
        (
            "xs.map((x: i32): Generator<i32> => gen(x));",
            "`map` cannot carry a counted callback result (§171); a generator is a counted type (§176). Use `for (const value of values) { ... }`.",
        ),
        (
            "xs.flatMap((x: i32): Promise<i32>[] => [work(x)]);",
            "`flatMap` cannot carry a counted callback result (§171)",
        ),
        (
            "const r = xs.reduce((acc: Promise<i32>, x: i32): Promise<i32> => acc, work(0));",
            "the `reduce` accumulator crosses the runtime↔script boundary; `Promise<i32>` is outside the supported kinds (Q22)",
        ),
        (
            "const r = xs.reduceRight((acc: Promise<i32>, x: i32): Promise<i32> => acc, work(0));",
            "the `reduceRight` accumulator crosses the runtime↔script boundary; `Promise<i32>` is outside the supported kinds (Q22)",
        ),
        (
            "const g = Map.groupBy(xs, (x: i32): Promise<i32> => work(x));",
            "`Map.groupBy` cannot carry a counted callback result (§171)",
        ),
        (
            "xs.filter(async (x: i32): Promise<boolean> => true);",
            "`filter` cannot carry a counted callback result (§171)",
        ),
        (
            "xs.some(async (x: i32): Promise<boolean> => true);",
            "`some` cannot carry a counted callback result (§171)",
        ),
        (
            "xs.every(async (x: i32): Promise<boolean> => true);",
            "`every` cannot carry a counted callback result (§171)",
        ),
        (
            "xs.findIndex(async (x: i32): Promise<boolean> => true);",
            "`findIndex` cannot carry a counted callback result (§171)",
        ),
        (
            "xs.sort(async (a: i32, b: i32): Promise<i32> => a - b);",
            "`sort` cannot carry a counted callback result (§171)",
        ),
    ] {
        let errors = check(line).expect_err(line);
        assert!(
            errors
                .iter()
                .any(|error| error.code == RuleCode::S014 && error.message == message),
            "{line}: {errors:?}"
        );
    }
}

/// A callback method other than `map` with a handle result keeps the
/// diagnostic of its place (§247): the place drops the handle.
#[test]
fn for_each_with_a_handle_result_stays_rejected() {
    for line in [
        "xs.forEach(async (x: i32): Promise<void> => {});",
        "fx.forEach(async (x: i32): Promise<void> => {});",
    ] {
        let errors = check(line).expect_err(line);
        assert!(
            errors.iter().any(|error| error.code == RuleCode::S013),
            "{line}: {errors:?}"
        );
    }
}
