//! Hot-reload demo (`specs/blocks/compiler.md` §8.2): the three cases
//! the contract requires — an accepted body edit whose new behaviour
//! is observed in output, a rejected layout edit, and a stale-coroutine
//! trap — plus the standing check that reload-mode lowering reproduces
//! the committed goldens.
//!
//! Most programs are written inline because each exists as two source
//! revisions. The stale-coroutine trap is the exception: its first
//! revision and JIT stdout live in `corpus/trap`, while this test derives
//! the body-only replacement that makes the saved coroutine stale.

// This target uses only part of the shared corpus helpers.
#[allow(dead_code)]
mod corpus;
#[path = "support/native_fixture.rs"]
mod native_fixture;
#[path = "support/pool.rs"]
mod pool;
// This target uses only part of the shared trap helpers.
#[allow(dead_code)]
#[path = "support/trap_corpus.rs"]
mod trap_corpus;

use corpus::interop;
#[allow(dead_code)]
#[path = "support/files.rs"]
mod file_fixture;

use corpus::check_program;
use subscript_codegen::{run_jit, EntryArg, ReloadError, ReloadSession, RunError};
use subscript_compiler::SourceFile;
use subscript_runtime::TrapKind;

fn files(text: &str) -> Vec<SourceFile> {
    vec![SourceFile::new("live.ts", text)]
}

fn output(session: &mut ReloadSession) -> String {
    String::from_utf8(session.take_output()).expect("utf-8 output")
}

#[test]
fn module_run_set_change_is_refused() {
    let sources = |include_a: bool, body: &str| {
        let import = if include_a { "import './a';" } else { "" };
        let mut files = vec![SourceFile::entry(
            "main.ts",
            format!("{import} export function main(): void {{ print('{body}'); }}"),
        )];
        if include_a {
            files.push(SourceFile::new("a.ts", ""));
        }
        files
    };
    let mut session = ReloadSession::new(&sources(true, "before")).expect("session");
    session
        .reload(&sources(true, "control"))
        .expect("control swap");
    session.call_main().expect("control call");
    assert_eq!(output(&mut session), "control\n");
    let error = session
        .reload(&sources(false, "refused"))
        .expect_err("run-set change");
    assert_eq!(
        error.to_string(),
        r#"reload refused: declaration `module run order/set ["main.ts"] (was module run order/set ["a.ts", "main.ts"])` changed; only function bodies can be hot-swapped"#
    );
}

#[test]
fn empty_module_run_order_change_is_refused() {
    let sources = |imports: &str| {
        vec![
            SourceFile::entry(
                "main.ts",
                format!("{imports} export function main(): void {{ print('control'); }}"),
            ),
            SourceFile::new("a.ts", ""),
            SourceFile::new("b.ts", ""),
        ]
    };
    let before = sources("import './a'; import './b';");
    let after = sources("import './b'; import './a';");
    let before_hir = check_program(&before).expect("initial order");
    let after_hir = check_program(&after).expect("changed order");
    assert_eq!(
        before_hir.initializer_segments,
        after_hir.initializer_segments
    );
    assert_eq!(before_hir.initializer_modules, ["a.ts", "b.ts", "main.ts"]);
    assert_eq!(after_hir.initializer_modules, ["b.ts", "a.ts", "main.ts"]);
    assert_eq!(
        before_hir.initializer_segments.len(),
        before_hir.initializer_modules.len()
    );
    let mut session = ReloadSession::new(&before).expect("session");
    session.reload(&before).expect("unchanged order control");
    let error = session
        .reload(&after)
        .expect_err("a changed empty-module run order must be refused");
    assert_eq!(
        error.to_string(),
        r#"reload refused: declaration `module run order/set ["b.ts", "a.ts", "main.ts"] (was module run order/set ["a.ts", "b.ts", "main.ts"])` changed; only function bodies can be hot-swapped"#
    );
}

fn global_mutability_reload_is_refused(before_binding: &str, after_binding: &str) {
    let before = format!(
        "class A {{ x:i32=1; }} function mk():A|null{{return new A();}} \
         {before_binding} G:A|null=mk(); \
         export function main():void{{if(G!==null){{print(`${{G.x}}`);}}}}"
    );
    let mut session = ReloadSession::new(&files(&before)).expect("session");
    session
        .reload(&files(&before))
        .expect("unchanged declaration control");
    session.call_main().expect("control call");
    assert_eq!(output(&mut session), "1\n");

    let after = before.replace(
        &format!("{before_binding} G:"),
        &format!("{after_binding} G:"),
    );
    assert!(matches!(
        session.reload(&files(&after)),
        Err(ReloadError::DeclarationChanged { declaration }) if declaration == "variable G"
    ));
    session.call_main().expect("old code remains callable");
    assert_eq!(output(&mut session), "1\n");
}

#[test]
fn let_to_const_global_reload_is_refused() {
    global_mutability_reload_is_refused("let", "const");
}

#[test]
fn const_to_let_global_reload_is_refused() {
    global_mutability_reload_is_refused("const", "let");
}

/// Cost: 0.09 seconds for two JIT sessions and four reload attempts; no C compiler.
#[test]
fn static_field_mutability_reload_is_refused_in_both_directions() {
    let start = std::time::Instant::now();
    for (before, after) in [("readonly ", ""), ("", "readonly ")] {
        let source = |modifier| {
            format!(
                "class A {{ x: i32 = 1; }} function mk(): A | null {{ return new A(); }} \
             class K {{ static {modifier}R: A | null = mk(); }} \
             export function main(): void {{ if (K.R !== null) {{ print(`${{K.R.x}}`); }} }}"
            )
        };
        let mut session = ReloadSession::new(&files(&source(before))).expect("session");
        session
            .reload(&files(&source(before)))
            .expect("unchanged control");
        assert!(matches!(
            session.reload(&files(&source(after))),
            Err(ReloadError::DeclarationChanged { declaration }) if declaration == "variable K.R"
        ));
        session.call_main().expect("old code remains callable");
        assert_eq!(output(&mut session), "1\n");
    }
    eprintln!("static field mutability reload: {:?}", start.elapsed());
}

// ----- entry-less sessions (§53) -----

const ENTRYLESS_V1: &str = "\
let initialized: i32 = 41;
export function frame(): void {
  print(`frame v1: ${initialized}`);
}
export function shutdown(): void {
  print(\"shutdown v1\");
}
";

const ENTRYLESS_V2: &str = "\
let initialized: i32 = 41;
export function frame(): void {
  print(`frame v2: ${initialized + 1}`);
}
export function shutdown(): void {
  print(\"shutdown v1\");
}
";

#[test]
fn entryless_session_calls_named_exports_after_initialization() {
    let mut session = ReloadSession::new(&files(ENTRYLESS_V1)).expect("entry-less session");
    session.call_export("frame").expect("frame call");
    session.call_export("shutdown").expect("shutdown call");
    assert_eq!(session.take_output(), b"frame v1: 41\nshutdown v1\n");

    let (_, trap) = ReloadSession::new_capturing_initializer_trap(&files(ENTRYLESS_V1))
        .expect("entry-less trap-capturing session");
    assert!(trap.is_none());
    let _session = ReloadSession::new_with_native_libraries(&files(ENTRYLESS_V1), &[])
        .expect("entry-less session with native libraries");
}

const PARAMETER_ENTRY: &str = "\
let calls: i32 = 0;
export function take(value: i32): void {
  calls += value;
}
export function report(): void {
  print(`calls=${calls}`);
}
";

#[test]
fn call_export_with_rejects_wrong_arity_before_script_runs() {
    let mut session = ReloadSession::new(&files(PARAMETER_ENTRY)).expect("session");
    assert!(matches!(
        session.call_export_with("take", &[]),
        Err(RunError::Internal(_))
    ));
    session.call_export("report").expect("report call");
    assert_eq!(output(&mut session), "calls=0\n");
}

#[test]
fn call_export_with_rejects_wrong_kind_before_script_runs() {
    let mut session = ReloadSession::new(&files(PARAMETER_ENTRY)).expect("session");
    assert!(matches!(
        session.call_export_with("take", &[EntryArg::U32(7)]),
        Err(RunError::Internal(_))
    ));
    session.call_export("report").expect("report call");
    assert_eq!(output(&mut session), "calls=0\n");
}

#[test]
fn call_export_keeps_zero_argument_behavior() {
    let mut session = ReloadSession::new(&files(ENTRYLESS_V1)).expect("session");
    session.call_export("frame").expect("frame call");
    assert_eq!(output(&mut session), "frame v1: 41\n");
}

#[test]
fn wire_entry_rejects_unknown_value_before_the_body_runs() {
    let source = "type WireMode = CEnum<{ \"m0\": 16; \"m1\": 23; \"m2\": -7 }>;\n\
                  let entered: boolean = false;\n\
                  export function configure(mode: WireMode): void {\n\
                  \x20 entered = true;\n\
                  \x20 print(`${mode}`);\n\
                  }\n\
                  export function report(): void { print(`${entered}`); }\n";
    let mut session = ReloadSession::new(&files(source)).expect("wire-entry session");
    match session.call_export_with("configure", &[EntryArg::I32(12345)]) {
        Err(RunError::Trap(report)) => {
            assert_eq!(report.rule, TrapKind::WireEnumUnknownValue);
            assert_eq!(
                report.message,
                "unknown wire value 12345 for CEnum alias `WireMode`"
            );
            assert_eq!(report.pos.line, 3);
            assert!(report.stdout.is_empty());
        }
        other => panic!("expected an unknown wire-value trap, got {other:?}"),
    }
    session
        .call_export("report")
        .expect("report call after trap");
    assert_eq!(output(&mut session), "false\n");
}

#[test]
fn missing_main_ends_the_call_but_not_the_entryless_session() {
    let mut session = ReloadSession::new(&files(ENTRYLESS_V1)).expect("entry-less session");
    match session.call_main() {
        Err(RunError::Rejected(diagnostics)) => {
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].code, subscript_compiler::RuleCode::S100);
            assert_eq!(diagnostics[0].pos.file, "live.ts");
            assert_eq!(
                diagnostics[0].message,
                "entry module exports no host entry `main`"
            );
        }
        other => panic!("expected a missing-main error, got {other:?}"),
    }

    session
        .call_export("frame")
        .expect("frame call after missing main");
    assert_eq!(session.take_output(), b"frame v1: 41\n");
}

#[test]
fn entryless_session_observes_an_accepted_body_swap() {
    let mut session = ReloadSession::new(&files(ENTRYLESS_V1)).expect("entry-less session");
    session
        .reload(&files(ENTRYLESS_V2))
        .expect("body edit is accepted");
    session.call_export("frame").expect("updated frame call");
    assert_eq!(session.take_output(), b"frame v2: 42\n");
}

#[test]
fn dev_run_still_requires_main_for_an_entryless_module() {
    match run_jit(&files(ENTRYLESS_V1)) {
        Err(RunError::Rejected(diagnostics)) => {
            assert_eq!(diagnostics.len(), 1);
            assert_eq!(diagnostics[0].code, subscript_compiler::RuleCode::S100);
            assert_eq!(diagnostics[0].pos.file, "live.ts");
            assert!(diagnostics[0]
                .message
                .contains("entry module exports no host entry `main`"));
        }
        other => panic!("expected a missing-main diagnostic, got {other:?}"),
    }
    let with_main = format!("{ENTRYLESS_V1}\nexport function main(): void {{ print('main'); }}");
    assert_eq!(run_jit(&files(&with_main)).unwrap(), b"main\n");
}

// ----- (a) accepted body edit -----

const COUNTER_V1: &str = "\
let counter: i32 = 0;
function step(): i32 {
  counter += 1;
  return counter;
}
export function main(): void {
  print(`${step()}`);
}
";

const COUNTER_V2: &str = "\
let counter: i32 = 0;
function step(): i32 {
  counter += 10;
  return counter;
}
export function main(): void {
  print(`step=${step()}`);
}
";

#[test]
fn accepted_body_edit_changes_behaviour_and_keeps_context_state() {
    let mut s = ReloadSession::new(&files(COUNTER_V1)).expect("session");
    s.call_main().expect("first call");
    s.call_main().expect("second call");
    assert_eq!(output(&mut s), "1\n2\n");

    s.reload(&files(COUNTER_V2)).expect("body edit is accepted");

    // The new bodies run, and `counter` kept the value the pre-swap
    // bodies left in it: 2 + 10 = 12, not 10.
    s.call_main().expect("call after reload");
    assert_eq!(output(&mut s), "step=12\n");
    s.call_main().expect("call after reload");
    assert_eq!(output(&mut s), "step=22\n");
}

const STATIC_COUNTER_V1: &str = "\
@ValueType
class Counter {
  value: i32 = 7;
  static count: i32 = 0;
  static step(): i32 {
    Counter.count += 1;
    return Counter.count;
  }
  static get doubled(): i32 {
    return Counter.count * 2;
  }
  static set doubled(value: i32) {
    Counter.count = value / 2;
  }
}
export function main(): void {
  const counter: Counter = new Counter();
  Counter.doubled = Counter.doubled + 2;
  print(`${Counter.step()}:${counter.value}`);
}
";

const STATIC_COUNTER_V2: &str = "\
@ValueType
class Counter {
  value: i32 = 7;
  static count: i32 = 0;
  static step(): i32 {
    Counter.count += 10;
    return Counter.count;
  }
  static get doubled(): i32 {
    return Counter.count * 2;
  }
  static set doubled(value: i32) {
    Counter.count = value / 2;
  }
}
export function main(): void {
  const counter: Counter = new Counter();
  Counter.doubled = Counter.doubled + 2;
  print(`step=${Counter.step()}:${counter.value}`);
}
";

#[test]
fn accepted_body_edit_keeps_value_type_static_field_state() {
    let mut session = ReloadSession::new(&files(STATIC_COUNTER_V1)).expect("session");
    session.call_main().expect("first call");
    session.call_main().expect("second call");
    assert_eq!(output(&mut session), "2:7\n4:7\n");

    session
        .reload(&files(STATIC_COUNTER_V2))
        .expect("body edit is accepted");
    session.call_main().expect("call after reload");
    assert_eq!(output(&mut session), "step=15:7\n");
}

#[test]
fn accepted_body_edit_keeps_live_allocations() {
    const V1: &str = "\
class Box {
  value: i32;
  constructor(value: i32) {
    this.value = value;
  }
}
let held: Box | null = null;
export function main(): void {
  if (held === null) {
    held = new Box(41);
  }
  if (held !== null) {
    print(`${held.value}`);
  }
}
";
    const V2: &str = "\
class Box {
  value: i32;
  constructor(value: i32) {
    this.value = value;
  }
}
let held: Box | null = null;
export function main(): void {
  if (held === null) {
    held = new Box(41);
  }
  if (held !== null) {
    held.value += 1;
    print(`bumped ${held.value}`);
  }
}
";
    let mut s = ReloadSession::new(&files(V1)).expect("session");
    s.call_main().expect("first call");
    assert_eq!(output(&mut s), "41\n");
    s.reload(&files(V2)).expect("body edit is accepted");
    // The same allocation is still reachable through the global and
    // still live: the post-swap body mutates it in place.
    s.call_main().expect("call after reload");
    assert_eq!(output(&mut s), "bumped 42\n");
}

// ----- (b) rejected layout edit -----

const SHAPE_V1: &str = "\
@ValueType
class Point {
  x: i32;
  y: i32;
  constructor(x: i32, y: i32) {
    this.x = x;
    this.y = y;
  }
}
let origin: Point = new Point(3, 4);
export function main(): void {
  print(`${origin.x},${origin.y}`);
}
";

/// Same program with one field added to `Point` — a layout change, so
/// the swap must be refused.
const SHAPE_V2: &str = "\
@ValueType
class Point {
  x: i32;
  y: i32;
  z: i32;
  constructor(x: i32, y: i32) {
    this.x = x;
    this.y = y;
    this.z = 0;
  }
}
let origin: Point = new Point(3, 4);
export function main(): void {
  print(`${origin.x},${origin.y},${origin.z}`);
}
";

#[test]
fn rejected_layout_edit_names_the_declaration_and_leaves_the_program_running() {
    let mut s = ReloadSession::new(&files(SHAPE_V1)).expect("session");
    s.call_main().expect("first call");
    assert_eq!(output(&mut s), "3,4\n");

    match s.reload(&files(SHAPE_V2)) {
        Err(ReloadError::DeclarationChanged { declaration }) => {
            assert_eq!(declaration, "class Point");
        }
        other => panic!("expected a refused swap, got {other:?}"),
    }

    // The refused reload changed nothing: same bodies, same Context.
    s.call_main().expect("call after the refused reload");
    assert_eq!(output(&mut s), "3,4\n");
    // And a well-formed body edit is still accepted afterwards.
    let edited = SHAPE_V1.replace("${origin.x},${origin.y}", "(${origin.x};${origin.y})");
    s.reload(&files(&edited)).expect("body edit is accepted");
    s.call_main().expect("call after the accepted reload");
    assert_eq!(output(&mut s), "(3;4)\n");
}

#[test]
fn rejected_signature_edit_names_the_function() {
    const V1: &str = "\
function scale(v: i32): i32 {
  return v * 2;
}
export function main(): void {
  print(`${scale(4)}`);
}
";
    const V2: &str = "\
function scale(v: i64): i64 {
  return v * 2;
}
export function main(): void {
  print(`${scale(4)}`);
}
";
    let mut s = ReloadSession::new(&files(V1)).expect("session");
    s.call_main().expect("first call");
    assert_eq!(output(&mut s), "8\n");
    match s.reload(&files(V2)) {
        Err(ReloadError::DeclarationChanged { declaration }) => {
            assert_eq!(declaration, "function scale");
        }
        other => panic!("expected a refused swap, got {other:?}"),
    }
    s.call_main().expect("call after the refused reload");
    assert_eq!(output(&mut s), "8\n");
}

// ----- (c) stale coroutine -----

#[test]
fn coroutine_suspended_across_a_swap_traps_on_resume() {
    let trap = trap_corpus::corpus_trap();
    let id = "t24-stale-coroutine-reload";
    let v1 = trap_corpus::trap_sources(&trap, id);
    let expected = trap_corpus::trap_expected(&trap, id);
    let v2 = vec![SourceFile::new(
        format!("{id}.ts"),
        v1[0].source.replace("yield i;", "yield i * 2;"),
    )];
    let mut s = ReloadSession::new(&v1).expect("session");
    s.call_main().expect("first resume");
    s.call_main().expect("second resume");
    assert_eq!(s.take_output(), expected);

    s.reload(&v2).expect("body edit is accepted");

    // `live` was created before the swap and is suspended inside a
    // body that no longer exists; resuming it traps at the `.next()`
    // position in the corpus source.
    match s.call_main() {
        Err(RunError::Trap(t)) => {
            assert_eq!(t.rule, TrapKind::StaleCoroutine);
            assert_eq!(t.message, "stale coroutine after reload");
            assert_eq!(t.pos.file, format!("{id}.ts"));
            assert_eq!(t.pos.line, 19);
        }
        other => panic!("expected a stale-coroutine trap, got {other:?}"),
    }
    // Nothing was produced by the trapped call.
    assert_eq!(output(&mut s), "");
}

#[test]
fn a_coroutine_created_after_the_swap_runs_the_new_body() {
    // Same program, but the generator is created by the entry rather
    // than at module scope, so each call gets a fresh frame.
    const V1: &str = "\
function* counting() {
  let i: i32 = 0;
  while (i < 10) {
    yield i;
    i += 1;
  }
}
export function main(): void {
  const g = counting();
  const s = g.next();
  print(`${s.value}`);
}
";
    let v2 = V1.replace("yield i;", "yield i + 100;");
    let mut s = ReloadSession::new(&files(V1)).expect("session");
    s.call_main().expect("first call");
    assert_eq!(output(&mut s), "0\n");
    s.reload(&files(&v2)).expect("body edit is accepted");
    s.call_main().expect("call after reload");
    assert_eq!(output(&mut s), "100\n");
}

// ----- a trap ends the call, not the session (§8.2) -----

/// Two independent exports over one Context: `resume` drives a
/// module-level coroutine, `report` touches only a counter. The
/// coroutine goes stale on the first swap; `report` must keep working.
const SESSION_V1: &str = "\
function* counting() {
  let i: i32 = 0;
  while (i < 100) {
    yield i;
    i += 1;
  }
}
let live: Generator<i32> = counting();
let ticks: i32 = 0;
export function resume(): void {
  const s = live.next();
  print(`tick ${s.value}`);
}
export function report(): void {
  ticks += 1;
  print(`ticks=${ticks}`);
}
export function main(): void {
  report();
}
";

#[test]
fn an_unrelated_export_still_runs_after_a_stale_coroutine_trap() {
    let mut s = ReloadSession::new(&files(SESSION_V1)).expect("session");
    s.call_export("resume").expect("first resume");
    assert_eq!(output(&mut s), "tick 0\n");

    let v2 = SESSION_V1.replace("yield i;", "yield i + 1000;");
    s.reload(&files(&v2)).expect("body edit is accepted");
    assert!(matches!(s.call_export("resume"), Err(RunError::Trap(_))));

    // The trap ended that call, not the session: an unrelated export
    // runs normally and sees the Context state the trap left alone.
    s.call_export("report").expect("report after the trap");
    assert_eq!(output(&mut s), "ticks=1\n");
    s.call_export("report").expect("report again");
    assert_eq!(output(&mut s), "ticks=2\n");
}

#[test]
fn an_accepted_reload_after_a_trap_takes_effect_on_the_next_call() {
    let mut s = ReloadSession::new(&files(SESSION_V1)).expect("session");
    s.call_export("resume").expect("first resume");
    assert_eq!(output(&mut s), "tick 0\n");

    let v2 = SESSION_V1.replace("yield i;", "yield i + 1000;");
    s.reload(&files(&v2)).expect("first swap is accepted");
    assert!(matches!(s.call_export("resume"), Err(RunError::Trap(_))));

    // A swap after a trap is applied normally, and its bodies run.
    let v3 = v2.replace("ticks=${ticks}", "count=${ticks}");
    s.reload(&files(&v3))
        .expect("swap after a trap is accepted");
    s.call_export("report").expect("call after the second swap");
    assert_eq!(output(&mut s), "count=1\n");
}

#[test]
fn a_stale_coroutine_stays_stale_after_the_trap_is_cleared() {
    let mut s = ReloadSession::new(&files(SESSION_V1)).expect("session");
    s.call_export("resume").expect("first resume");
    assert_eq!(output(&mut s), "tick 0\n");

    let v2 = SESSION_V1.replace("yield i;", "yield i + 1000;");
    s.reload(&files(&v2)).expect("body edit is accepted");

    // Clearing is reporting-only: staleness is carried by the frame's
    // epoch, so every later resume traps again, with the same report.
    for attempt in 0..3 {
        match s.call_export("resume") {
            Err(RunError::Trap(t)) => {
                assert_eq!(t.rule, TrapKind::StaleCoroutine, "attempt {attempt}");
                assert_eq!(t.message, "stale coroutine after reload");
            }
            other => panic!("attempt {attempt}: expected a trap, got {other:?}"),
        }
        assert_eq!(output(&mut s), "", "attempt {attempt}: produced output");
        // An interleaved good call must not clear the staleness either.
        s.call_export("report").expect("report between attempts");
        let _ = s.take_output();
    }
}

#[test]
fn an_ordinary_trap_does_not_brick_the_session() {
    const V1: &str = "\
let hits: i32 = 0;
export function fault(): void {
  const xs: i32[] = [1, 2];
  print(`${xs[7]}`);
}
export function ok(): void {
  hits += 1;
  print(`hits=${hits}`);
}
export function main(): void {
  ok();
}
";
    let mut s = ReloadSession::new(&files(V1)).expect("session");
    s.call_export("ok").expect("first good call");
    assert_eq!(output(&mut s), "hits=1\n");

    match s.call_export("fault") {
        Err(RunError::Trap(t)) => assert_eq!(t.rule, TrapKind::IndexOutOfBounds),
        other => panic!("expected an out-of-bounds trap, got {other:?}"),
    }
    assert_eq!(output(&mut s), "");

    // Same Context, same globals: the counter kept its value.
    s.call_export("ok").expect("good call after the trap");
    assert_eq!(output(&mut s), "hits=2\n");
    // And the faulting entry still faults, deterministically.
    assert!(matches!(s.call_export("fault"), Err(RunError::Trap(_))));
    s.call_export("ok")
        .expect("good call after the second trap");
    assert_eq!(output(&mut s), "hits=3\n");
}

// ----- reload-mode lowering is the same language -----

/// One golden entry of the reload sweep, with its position in corpus order.
struct ReloadEntry {
    index: usize,
    id: String,
    golden: Vec<u8>,
    sources: Vec<SourceFile>,
}

/// Runs one entry in reload mode and compares the output with the golden.
/// The caller asserts.
fn run_reload_entry(entry: &ReloadEntry) -> Vec<String> {
    let id = &entry.id;
    let sources = &entry.sources;
    let mut failures = Vec::new();
    let uses_fixture = sources
        .iter()
        .any(|source| corpus::references_interop(&source.source));
    let fixture = native_fixture::fixture();
    let libraries = if uses_fixture {
        vec![fixture
            .as_ref()
            .expect("the sweep excludes unavailable fixture entries")
            .library()]
    } else {
        Vec::new()
    };
    // Only an entry that enables a module gets a scratch provider directory.
    let mut files_fixture = None;
    let mut config = if corpus::check_options(sources).enabled_modules.is_empty() {
        subscript_codegen::RunConfig::default()
    } else {
        files_fixture.insert(file_fixture::Fixture::new()).config()
    };
    config.native_libraries = &libraries;
    let mut session = match ReloadSession::new_configured(sources, config) {
        Ok(s) => s,
        Err(e) => {
            failures.push(format!("{id}: session failed: {e}"));
            return failures;
        }
    };
    let module = match check_program(sources) {
        Ok(module) => module,
        Err(diagnostics) => {
            failures.push(format!("{id}: checker failed: {diagnostics:?}"));
            return failures;
        }
    };
    let host_owned_state = matches!(
        id.as_str(),
        "a128-host-owned-state" | "a137-handle-entry-param"
    );
    if host_owned_state {
        fixture
            .as_ref()
            .expect("host state needs the fixture")
            .host_owned_state_pre_entry();
    }
    let parameter_entry = if id.as_str() == "a137-handle-entry-param" {
        let state = fixture
            .as_ref()
            .expect("host state needs the fixture")
            .host_owned_state_borrow_and_advance();
        session.call_export_with("adopt", &[EntryArg::Handle(state), EntryArg::I32(7)])
    } else if id.as_str() == "a140-wire-entry-param" {
        session.call_export_with("configure", &[EntryArg::I32(23), EntryArg::I32(5)])
    } else {
        Ok(())
    };
    let run = parameter_entry
        .and_then(|()| session.call_main())
        .and_then(|()| {
            let lir = subscript_codegen::lir::lower_module(&module)
                .map_err(|error| RunError::Internal(error.to_string()))?;
            for target in &lir.async_roots {
                let entry = lir
                    .host_entries
                    .iter()
                    .find(|entry| entry.target == *target)
                    .expect("each async root has a checked host entry");
                session.call_export(&entry.name)?;
            }
            // compiler.md §349 rule 11: this loop owns the run, so it waits
            // on a Worker receive when no task is pending.
            loop {
                while session.async_pending() != 0 {
                    session.async_step()?;
                }
                if !session.async_wait() {
                    break;
                }
            }
            Ok(())
        });
    if host_owned_state {
        fixture
            .as_ref()
            .expect("host state needs the fixture")
            .host_owned_state_post_run();
    }
    match run {
        Ok(()) => {
            let bytes = session.take_output();
            if bytes != entry.golden {
                failures.push(format!(
                    "{id}: reload-mode output {:?} != golden {:?}",
                    String::from_utf8_lossy(&bytes),
                    String::from_utf8_lossy(&entry.golden)
                ));
            }
        }
        Err(e) => failures.push(format!("{id}: run failed: {e}")),
    }
    failures
}

#[test]
fn reload_mode_reproduces_every_committed_golden() {
    let accept = corpus::corpus_accept();
    let ids = corpus::golden_ids(&accept);
    assert!(
        ids.len() >= 24,
        "expected at least the 24 committed goldens, found {}",
        ids.len()
    );
    // An entry that drives the interop fixture's process-global C state
    // (`codegen/tests/support/native_fixture.rs`) runs on this thread after
    // the pool. Every other entry goes to the pool.
    let mut pooled = Vec::new();
    let mut hooked = Vec::new();
    for (index, id) in ids.iter().enumerate() {
        let sources = corpus::entry_sources(&accept, id);
        // On windows-msvc the interop fixture is excluded, so interop entries
        // are not run there; every other golden still is.
        if native_fixture::fixture().is_none()
            && sources
                .iter()
                .any(|source| corpus::references_interop(&source.source))
        {
            continue;
        }
        let entry = ReloadEntry {
            index,
            id: id.clone(),
            golden: corpus::golden_bytes(&accept, id),
            sources,
        };
        let host_owned_state = matches!(
            id.as_str(),
            "a128-host-owned-state" | "a137-handle-entry-param"
        );
        if host_owned_state {
            hooked.push(entry);
        } else {
            pooled.push(entry);
        }
    }

    let mut indexed: Vec<(usize, Vec<String>)> = pool::map_in_order(&pooled, run_reload_entry)
        .into_iter()
        .zip(pooled.iter().map(|entry| entry.index))
        .map(|(entry_failures, index)| (index, entry_failures))
        .collect();
    indexed.extend(
        hooked
            .iter()
            .map(|entry| (entry.index, run_reload_entry(entry))),
    );
    indexed.sort_by_key(|(index, _)| *index);
    let failures = indexed
        .into_iter()
        .flat_map(|(_, entry_failures)| entry_failures)
        .collect::<Vec<_>>();
    assert!(
        failures.is_empty(),
        "{} reload-mode failure(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

// ----- §111 rule 13: a registration open across a reload -----

/// The registering half and the firing half of the reload case, with the
/// callback body the only difference between the two generations.
fn registration_reload_source(generation: &str) -> String {
    format!(
        "\
class Ping {{
  device: SubDevice;
  constructor(device: SubDevice) {{
    this.device = device;
  }}
}}

let ping: Ping | null = null;

export function start(): void {{
  const device: SubDevice = subDeviceCreate(null);
  const state: Ping = new Ping(device);
  ping = state;
  const info: SubRequestInfo = new SubRequestInfo(
    (message, userdata1, userdata2) => {{
      print(`{generation} ${{message.length}}`);
    }},
    state,
    null,
  );
  subRequestStart(device, 3, 0, info);
}}

export function fire(): void {{
  const current = ping;
  if (current !== null) {{
    subRequestPump(current.device);
    print(`released ${{subRequestReleaseCount(current.device)}}`);
  }}
}}
"
    )
}

/// The mirror plus one live source, for a session that calls the fixture.
fn interop_files(text: &str) -> Vec<SourceFile> {
    let mut files = interop::mirrors_for(text, SourceFile::ambient);
    files.push(SourceFile::new("live.ts", text));
    files
}

/// §111 rule 13: a registration that is open across a hot reload calls
/// the code it was created with.
///
/// Cost: one reload session with the native fixture, two generations,
/// four entry calls. Measured at 0.05 s on this host in the debug
/// profile, which is the session build cost, not the fire.
#[test]
fn a_registration_open_across_a_reload_calls_the_code_it_was_created_with() {
    let Some(fixture) = native_fixture::fixture() else {
        println!("a_registration_open_across_a_reload_calls_the_code_it_was_created_with: skipped: interop fixture excluded here (compiler.md §11c)");
        return;
    };
    let libraries = [fixture.library()];
    let mut session = ReloadSession::new_with_native_libraries(
        &interop_files(&registration_reload_source("v1")),
        &libraries,
    )
    .expect("session");

    session.call_export("start").expect("register under v1");
    assert_eq!(output(&mut session), "");

    session
        .reload(&interop_files(&registration_reload_source("v2")))
        .expect("the body edit is accepted");

    // The registration was created by the v1 generation and never fired,
    // so the pump that follows the reload runs v1's code.
    session.call_export("fire").expect("fire after the reload");
    assert_eq!(output(&mut session), "v1 3\nreleased 1\n", "§111 rule 13");

    // The firing control: a registration created after the swap runs the
    // new generation's code, so the assertion above cannot pass on a
    // session that ignored the reload. Each `start` builds its own
    // device, and the release count is that device's own.
    session.call_export("start").expect("register under v2");
    session
        .call_export("fire")
        .expect("fire the second registration");
    assert_eq!(output(&mut session), "v2 3\nreleased 1\n");
}

#[test]
fn a_retained_lambda_cannot_call_a_new_escaping_parameter() {
    let before = r#"
function named(): i32 { return 0; }
class Holder { cb: () => i32 = named; }
const saved: Holder = new Holder();
let marked: boolean = false;
function sink(cb: () => i32): void { print(`${cb()}`); }
let retained: () => void = (): void => { const n: i32 = 7; sink((): i32 => n); };
export function main(): void { retained(); print(`${marked}`); }
"#;
    let after = before
        .replace("print(`${cb()}`);", "saved.cb = cb; marked = true;")
        .replace("const n: i32 = 7; sink((): i32 => n);", "");
    check_program(&files(&after)).expect("replacement source checks on its own");
    let mut session = ReloadSession::new(&files(before)).expect("initial session");
    assert!(
        matches!(session.reload(&files(&after)), Err(ReloadError::DeclarationChanged { declaration }) if declaration == "function sink")
    );
    session
        .call_main()
        .expect("rejected swap preserves old callee");
    assert_eq!(output(&mut session), "7\nfalse\n");

    let compatible = before
        .replace("print(`${cb()}`);", "print(`${cb() + 1}`);")
        .replace("const n: i32 = 7; sink((): i32 => n);", "");
    session
        .reload(&files(&compatible))
        .expect("unchanged escape facts permit the body edit");
    session
        .call_main()
        .expect("retained lambda calls the new compatible callee");
    assert_eq!(output(&mut session), "8\nfalse\n");
}

#[test]
fn lambda_parameter_escape_facts_enter_the_reload_hash() {
    let before = "function named(): i32 { return 0; } let saved: () => i32 = named; let run: (cb: () => i32) => void = (cb: () => i32): void => { cb(); }; export function main(): void {}";
    let after = before.replace("cb();", "saved = cb;");
    let mut session = ReloadSession::new(&files(before)).expect("initial session");
    assert!(matches!(
        session.reload(&files(&after)),
        Err(ReloadError::DeclarationChanged { .. })
    ));
    session
        .reload(&files(&before.replace("cb();", "print(`${cb()}`);")))
        .expect("a compatible lambda body edit reloads");
}

const HELPERS_V1: &str = r#"
function errors(): void { new Error(); new SyntaxError(); new TypeError(); new URIError(); }
export function main(): void { print("original"); }
function later(): i32 { return 17; }
"#;
const HELPERS_V2: &str = r#"
function errors(): void { new Error(); new SyntaxError(); new TypeError(); new URIError(); }
export function main(): void {
    print(JSON.stringify(JSON.parse<i32>("42")));
    print(decodeURI("hello%20world"));
    print(new Error("helper").toString());
    print(`${later()}`);
}
function later(): i32 { return 17; }
"#;

#[test]
fn first_error_family_uses_allow_a_body_swap() {
    let before = "export function main(): void { print(\"original\"); }";
    for (body, expected) in [
        ("print(JSON.stringify(JSON.parse<i32>(\"42\")));", "42\n"),
        ("print(decodeURI(\"hello%20world\"));", "hello world\n"),
        ("print(new Error(\"first\").message);", "first\n"),
        (
            "print(JSON.stringify(JSON.parse<i32>(\"42\"))); print(decodeURI(\"hello%20world\")); print(new Error(\"first\").toString());",
            "42\nhello world\nError: first\n",
        ),
    ] {
        let mut session = ReloadSession::new(&files(before)).expect("session without Error use");
        session.call_main().expect("original body");
        assert_eq!(output(&mut session), "original\n");
        let after = format!("export function main(): void {{ {body} }}");
        session.reload(&files(&after)).expect(body);
        session.call_main().expect("first Error-family use");
        assert_eq!(output(&mut session), expected);
    }
}

#[test]
fn synthesized_helpers_allow_a_body_swap() {
    let mut session = ReloadSession::new(&files(HELPERS_V1)).expect("session");
    session.call_main().expect("original body");
    assert_eq!(output(&mut session), "original\n");
    session
        .reload(&files(HELPERS_V2))
        .expect("helper body edit");
    session.call_main().expect("new helpers");
    assert_eq!(output(&mut session), "42\nhello world\nError: helper\n17\n");
}

#[test]
fn first_error_use_preserves_generic_class_ids_and_live_objects() {
    let before = r#"
class Box<T> { value: T; constructor(value: T) { this.value = value; } }
const saved: Box<i32> = new Box<i32>(17);
export function main(): void {
    const box = new Box<string>("box");
    const read = (): string => box.value;
    print(`${saved.value} ${read()}`);
}
"#;
    let after = before.replace(
        "    const box",
        "    print(new Error(\"first\").toString()); Context.collect();\n    const box",
    );
    let mut session =
        ReloadSession::new(&files(before)).expect("generic classes without Error use");
    session.call_main().expect("original objects");
    assert_eq!(output(&mut session), "17 box\n");
    session.reload(&files(&after)).expect("stable class IDs");
    session.call_main().expect("objects after the swap");
    assert_eq!(output(&mut session), "Error: first\n17 box\n");
}

#[test]
fn synthesized_helpers_do_not_enter_the_declaration_hash() {
    use subscript_codegen::declaration_hash;
    let hash = |text| declaration_hash(&check_program(&files(text)).expect("checked module"));
    assert_eq!(hash(HELPERS_V1), hash(HELPERS_V2));
    assert_ne!(
        hash(HELPERS_V2),
        hash(&HELPERS_V2.replace("later(): i32", "later(unused: i32 = 0): i32"))
    );
}

#[test]
fn retained_lambda_calls_its_generation_helper_after_renumbering() {
    let before = r#"
function seed(): string { return decodeURIComponent("seed%20value"); }
function current(): i32 { return 1; }
let saved: () => void = (): void => { print(decodeURI("old%20%2F")); print(`${current()}`); };
export function main(): void { saved(); }
export function replace(): void {
    saved = (): void => { print(decodeURI("old%20%2F")); print(`${current()}`); };
}
"#;
    let after = before
        .replace(
            "return decodeURIComponent",
            "print(decodeURI(\"added%20helper\")); return decodeURIComponent",
        )
        .replace("return 1;", "return 2;")
        .replace("old%20%2F", "new%20%2F");
    let helper_names = |source: &str| {
        check_program(&files(source))
            .expect("checked module")
            .functions
            .into_iter()
            .filter(|function| function.synthesized_helper)
            .map(|function| function.name)
            .collect::<Vec<_>>()
    };
    assert_ne!(helper_names(before), helper_names(&after));
    let mut session = ReloadSession::new(&files(before)).expect("session");
    session.call_main().expect("old lambda");
    assert_eq!(output(&mut session), "old %2F\n1\n");
    session.reload(&files(&after)).expect("renumbered helpers");
    session
        .call_main()
        .expect("retained lambda and current user slot");
    assert_eq!(output(&mut session), "old %2F\n2\n");
    session.call_export("replace").expect("new lambda");
    session.call_main().expect("replacement lambda");
    assert_eq!(output(&mut session), "new %2F\n2\n");
}

#[test]
fn synthesized_helper_carrier_parameter_is_an_internal_lowering_error() {
    use subscript_codegen::lir::lower_module;
    use subscript_compiler::{hir, Pos, Type};

    let pos = Pos::new("helper.ts", 1, 1);
    let module_with_parameter = |parameter_type| {
        let donor = check_program(&files(&format!(
            "function donor(value: {parameter_type}): void {{}}"
        )))
        .expect("parameter donor");
        let mut module =
            check_program(&files("export function main(): void {}")).expect("empty module");
        module.functions.push(hir::Function::new_synthesized_helper(
            "ordinary_spelling".to_string(),
            donor.functions[0].params.clone(),
            Type::Void,
            Vec::new(),
            pos.clone(),
        ));
        module
    };
    let scalar = module_with_parameter("i32");
    let lir = lower_module(&scalar).expect("scalar helper lowers");
    assert_eq!(
        lir.functions
            .iter()
            .find(|function| function.source_name == "ordinary_spelling")
            .expect("lowered helper")
            .kind,
        subscript_compiler::lir::FunctionKind::SynthesizedHelper
    );
    let carrier = module_with_parameter("() => void");
    let error = lower_module(&carrier).expect_err("carrier helper must fail");
    assert_eq!(error.pos, pos);
    assert_eq!(
        error.message,
        "internal error: synthesized helper has a carrier parameter (compiler.md §119.1 rule 4)"
    );
}

#[test]
fn first_generic_function_instance_accepts_a_body_swap() {
    let before = r#"
function identity<T>(value: T): T { return value; }
export function main(): void { print("original"); }
"#;
    let mut session = ReloadSession::new(&files(before)).expect("unused generic declaration");
    let after = before.replace("print(\"original\");", "print(`${identity<i32>(7)}`);");
    session
        .reload(&files(&after))
        .expect("first instance reloads");
    session.call_main().expect("new instance body");
    assert_eq!(output(&mut session), "7\n");
    session
        .reload(&files(&before.replace("original", "edited")))
        .expect("body edit without a new instance reloads");
    session.call_main().expect("edited body");
    assert_eq!(output(&mut session), "edited\n");
}

// compiler.md §121.2: a retained lambda keeps its handler after a body swap.
#[test]
fn retained_lambda_catches_a_newly_raising_callee() {
    let source = r#"
function f(): void {}
const saved: () => void = (): void => {
    try { f(); } catch (e) { print("caught"); }
};
export function g(): void { saved(); }
"#;
    let mut session = ReloadSession::new(&files(source)).expect("session");
    session.call_export("g").expect("quiet call");
    assert_eq!(output(&mut session), "");
    let changed = source.replace(
        "function f(): void {}",
        "function f(): void { throw new Error(\"x\"); }",
    );
    session.reload(&files(&changed)).expect("body swap");
    session.call_export("g").expect("retained lambda catches x");
    assert_eq!(output(&mut session), "caught\n");
}

// compiler.md §121.2: direct, transitive, and using calls keep their handlers.
#[test]
fn named_calls_catch_a_newly_raising_callee() {
    for (body, quiet, raised) in [
        (
            r#"export function g(): void { try { f(); } catch (e) { print("caught"); } }"#,
            "",
            "caught\n",
        ),
        (
            r#"function h(): void { f(); }
export function g(): void { try { h(); } catch (e) { print("caught"); } }"#,
            "",
            "caught\n",
        ),
        (
            r#"class R { [Symbol.dispose](): void { print("dispose"); } }
export function g(): void { try { using r = new R(); f(); } catch (e) { print("caught"); } }"#,
            "dispose\n",
            "dispose\ncaught\n",
        ),
    ] {
        let source = format!("function f(): void {{}}\n{body}");
        let mut session = ReloadSession::new(&files(&source)).expect("session");
        session.call_export("g").expect("quiet call");
        assert_eq!(output(&mut session), quiet);
        let changed = source.replace(
            "function f(): void {}",
            "function f(): void { throw new Error(\"x\"); }",
        );
        session.reload(&files(&changed)).expect("body swap");
        session.call_export("g").expect("named handler catches x");
        assert_eq!(output(&mut session), raised);
    }
}

// compiler.md §121.1 rule 5: the exception exit disposes before it releases its failed handle.
#[test]
fn reload_exception_exit_disposes_and_releases_scope_handles() {
    let source = r#"
function f(): void {}
class R { [Symbol.dispose](): void { print("dispose"); } }
async function failed(): Promise<i32> { throw new Error("dropped"); }
export async function g(): Promise<void> {
    try {
        const h: Promise<i32> = failed();
        using r = new R();
        f();
        if (true) { return; }
        const value = await h;
    } catch (e) { print("caught"); }
}
"#;
    let changed = source.replace(
        "function f(): void {}",
        "function f(): void { throw new Error(\"x\"); }",
    );
    for reload in [false, true] {
        let mut session = ReloadSession::new(&files(source)).expect("session");
        if reload {
            session.reload(&files(&changed)).expect("body swap");
        }
        let Err(RunError::Trap(trap)) = session.call_export("g") else {
            panic!("the release must report the unobserved handle");
        };
        assert_eq!(trap.rule, TrapKind::UncaughtException);
        assert_eq!(trap.message, "Error: dropped");
        assert_eq!(trap.stdout, b"dispose\n");
        assert_eq!(output(&mut session), "dispose\n");
    }
}

// compiler.md §121.2: a suspended frame stays stale after the callee body changes.
#[test]
fn newly_raising_callee_keeps_suspended_frames_stale() {
    let source = r#"
function f(): void {}
export async function g(): Promise<void> {
    await Context.suspend();
    try { f(); } catch (e) { print("caught"); }
    print("resumed");
}
"#;
    for reload in [false, true] {
        let mut session = ReloadSession::new(&files(source)).expect("session");
        session.call_export("g").expect("suspend");
        assert_eq!(session.async_pending(), 1);
        assert_eq!(output(&mut session), "");
        if reload {
            let changed = source.replace(
                "function f(): void {}",
                "function f(): void { throw new Error(\"x\"); }",
            );
            session.reload(&files(&changed)).expect("body swap");
            let Err(RunError::Trap(trap)) = session.async_step() else {
                panic!("the suspended frame must be stale");
            };
            assert_eq!(trap.rule, TrapKind::StaleCoroutine);
            assert_eq!(trap.message, "stale coroutine after reload");
            assert!(trap.stdout.is_empty());
            assert_eq!(output(&mut session), "");
        } else {
            session.async_step().expect("unchanged frame resumes");
            assert_eq!(output(&mut session), "resumed\n");
        }
    }
}

/// A completed source keeps its identity; its old waiting frame traps on resume.
#[test]
fn host_completion_waiter_across_reload_traps_before_script_effects() {
    let Some(fixture) = native_fixture::fixture() else {
        return;
    };
    let text = r#"
let device: SubDevice = subDeviceCreate(null);
export function setup(): void {
  subRequestStart(device, 0, 1, new SubRequestInfo((message, a, b) => {}, null, null));
}
export async function wait(): Promise<void> {
  print(`${await subCompletionI32(device, 91)}`);
}
export function complete(): void { print(`status ${subCompletionPump(device, 91, 0)}`); }
export function main(): void {}
"#;
    let mut control =
        ReloadSession::new_with_native_libraries(&interop_files(text), &[fixture.library()])
            .expect("control session");
    control.call_export("setup").expect("control setup");
    control.call_export("wait").expect("control waiter");
    control.call_export("complete").expect("control completion");
    control.async_step().expect("control resume");
    assert_eq!(control.take_output(), b"status 0\n91\n");
    drop(control);
    let files = interop_files;
    let mut session = ReloadSession::new_with_native_libraries(&files(text), &[fixture.library()])
        .expect("session");
    session.call_export("setup").expect("adopt Context");
    session.call_export("wait").expect("park waiter");
    session
        .reload(&files(
            &text.replace("print(`${await", "print(`new ${await"),
        ))
        .expect("reload");
    session
        .call_export("complete")
        .expect("complete the surviving source");
    assert_eq!(session.take_output(), b"status 0\n");
    let error = session.async_step().expect_err("the old waiter must trap");
    match error {
        RunError::Trap(trap) => {
            assert_eq!(trap.rule, TrapKind::StaleCoroutine);
            assert_eq!(trap.message, "stale coroutine after reload");
        }
        other => panic!("expected stale frame trap: {other:?}"),
    }
    assert!(session.take_output().is_empty());
}

// Section 294: measured focused test cost: 0.03 s (one JIT session and one rejected check).
#[test]
fn field_absence_reload_is_refused() {
    let before = r#"type CompareFunction = "never" | "less" | "equal";
@Descriptor class SamplerDescriptor { compare?: CompareFunction; }
let saved: SamplerDescriptor = {};
export function main(): void {
    if (saved.compare === undefined) { print("old:absent"); }
    else { print(`old:${saved.compare}`); }
}"#;
    let after = before.replace("compare?: CompareFunction;", "compare?: CompareFunction = \"never\";")
        .replace("if (saved.compare === undefined) { print(\"old:absent\"); }\n    else { print(`old:${saved.compare}`); }", "print(`new:${saved.compare}`);");
    let mut session = ReloadSession::new(&files(before)).expect("session");
    session.call_main().expect("before");
    assert_eq!(output(&mut session), "old:absent\n");
    assert!(matches!(
        session.reload(&files(&after)),
        Err(ReloadError::DeclarationChanged { declaration }) if declaration == "class SamplerDescriptor"
    ));
    session.call_main().expect("old code remains callable");
    assert_eq!(output(&mut session), "old:absent\n");
}

// Section 306: measured focused cost below 0.1 s; mirror checks and one JIT session.
#[test]
fn reload_refuses_changed_class_boundary_header() {
    class_boundary_fact_edit(false);
}

// Section 306: measured focused cost below 0.1 s; mirror checks and one JIT session.
#[test]
fn reload_refuses_changed_class_callback_lifetime() {
    class_boundary_fact_edit(true);
}

fn class_boundary_fact_edit(callback: bool) {
    fn sources(header: &str, lifetime: &str, body: &str) -> Vec<SourceFile> {
        vec![
            SourceFile::ambient("mirror.d.ts", format!(
                "// @subscript-c-header include=\"{header}\"\n{lifetime}\n// @subscript-c-callback typedef=\"Callback\" aggregate=\"StringView\" data=\"data\" len=\"len\"\ntype Callback = (message: string, userdata1: object | null, userdata2: object | null) => void;\ndeclare class V {{ callback: Callback; userdata1: object | null; userdata2: object | null; constructor(callback: Callback, userdata1: object | null, userdata2: object | null); }}"
            )),
            SourceFile::entry("live.ts", format!("export function main(): void {{ print('{body}'); }}")),
        ]
    }
    let before = sources("old.h", "", "old");
    let after = if callback {
        sources(
            "old.h",
            "// @subscript-c-callback-lifetime aggregate=\"V\"",
            "old",
        )
    } else {
        sources("new.h", "", "old")
    };
    let a = subscript_compiler::check_program(&before).expect("old mirror");
    let b = subscript_compiler::check_program(&after).expect("edited mirror");
    let a_hash = subscript_codegen::declaration_hash(&a);
    let b_hash = subscript_codegen::declaration_hash(&b);
    let mut session = ReloadSession::new(&before).expect("session");
    let error = session
        .reload(&after)
        .expect_err("boundary fact edit must be refused");
    assert!(
        matches!(error, ReloadError::DeclarationChanged { declaration } if declaration == "class V")
    );
    assert_ne!(a_hash, b_hash);
    assert_eq!(a_hash.first_difference(&b_hash).as_deref(), Some("class V"));
    session.call_main().unwrap();
    assert_eq!(output(&mut session), "old\n");
    session
        .reload(&sources("old.h", "", "new"))
        .expect("class-preserving body edit");
    session.call_main().unwrap();
    assert_eq!(output(&mut session), "new\n");
}

/// compiler.md §344 rule 1 and §8.2: an array keeps its handle fact for its
/// whole life, so a reload must not keep an array under an element type
/// with another fact. The type of a module global enters the declaration
/// hash, so a change of its element type is refused and the old array
/// stays under its old type. The control is a body edit that the reload
/// accepts with the same global.
#[test]
fn a_global_array_cannot_change_its_element_type_across_a_reload() {
    let source = |ty: &str, init: &str, body: &str| {
        format!(
            "class Box {{ v: i32; constructor(v: i32) {{ this.v = v; }} }}\n\
             let xs: {ty} = [];\n\
             export function main(): void {{ xs.push({init}); print(`{body} ${{xs.length}}`); }}\n"
        )
    };
    let before = source("i32[]", "1", "a");
    let mut session = ReloadSession::new(&files(&before)).expect("session");
    session.call_main().expect("first call");
    assert_eq!(output(&mut session), "a 1\n");
    session
        .reload(&files(&source("i32[]", "2", "b")))
        .expect("a body edit keeps the global");
    session.call_main().expect("call after the body edit");
    assert_eq!(output(&mut session), "b 2\n");
    assert!(matches!(
        session.reload(&files(&source("Box[]", "new Box(3)", "c"))),
        Err(ReloadError::DeclarationChanged { declaration }) if declaration == "variable xs"
    ));
    session.call_main().expect("the program keeps running");
    assert_eq!(output(&mut session), "b 3\n");
}

// compiler.md §439 rule 3: a default changes while module state survives. Cost: 0.07 s.
#[test]
fn stored_operand_default_reload_keeps_module_state() {
    let before = r#"
function operand(): string | null { return null; }
const initial: string = operand() ?? "initial";
let state: string = initial;
function value(v: string = operand() ?? "old"): string { return v; }
export function main(): void { print(`${state}:${value()}`); state = "kept"; }
"#;
    let mut session = ReloadSession::new(&files(before)).expect("session");
    session.call_main().expect("first call");
    assert_eq!(output(&mut session), "initial:old\n");
    session
        .reload(&files(&before.replace("\"old\"", "\"new\"")))
        .expect("default edit");
    session.call_main().expect("next call");
    assert_eq!(output(&mut session), "kept:new\n");
}
