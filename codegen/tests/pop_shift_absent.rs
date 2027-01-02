//! compiler.md §196.1: `pop()` and `shift()` on an empty array give
//! `undefined` for a `T` in the `Map.get` set, and trap for each other
//! `T`. The interpreter and both tiers agree.

use subscript_codegen::{
    interpreter::{interpret, InterpretError},
    lir::lower_module,
    run_c_aot, run_jit, RunError,
};
use subscript_compiler::{check_program, SourceFile};

/// The trap rule of each tier, in the order interpreter, dev JIT, ship C.
/// If `ship` is false, the test does not run the ship tier. Those cases
/// keep the trap of compiler.md §196.1 rule 2, and each tier calls the
/// same trapping runtime entry, so one ship run covers the entry.
fn trap_rules(name: &str, source: &str, ship: bool) -> Vec<String> {
    let files = [SourceFile::new(format!("{name}.ts"), source)];
    let hir = check_program(&files).unwrap_or_else(|d| panic!("{name}: check: {d:?}"));
    let lir = lower_module(&hir).unwrap_or_else(|e| panic!("{name}: lower: {e:?}"));
    let interpreted = match interpret(&lir) {
        Err(InterpretError::Execution { source, .. }) => match *source {
            InterpretError::Trap { kind, .. } => kind,
            other => panic!("{name}: interpreter: {other}"),
        },
        Err(InterpretError::Trap { kind, .. }) => kind,
        other => panic!("{name}: interpreter did not trap: {other:?}"),
    };
    let compiled = |result: Result<Vec<u8>, RunError>, tier: &str| match result {
        Err(RunError::Trap(report)) => report.rule.rule().to_owned(),
        other => panic!("{name}: {tier} did not trap: {other:?}"),
    };
    let mut rules = vec![interpreted, compiled(run_jit(&files), "dev JIT")];
    if ship {
        rules.push(compiled(run_c_aot(&files), "ship C"));
    }
    rules
}

/// A function element and an array element give `undefined` on an empty
/// array; a non-empty array gives its element.
///
/// Cost: one C compile, the only ship-tier run of the absent path for
/// these two element kinds.
#[test]
fn function_and_array_elements_give_undefined_in_three_tiers() {
    let source = r#"
function seven(): i32 { return 7; }
export function main(): void {
  const fs: (() => i32)[] = [seven];
  const f = fs.pop();
  print(`${f === undefined ? -1 : f()} ${fs.pop() === undefined} ${fs.shift() === undefined}`);
  const rows: i32[][] = [[1, 2]];
  const row = rows.shift();
  print(`${row === undefined ? -1 : row.length} ${rows.shift() === undefined} ${rows.pop() === undefined}`);
}
"#;
    let files = [SourceFile::new("absent.ts", source)];
    let hir = check_program(&files).expect("checked fixture");
    let lir = lower_module(&hir).expect("verified fixture");
    let expected = b"7 true true\n2 true true\n";
    assert_eq!(interpret(&lir).expect("interpreter"), expected);
    assert_eq!(run_jit(&files).expect("dev JIT"), expected);
    assert_eq!(run_c_aot(&files).expect("ship C"), expected);
}

/// A value-class element keeps the empty trap.
///
/// Cost: one C compile for `pop`; `shift` runs the interpreter and the dev
/// JIT only.
#[test]
fn value_class_elements_keep_the_empty_trap() {
    for (element, declaration, member, ship) in [
        (
            "Point",
            "@ValueType\nclass Point { x: i32 = 0; }\n",
            "pop",
            true,
        ),
        (
            "Point",
            "@ValueType\nclass Point { x: i32 = 0; }\n",
            "shift",
            false,
        ),
    ] {
        let source = format!(
            "{declaration}export function main(): void {{\n  const xs: {element}[] = [];\n  const r: {element} = xs.{member}();\n}}\n"
        );
        let rules = trap_rules(&format!("{element}-{member}"), &source, ship);
        assert!(
            rules.iter().all(|rule| rule == "empty-pop"),
            "{element}[].{member}(): {rules:?}"
        );
    }
}

/// A discarded `shift()` and `pop()` on a counted reference element
/// release the removed element, as `t87` and `t88` do on an async-handle
/// element.
///
/// Cost: two C compiles, one for each removal.
#[test]
fn discarded_counted_array_removals_release_the_element() {
    let shift = r#"
async function fail(): Promise<void> { throw new Error("lost"); }
async function use(skip: boolean): Promise<void> {
  const jobs: Promise<void>[][] = [[fail()]];
  if (skip) { jobs.shift(); }
  else { await jobs[0][0]; }
}
export async function main(): Promise<void> { await use(true); }
"#;
    let pop = r#"
async function fail(): Promise<void> { throw new Error("lost"); }
function remove(jobs: Promise<void>[][]): Promise<void>[] {
  const job: Promise<void>[] = jobs[0];
  jobs.pop();
  return job;
}
async function use(skip: boolean): Promise<void> {
  const jobs: Promise<void>[][] = [[fail()]];
  const removed: Promise<void>[] = remove(jobs);
  if (!skip) { await removed[0]; }
}
export async function main(): Promise<void> { await use(true); }
"#;
    for (name, source) in [("counted-shift", shift), ("counted-pop", pop)] {
        let rules = trap_rules(name, source, true);
        assert!(
            rules.iter().all(|rule| rule == "uncaught-exception"),
            "{name}: {rules:?}"
        );
    }
}

/// §459.1: generic instances preserve the checker decision across erasure.
/// Cost: one C compile.
#[test]
fn undefined_elements_and_generic_removal_give_absence() {
    let files = [SourceFile::new(
        "undefined-removal.ts",
        r#"
class A { n: i32 = 1; }
function popOf<T>(xs: T[]): T | undefined { return xs.pop(); }
export function main(): void {
    const xs: (A | undefined)[] = [];
    const ss: (string | undefined)[] = [];
    print(`${xs.pop() === undefined} ${xs.shift() === undefined}`);
    print(`${ss.pop() === undefined} ${ss.shift() === undefined}`);
    print(`${popOf<A | undefined>(xs) === undefined}`);
}
"#,
    )];
    let hir = check_program(&files).expect("checked fixture");
    let lir = lower_module(&hir).expect("verified fixture");
    let expected = b"true true\ntrue true\ntrue\n";
    assert_eq!(interpret(&lir).expect("interpreter"), expected);
    assert_eq!(run_jit(&files).expect("dev JIT"), expected);
    assert_eq!(run_c_aot(&files).expect("ship C"), expected);
}

/// §459.1 rule 1a: an absent result and discarded calls on a plain class
/// remain bounded; this does not exercise counted-value ownership.
/// Cost: two JIT runs of 100,000 push/removal pairs.
#[test]
fn discarded_removal_loop_has_bounded_memory() {
    for member in ["pop", "shift"] {
        let source = format!(
            r#"
class A {{ n: i32 = 1; }}
export function main(): void {{
    const xs: (A | undefined)[] = [];
    for (let i: i32 = 0; i < 100000; i++) {{ xs.push(new A()); xs.{member}(); if (i % 128 === 0) {{ Context.collect(); }} }}
    print(`${{xs.length}}`);
}}
"#
        );
        let files = [SourceFile::new("discarded-removal.ts", source)];
        let (output, accounting) = subscript_codegen::run_jit_with_memory_accounting(&files, false)
            .expect("bounded discarded removal");
        assert_eq!(output, b"0\n");
        assert!(
            accounting.reserved_bytes < 32768,
            "{member}: {accounting:?}"
        );
        eprintln!("{member}: {accounting:?}");
    }
}

/// §459.1: null spelling retains the trap in every tier.
/// Cost: four C compiles.
#[test]
fn null_spelling_removals_trap_in_three_tiers() {
    for element in ["A", "string"] {
        for member in ["pop", "shift"] {
            let source = format!("class A {{ n: i32 = 1; }} export function main(): void {{ const xs: ({element} | null)[] = []; xs.{member}(); }}");
            assert!(trap_rules("null-removal", &source, true)
                .iter()
                .all(|r| r == "empty-pop"));
        }
    }
}

/// §459.1: the same generic body preserves both spellings in either order.
/// Cost: two C compiles.
#[test]
fn generic_removal_preserves_both_spellings_in_both_orders() {
    for null_first in [false, true] {
        let null = "const ns: (A | null)[] = [new A()]; popOf<A | null>(ns); popOf<A | null>(ns);";
        let undefined = "const us: (A | undefined)[] = []; popOf<A | undefined>(us);";
        let calls = if null_first {
            format!("{null} {undefined}")
        } else {
            format!("{undefined} {null}")
        };
        let source = format!("class A {{ n: i32 = 1; }} function popOf<T>(xs: T[]): void {{ print(`${{xs.pop() == undefined}}`); }} export function main(): void {{ {calls} }}");
        assert!(trap_rules("generic-spellings", &source, true)
            .iter()
            .all(|r| r == "empty-pop"));
    }
}

/// §459.1 rule 1a: nullable value boxes drain to absence.
/// Cost: one C compile and two bounded JIT accounting runs.
#[test]
fn nullable_value_boxes_drain_and_discard() {
    let source = "@ValueType class V { constructor(public n: i32) {} } export function main(): void { const q: (V | undefined)[] = [new V(1), new V(2)]; let sum: i32 = 0; let x: V | undefined = undefined; while ((x = q.shift()) !== undefined) { sum += x.n; } print(`${sum}`); }";
    let files = [SourceFile::new("boxes.ts", source)];
    let lir = lower_module(&check_program(&files).expect("checked")).expect("lowered");
    assert_eq!(interpret(&lir).expect("interpret"), b"3\n");
    assert_eq!(run_jit(&files).expect("dev"), b"3\n");
    assert_eq!(run_c_aot(&files).expect("ship"), b"3\n");
    for member in ["pop", "shift"] {
        let source = format!("@ValueType class V {{ constructor(public n: i32) {{}} }} export function main(): void {{ const q: (V | undefined)[] = []; for (let i: i32 = 0; i < 100000; i++) {{ q.push(new V(i)); q.{member}(); if (i % 128 === 0) Context.collect(); }} print(`${{q.length}}`); }}");
        let (out, accounting) = subscript_codegen::run_jit_with_memory_accounting(
            &[SourceFile::new("box-discard.ts", source)],
            false,
        )
        .expect("bounded boxes");
        assert_eq!(out, b"0\n");
        eprintln!("box {member}: {accounting:?}");
        assert!(accounting.reserved_bytes < 32768, "{accounting:?}");
    }
}
