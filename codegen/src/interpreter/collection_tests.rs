//! Collection controls use one JIT session and one C build per program.

use super::reference_holder_tests::measured;
use super::*;
use subscript_compiler::{check_program, SourceFile};

#[test]
fn collection_releases_each_reference_holder_shape_and_its_empty_control() {
    for stored in [false, true] {
        let source = format!(
            r#"
class Box<T>{{v:T;constructor(v:T){{this.v=v;}}}}
class Direct{{v:Promise<void>;constructor(v:Promise<void>){{this.v=v;}}}}
class Outer{{v:Direct;constructor(v:Direct){{this.v=v;}}}}
@Descriptor class Required{{v!:Promise<void>;}}
@Descriptor class Default{{v?:Promise<void>[]=[];}}
async function work():Promise<void>{{return;}}
let transfer:Promise<void>[]=[];
function consume(h:Promise<void>):void{{transfer.push(h);}}
function* gen(a:Promise<void>[]):Generator<Promise<void>[]>{{consume(a[0]);transfer.pop();yield a;}}
function* empty():Generator<Promise<void>[]>{{yield [];}}
class ResultBox{{v=empty().next();}}
function generic<T>(v:T):void{{const box=new Box<T>(v);const map=new Map<i32,T>();map.set(1,v);}}
async function use():Promise<void>{{
 const h=work();await h;
 if({stored}){{
  generic(h);generic([h]);generic([[h]]);
  const fixed:FixedArray<Promise<void>,1>=[h];generic(fixed);
  const it=gen([h]);const result=it.next();it.next();generic(result);
  const yielded=new ResultBox();yielded.v=result;
  const direct=new Direct(h);
  const required:Required={{v:h}};const defaulted:Default={{v:[h]}};
  const array:Direct[]=[new Direct(h)];array.pop();
  const values=new Map<i32,Direct>();values.set(1,new Direct(h));values.clear();Context.free(values);
  const keys=new Map<Direct,i32>();keys.set(new Direct(h),1);keys.clear();Context.free(keys);
  const set=new Set<Direct>();set.add(new Direct(h));set.clear();Context.free(set);
  const outer=new Outer(new Direct(h));Context.free(outer);
 }}
}}
export async function main():Promise<void>{{await use();Context.collect();Context.collect();}}
"#
        );
        let (output, interpreter, jit, c) =
            measured(&format!("s172-collection-shapes-{stored}"), &source);
        assert!(output.is_empty());
        assert_eq!((interpreter, jit, c), (0, 0, 0));
    }
}

#[test]
fn collection_preserves_unfinished_work_after_its_last_reference_holder_ends() {
    for free in [false, true] {
        let release = if free {
            "Context.free(box);Context.free(map);"
        } else {
            ""
        };
        let source = format!(
            r#"
class Box{{v:Promise<void>;constructor(v:Promise<void>){{this.v=v;}}}}
async function work():Promise<void>{{await Context.suspend();await Context.suspend();print("finished");}}
async function use():Promise<void>{{const h=work();if(false){{await h;}}const box=new Box(h);const map=new Map<i32,Promise<void>>();map.set(1,h);{release}}}
export async function main():Promise<void>{{await use();Context.collect();}}
"#
        );
        let (output, interpreter, jit, c) = measured(&format!("s172-unfinished-{free}"), &source);
        assert_eq!(output, b"finished\n");
        assert_eq!((interpreter, jit, c), (0, 0, 0));
    }
}

#[test]
fn interpreter_script_allocations_use_frame_roots_and_match_native_live_counts() {
    for count in [0, 1_000, 10_000] {
        let source = format!("class Cell{{v:i32;constructor(v:i32){{this.v=v;}}}}export function main():void{{for(let i:i32=0;i<{count};i++){{const cell=new Cell(i);}}}}export function collect():void{{Context.collect();}}");
        let files = [subscript_compiler::SourceFile::new("s172-live.ts", &source)];
        let hir = subscript_compiler::check_program(&files).expect("checked live-count source");
        let module = crate::lir::lower_module(&hir).expect("verified LIR");
        let mut interpreter = Interpreter::new(&module).expect("interpreter");
        interpreter
            .call_function(module.entry.expect("entry"), Vec::new())
            .expect("allocation loop");
        assert_eq!(interpreter.context.live_count(), count);
        interpreter
            .collect_interpreter(&Pos::new("<host>", 1, 1))
            .expect("host collection");
        let mut jit = crate::ReloadSession::new(&files).expect("JIT");
        jit.call_main().expect("allocation loop");
        assert_eq!(jit.live_allocations(), count);
        jit.call_export("collect").expect("collection");
        assert_eq!(interpreter.context.live_count(), jit.live_allocations());
        assert_eq!(jit.live_allocations(), 0);
        assert_eq!(
            super::reference_holder_tests::ship_allocations(&format!("s172-live-{count}"), &files),
            (count, 0)
        );
    }
}

#[test]
fn interpreter_host_collection_reports_the_first_failure_through_context_trap_state() {
    for fail in [false, true] {
        let source = include_str!("../../../corpus/trap/t98-counted-field-task-order.ts")
            .replace("  Context.collect();", "")
            .replace("  print(\"after\");", "");
        let source = if fail {
            source
        } else {
            source.replace("throw new Error(message);", "return;")
        };
        let files = [subscript_compiler::SourceFile::new(
            "host-collection.ts",
            &source,
        )];
        let module = crate::lir::lower_module(
            &subscript_compiler::check_program(&files).expect("checked source"),
        )
        .expect("LIR");
        let mut interpreter = Interpreter::new(&module).expect("interpreter");
        // The test states the host collection, so no detection collection
        // runs at the checkpoint exits (compiler.md §342 rule 14).
        assert!(interpreter
            .context
            .set_collection(subscript_runtime::context::CollectionMode::Off, 0));
        if let Some(initializer) = module.initializer {
            interpreter
                .call_function(initializer, Vec::new())
                .expect("initializer");
        }
        let Value::Coroutine(root) = interpreter
            .call_function(module.entry.expect("entry"), Vec::new())
            .expect("root")
        else {
            panic!("async root");
        };
        interpreter.async_kick(&root).expect("start");
        while interpreter.async_pending() != 0 {
            interpreter.async_step().expect("checkpoint");
        }
        assert_eq!(interpreter.async_tasks().len(), 2);
        let result = interpreter.collect_interpreter(&Pos::new("<host>", 1, 1));
        assert_eq!(result.is_err(), fail);
        assert_eq!(interpreter.async_tasks().len(), 0);
        assert_eq!(interpreter.context.trapped(), fail);
        if fail {
            let trap = interpreter.context.trap_record().expect("host trap state");
            assert_eq!(trap.kind, RuntimeTrapKind::UncaughtException);
            assert_eq!(trap.message, "Error: first");
        }
        interpreter.clear_trap();
        interpreter
            .collect_interpreter(&Pos::new("<host>", 1, 1))
            .expect("no second release");
    }
}

#[test]
fn interpreter_map_free_retires_the_header_after_a_failed_release_and_its_control() {
    for fail in [false, true] {
        let body = if fail {
            "throw new Error(\"lost\");"
        } else {
            "return;"
        };
        let source = format!("const map=new Map<i32,Promise<void>>();async function work():Promise<void>{{{body}}}async function keep():Promise<void>{{const h=work();if(false){{await h;}}map.set(1,h);}}export async function main():Promise<void>{{await keep();Context.free(map);}}");
        let files = [subscript_compiler::SourceFile::new(
            "map-free-failure.ts",
            &source,
        )];
        let module = crate::lir::lower_module(
            &subscript_compiler::check_program(&files).expect("checked source"),
        )
        .expect("LIR");
        let mut interpreter = Interpreter::new(&module).expect("interpreter");
        let result = interpreter.run();
        assert_eq!(result.is_err(), fail);
        let Value::Handle(map) = *interpreter.globals[0].borrow() else {
            panic!("Map global");
        };
        assert!(!interpreter.context.is_live(map as usize));
        interpreter.clear_trap();
        interpreter
            .collect_interpreter(&Pos::new("<host>", 1, 1))
            .expect("no second Map release");
    }
}

#[test]
fn sort_scratch_roots_survive_receiver_replacement_and_a_collection_control() {
    for replace in [false, true] {
        let source = format!(
            r#"
class Cell{{v:i32;constructor(v:i32){{this.v=v;}}}}
export async function main():Promise<void>{{
 const cells:Cell[]=[new Cell(3),new Cell(1),new Cell(2)];
 cells.sort((a:Cell,b:Cell):i32=>{{
  if({replace}){{cells[0]=new Cell(9);cells[1]=new Cell(9);cells[2]=new Cell(9);}}
  Context.collect();return a.v-b.v;
 }});
 print(`${{cells[0].v}},${{cells[1].v}},${{cells[2].v}}`);
}}
"#
        );
        let files = [SourceFile::new(
            format!("s172-sort-roots-{replace}"),
            source,
        )];
        let module = crate::lir::lower_module(&check_program(&files).expect("checked source"))
            .expect("verified LIR");
        let output = crate::interpreter::interpret(&module).expect("rooted sort scratch");
        assert_eq!(output, b"1,2,3\n");
    }
}

#[test]
fn generator_roots_follow_reachable_iterators_in_all_three_tiers() {
    for keep in [false, true] {
        let global = if keep { "const held=g();" } else { "" };
        let iterator = if keep { "held" } else { "g()" };
        let source = format!("function* g():Generator<i32>{{const xs=[1,2,3];for(const x of xs)yield x;}}{global}export function main():void{{const it={iterator};it.next();}}export function collect():void{{Context.collect();}}");
        let files = [SourceFile::new("generator-roots.ts", source)];
        let module =
            crate::lir::lower_module(&check_program(&files).expect("checked source")).expect("LIR");
        let mut interpreter = Interpreter::new(&module).expect("interpreter");
        if let Some(initializer) = module.initializer {
            interpreter
                .call_function(initializer, Vec::new())
                .expect("initializer");
        }
        interpreter
            .call_function(module.entry.expect("entry"), Vec::new())
            .expect("main");
        interpreter
            .collect_interpreter(&Pos::new("<host>", 1, 1))
            .expect("collection");
        let mut jit = crate::ReloadSession::new(&files).expect("JIT");
        jit.call_main().expect("main");
        jit.call_export("collect").expect("collection");
        let (_, ship) = super::reference_holder_tests::ship_allocations(
            &format!("s172-generator-{keep}"),
            &files,
        );
        let counts = (
            interpreter.context.live_count(),
            jit.live_allocations(),
            ship,
        );
        eprintln!("generator keep={keep}: {counts:?}");
        if keep {
            // Native tiers also allocate the generator frame in the Context.
            assert_eq!(counts, (2, 3, 3));
            assert_eq!(interpreter.generator_handles.borrow().len(), 1);
        } else {
            assert_eq!(counts, (0, 0, 0));
            assert!(interpreter.generator_handles.borrow().is_empty());
        }
    }
}

#[test]
fn reachable_generator_through_heap_storage_resumes_after_collection() {
    for subject in ["held", "box.v", "array[0]"] {
        for keep in [false, true] {
            let replacement = if keep {
                String::new()
            } else {
                format!("{subject}=g();")
            };
            let output = if keep {
                format!("print(`${{{subject}.next().value}}`);")
            } else {
                "print(\"removed\");".to_owned()
            };
            let source = format!("function* g():Generator<i32>{{const xs=[1,2,3];for(const x of xs)yield x;}}class Box{{v:Generator<i32>;constructor(v:Generator<i32>){{this.v=v;}}}}let held=g();const box=new Box(g());const array:Generator<i32>[]=[g()];export function main():void{{{subject}.next();{replacement}Context.collect();{output}}}");
            let files = [SourceFile::new("generator-heap-roots.ts", source)];
            let module = crate::lir::lower_module(&check_program(&files).expect("checked source"))
                .expect("LIR");
            let mut interpreter = Interpreter::new(&module).expect("interpreter");
            interpreter
                .call_function(module.initializer.expect("initializer"), Vec::new())
                .expect("initialize");
            let original = interpreter
                .generator_handles
                .borrow()
                .keys()
                .copied()
                .collect::<std::collections::HashSet<_>>();
            interpreter
                .call_function(module.entry.expect("entry"), Vec::new())
                .expect("main");
            assert_eq!(
                interpreter.context.take_stdout(),
                if keep {
                    b"2\n".as_slice()
                } else {
                    b"removed\n".as_slice()
                }
            );
            let generators = interpreter.generator_handles.borrow();
            assert_eq!(generators.len(), 3);
            assert_eq!(
                original
                    .iter()
                    .filter(|key| !generators.contains_key(key))
                    .count(),
                usize::from(!keep)
            );
        }
    }
}

#[test]
fn drop_removes_an_unstarted_generator_before_collection() {
    let files = [SourceFile::new(
        "unstarted-generator.ts",
        "function* g():Generator<i32>{yield 1;}export function main():void{const it=g();}",
    )];
    let module =
        crate::lir::lower_module(&check_program(&files).expect("checked source")).expect("LIR");
    let mut interpreter = Interpreter::new(&module).expect("interpreter");
    interpreter
        .call_function(module.entry.expect("entry"), Vec::new())
        .expect("main");
    assert_eq!(interpreter.context.live_count(), 0);
    assert_eq!(interpreter.generator_handles.borrow().len(), 0);
    interpreter
        .collect_interpreter(&Pos::new("<host>", 1, 1))
        .expect("collection");
    assert!(interpreter.generator_handles.borrow().is_empty());
}

#[test]
fn array_callback_output_and_caller_frame_survive_collection_and_its_control() {
    for collect in [false, true] {
        let source = format!(
            r#"
class Cell{{v:i32;constructor(v:i32){{this.v=v;}}}}
function build():Cell[]{{
 const cells:Cell[]=[new Cell(1),new Cell(2),new Cell(3)];
 return cells.map((cell:Cell):Cell=>{{
  if({collect}){{Context.collect();}}
  return new Cell(cell.v);
 }});
}}
export function main():void{{
 const caller=new Cell(4);
 const result=build();
 print(`${{result[0].v}},${{result[1].v}},${{result[2].v}},${{caller.v}}`);
}}
"#
        );
        let files = [SourceFile::new("array-callback-output.ts", source)];
        let module = crate::lir::lower_module(&check_program(&files).expect("checked source"))
            .expect("verified LIR");
        assert_eq!(
            interpret(&module).expect("rooted callback output"),
            b"1,2,3,4\n"
        );
    }
}

#[test]
fn unfinished_loop_call_result_does_not_root_the_previous_iteration() {
    let source = include_str!("../../../corpus/trap/t99-loop-result-collect.ts");
    for collect in [false, true] {
        let source = if collect {
            source.to_owned()
        } else {
            source.replace("  Context.collect();", "")
        };
        let files = [SourceFile::new("loop-result.ts", source)];
        let module =
            crate::lir::lower_module(&check_program(&files).expect("checked source")).expect("LIR");
        let result = interpret_without_automatic_collection(&module);
        if collect {
            let InterpretError::Execution { output, source } =
                result.expect_err("second collect releases the previous result")
            else {
                panic!("output and trap");
            };
            assert_eq!(output, b"step 0\n");
            assert!(
                matches!(*source, InterpretError::Trap { runtime_kind: Some(RuntimeTrapKind::UncaughtException), ref message, ref pos, .. } if message == "Error: lost" && pos.line == 13 && pos.col == 3)
            );
        } else {
            assert_eq!(result.expect("no collection control"), b"step 0\nstep 1\n");
        }
    }
}

#[test]
fn unfinished_iterator_result_does_not_root_the_previous_iteration() {
    for collect in [false, true] {
        let source = format!(
            r#"
class Holder{{task:Promise<void>;constructor(t:Promise<void>){{this.task=t;}}}}
async function fail():Promise<void>{{throw new Error("lost");}}
function* g():Generator<Holder>{{for(let i:i32=0;i<2;i++){{if({collect}){{Context.collect();}}print(`step ${{i}}`);yield new Holder(fail());}}}}
export function main():void{{const it=g();for(let i:i32=0;i<2;i++){{it.next();}}}}
"#
        );
        let files = [SourceFile::new("iterator-result.ts", source)];
        let module =
            crate::lir::lower_module(&check_program(&files).expect("checked source")).expect("LIR");
        let result = interpret_without_automatic_collection(&module);
        if collect {
            let InterpretError::Execution { output, source } =
                result.expect_err("second collect releases the previous yield")
            else {
                panic!("output and trap");
            };
            assert_eq!(output, b"step 0\n");
            assert!(
                matches!(*source, InterpretError::Trap { runtime_kind: Some(RuntimeTrapKind::UncaughtException), ref message, .. } if message == "Error: lost")
            );
        } else {
            assert_eq!(result.expect("no collection control"), b"step 0\nstep 1\n");
        }
    }
}

#[test]
fn conditional_await_roots_the_current_holder_and_its_kept_control() {
    let source = include_str!("../../../corpus/trap/t100-conditional-await-collect.ts");
    for keep in [false, true] {
        let source = if keep {
            source
                .replace(
                    "async function run():",
                    "let kept: Holder | null = null;\nasync function run():",
                )
                .replace(
                    "const h = new Holder(fail());",
                    "const h = new Holder(fail()); if (i == 0) { kept = h; }",
                )
                .replace(
                    "await run();",
                    "await run(); if (kept != null) { const t = kept.task; print(\"kept\"); }",
                )
        } else {
            source.to_owned()
        };
        let files = [SourceFile::new("conditional-await.ts", source)];
        let module =
            crate::lir::lower_module(&check_program(&files).expect("checked input")).expect("LIR");
        let result = interpret_without_automatic_collection(&module);
        if keep {
            assert_eq!(
                result.expect("live previous holder"),
                b"step 0\nstep 1\nkept\n"
            );
        } else {
            let error = result.expect_err("dead suspend parameter");
            assert_eq!(error.output(), b"step 0\n");
            let InterpretError::Execution { source, .. } = error else {
                panic!("output and trap");
            };
            assert!(matches!(*source, InterpretError::Trap {
                runtime_kind: Some(RuntimeTrapKind::UncaughtException), ref message, ref pos, ..
            } if message == "Error: lost" && pos.line == 17 && pos.col == 5));
        }
    }
}

#[test]
fn unfinished_loop_call_collect_preserves_a_live_previous_result() {
    let source = include_str!("../../../corpus/trap/t99-loop-result-collect.ts")
        .replace("for (let i: i32 = 0; i < 2; i++) { step(i); }",
            "const kept = step(0); for (let i: i32 = 1; i < 2; i++) { step(i); } const t = kept.task; print(\"kept\");");
    let files = [SourceFile::new("kept-loop-result.ts", source)];
    let module =
        crate::lir::lower_module(&check_program(&files).expect("checked input")).expect("LIR");
    assert_eq!(
        interpret_without_automatic_collection(&module).expect("live previous result"),
        b"step 0\nstep 1\nkept\n"
    );
}

// Cost: four interpreter runs, four JIT sessions, and four C builds.
#[test]
fn owned_async_environments_release_counted_fields_with_reachable_controls() {
    for count in [20, 100] {
        for reachable in [false, true] {
            let keep = if reachable { "jobs.push(f);" } else { "" };
            let source = format!("const jobs: (() => Promise<i32>)[] = [];
                async function value(): Promise<i32> {{ return 7; }}
                async function produce(): Promise<void> {{
                    for (let i: i32 = 0; i < {count}; i++) {{
                        const h = value(); await h;
                        const f = async (): Promise<i32> => {{ await Context.suspend(); return await h; }};
                        {keep}
                    }}
                }}
                export async function main(): Promise<void> {{ await produce(); Context.collect(); }}");
            let started = std::time::Instant::now();
            let (output, interpreter, jit, c) = measured("s181-owned-counts", &source);
            assert!(output.is_empty());
            let expected = if reachable { count } else { 0 };
            assert_eq!((interpreter, jit, c), (expected, expected, expected));
            println!(
                "s181 count={count} reachable={reachable}: {:?}",
                started.elapsed()
            );
        }
    }
}

/// A run with no automatic collection. The tests that use it state the
/// roots of an explicit collection, so a detection collection at an
/// outermost exit (`compiler.md` §342 rule 14) is not part of them.
fn interpret_without_automatic_collection(module: &l::Module) -> Result<Vec<u8>, InterpretError> {
    super::interpret_with_collection(module, subscript_runtime::context::CollectionMode::Off, 0)
        .map(|(output, _)| output)
}

/// `compiler.md` §342 rule 12: in mode 2 the poll of the loop in `work`
/// releases the last holder of a failed task. The Context records the
/// failure, and the run continues. Rule 15: the outermost exit then runs the
/// detection collection, which reports at the `throw` (3:55). Control: in
/// mode 0 the poll records nothing and the exit reports nothing.
#[test]
fn a_poll_collection_records_and_the_outermost_exit_reports_at_the_throw() {
    let source = r#"
class Box { value: Promise<void>; constructor(value: Promise<void>) { this.value = value; } }
async function fail(message: string): Promise<void> { throw new Error(message); }
function hold(message: string): void { const box = new Box(fail(message)); }
class Cell { v: i32; constructor(v: i32) { this.v = v; } }
export function main(): void {
  hold("lost");
  let s: i32 = 0;
  for (let i: i32 = 0; i < 4; i += 1) { const c: Cell = new Cell(i); s += c.v; }
  print(`${s}`);
}
"#;
    let files = [SourceFile::new("poll-record.ts", source)];
    let module =
        crate::lir::lower_module(&check_program(&files).expect("checked source")).expect("LIR");
    for mode in [
        subscript_runtime::context::CollectionMode::EachPoll,
        subscript_runtime::context::CollectionMode::Off,
    ] {
        let records = mode == subscript_runtime::context::CollectionMode::EachPoll;
        let mut interpreter = Interpreter::new(&module).expect("interpreter");
        assert!(interpreter.context.set_collection(mode, 0));
        interpreter.context.enter_script();
        if let Some(initializer) = module.initializer {
            interpreter
                .call_function(initializer, Vec::new())
                .expect("initializer");
        }
        let outcome = interpreter
            .call_function(module.entry.expect("entry"), Vec::new())
            .map(|_| ());
        assert!(outcome.is_ok(), "{mode:?}: {outcome:?}");
        assert!(!interpreter.context.trapped(), "{mode:?}");
        assert_eq!(interpreter.context.stdout_bytes(), b"6\n");
        assert_eq!(
            interpreter.context.recorded_failure_count(),
            usize::from(records),
            "{mode:?}"
        );
        let result = interpreter.exit_script(outcome);
        if records {
            let Err(InterpretError::Trap {
                runtime_kind: Some(RuntimeTrapKind::UncaughtException),
                pos,
                message,
                ..
            }) = result
            else {
                panic!("the detection collection must report: {result:?}");
            };
            assert_eq!(
                (pos.line, pos.col, message.as_str()),
                (3, 55, "Error: lost")
            );
            assert_eq!(interpreter.context.detection_collection_count(), 1);
            assert_eq!(interpreter.context.recorded_failure_count(), 0);
        } else {
            assert!(result.is_ok(), "{result:?}");
            assert_eq!(interpreter.context.detection_collection_count(), 0);
        }
        assert_eq!(interpreter.context.outermost_exit_count(), 1);
    }
}

/// compiler.md §344 acceptance 3 in the interpreter: each array that the
/// script keeps has the fact of its element type. Static callbacks run as
/// script-level loops; function values run in the runtime. Each kept array
/// has its own length, and a collection removes the temporaries. Cost: one
/// interpreter run.
#[test]
fn each_array_operation_gives_the_fact_of_its_elements() {
    use subscript_runtime::context::ArrayElements::{CanHoldHandle, NoHandle};
    let source = r#"
class Box { v: i32; constructor(v: i32) { this.v = v; } }
let kept: i32[][] = [];
let keptF: f64[][] = [];
let keptBoxes: Box[][] = [];
let keptText: string[][] = [];
function build(): void {
  const grown: i32[] = [];
  for (let i: i32 = 0; i < 21; i += 1) { grown.push(i); }
  const boxes: Box[] = [];
  for (let i: i32 = 0; i < 22; i += 1) { boxes.push(new Box(i)); }
  const lt8: (x: i32) => boolean = (x: i32): boolean => x < 8;
  const lt9: (b: Box) => boolean = (b: Box): boolean => b.v < 9;
  const half: (b: Box) => f64 = (b: Box): f64 => (b.v as f64) * 0.5;
  const wrap: (x: i32) => Box = (x: i32): Box => new Box(x);
  kept.push(grown);
  keptBoxes.push(boxes);
  kept.push(grown.slice(0, 3));
  keptBoxes.push(boxes.slice(0, 4));
  kept.push(grown.concat(grown.slice(0, 3)));
  keptBoxes.push(boxes.concat(boxes.slice(0, 4)));
  kept.push(grown.filter((x: i32): boolean => x < 5));
  keptBoxes.push(boxes.filter((b: Box): boolean => b.v < 6));
  kept.push(grown.filter(lt8));
  keptBoxes.push(boxes.filter(lt9));
  keptF.push(boxes.slice(0, 10).map((b: Box): f64 => (b.v as f64) * 1.5));
  keptBoxes.push(grown.slice(0, 11).map((x: i32): Box => new Box(x)));
  keptF.push(boxes.slice(0, 12).map(half));
  keptBoxes.push(grown.slice(0, 13).map(wrap));
  keptF.push([1.5, 2.5]);
  keptBoxes.push([new Box(1)]);
  kept.push([...grown.slice(0, 14), 99]);
  keptText.push("a,b,c,d,e,f,g,h,i,j,k,l,m,n,o,p".split(","));
}
export function main(): void {
  build();
  Context.collect();
  print(`${kept.length} ${keptF.length} ${keptBoxes.length} ${keptText.length}`);
}
"#;
    let files = [SourceFile::new("s344-facts.ts", source)];
    let module = crate::lir::lower_module(&check_program(&files).expect("checked source"))
        .expect("verified LIR");
    let mut interpreter = Interpreter::new(&module).expect("interpreter");
    if let Some(initializer) = module.initializer {
        interpreter
            .call_function(initializer, Vec::new())
            .expect("initializer");
    }
    interpreter
        .call_function(module.entry.expect("entry"), Vec::new())
        .expect("main");
    assert_eq!(interpreter.context.take_stdout(), b"6 3 8 1\n");
    let mut facts = interpreter.context.live_array_facts();
    assert!(!facts.is_empty());
    let mut expected = Vec::new();
    for (len, fact, operation) in [
        (21, NoHandle, "growth of i32[]"),
        (22, CanHoldHandle, "growth of Box[]"),
        (3, NoHandle, "slice of i32[]"),
        (4, CanHoldHandle, "slice of Box[]"),
        (24, NoHandle, "concat of i32[]"),
        (26, CanHoldHandle, "concat of Box[]"),
        (5, NoHandle, "static filter of i32[]"),
        (6, CanHoldHandle, "static filter of Box[]"),
        (8, NoHandle, "function-value filter of i32[]"),
        (9, CanHoldHandle, "function-value filter of Box[]"),
        (10, NoHandle, "static map to f64"),
        (11, CanHoldHandle, "static map to Box"),
        (12, NoHandle, "function-value map to f64"),
        (13, CanHoldHandle, "function-value map to Box"),
        (2, NoHandle, "f64[] literal"),
        (1, CanHoldHandle, "Box[] literal"),
        (15, NoHandle, "spread into i32[]"),
        (16, CanHoldHandle, "split"),
        // The four arrays of arrays that keep the results.
        (6, CanHoldHandle, "kept"),
        (3, CanHoldHandle, "keptF"),
        (8, CanHoldHandle, "keptBoxes"),
        (1, CanHoldHandle, "keptText"),
    ] {
        expected.push((len, fact == NoHandle, operation));
    }
    // The live arrays are exactly the kept arrays, each with its fact.
    let mut live: Vec<(u64, bool)> = facts
        .drain(..)
        .map(|(len, fact)| (len, fact == NoHandle))
        .collect();
    live.sort_unstable();
    let mut wanted: Vec<(u64, bool)> = expected.iter().map(|&(len, fact, _)| (len, fact)).collect();
    wanted.sort_unstable();
    assert_eq!(
        live, wanted,
        "(length, no handle) of each live array; table {expected:?}"
    );
}

/// compiler.md §344 rule 4 in the interpreter: the results of `Promise.all`
/// take the fact of their element type. Cost: one interpreter run.
#[test]
fn promise_all_results_take_the_fact_of_their_element_type() {
    let source = r#"
class Box { v: i32; constructor(v: i32) { this.v = v; } }
async function number(x: i32): Promise<i32> { return x; }
async function boxed(x: i32): Promise<Box> { return new Box(x); }
let numbers: i32[] = [];
let boxes: Box[] = [];
export async function main(): Promise<void> {
  numbers = await Promise.all([number(1), number(2), number(3), number(4), number(5)]);
  boxes = await Promise.all([boxed(6), boxed(7), boxed(8), boxed(9), boxed(10), boxed(11)]);
  print(`${numbers[4]} ${boxes[5].v}`);
}
"#;
    let files = [SourceFile::new("s344-all.ts", source)];
    let module = crate::lir::lower_module(&check_program(&files).expect("checked source"))
        .expect("verified LIR");
    let mut interpreter = Interpreter::new(&module).expect("interpreter");
    if let Some(initializer) = module.initializer {
        interpreter
            .call_function(initializer, Vec::new())
            .expect("initializer");
    }
    let Value::Coroutine(root) = interpreter
        .call_function(module.entry.expect("entry"), Vec::new())
        .expect("root")
    else {
        panic!("async root");
    };
    interpreter.async_kick(&root).expect("start");
    while interpreter.async_pending() != 0 {
        interpreter.async_step().expect("checkpoint");
    }
    assert_eq!(interpreter.context.take_stdout(), b"5 11\n");
    let facts = interpreter.context.live_array_facts();
    use subscript_runtime::context::ArrayElements::{CanHoldHandle, NoHandle};
    assert!(facts.contains(&(5, NoHandle)), "{facts:?}");
    assert!(facts.contains(&(6, CanHoldHandle)), "{facts:?}");
    assert!(!facts.contains(&(5, CanHoldHandle)), "{facts:?}");
}

/// `compiler.md` §348 rule 3: a completed task whose owners are more than
/// its heap holders in unreachable objects is a root, so the task and its
/// completion value stay. With owners equal to the holders, the task ends.
#[test]
fn collection_roots_a_completed_task_with_an_outside_holder() {
    let source = r#"
class Cell { v: i32; constructor(v: i32) { this.v = v; } }
class Box { h: Promise<Cell>; constructor(h: Promise<Cell>) { this.h = h; } }
async function make(): Promise<Cell> { return new Cell(7); }
function hold(): void { const box: Box = new Box(make()); }
export function main(): void { hold(); }
"#;
    let files = [SourceFile::new("s348-outside-holder.ts", source)];
    let module = crate::lir::lower_module(&check_program(&files).expect("checked source"))
        .expect("verified LIR");
    for owners in [1, 2] {
        let mut interpreter = Interpreter::new(&module).expect("interpreter");
        if let Some(initializer) = module.initializer {
            interpreter
                .call_function(initializer, Vec::new())
                .expect("initializer");
        }
        interpreter
            .call_function(module.entry.expect("entry"), Vec::new())
            .expect("entry");
        let task = {
            let handles = interpreter.async_handles.borrow();
            assert_eq!(handles.len(), 1, "one task handle");
            Rc::clone(handles.values().next().expect("task"))
        };
        {
            let mut state = task.borrow_mut();
            assert!(
                state.completed && state.completion.is_some(),
                "a completed task"
            );
            // The Box field is the one heap holder; a second owner is
            // outside the heap.
            assert_eq!(state.owners, 1, "the Box field owns the task");
            state.owners = owners;
        }
        // The Box and the Cell.
        assert_eq!(interpreter.context.live_count(), 2);
        interpreter
            .collect_interpreter(&Pos::new("<host>", 1, 1))
            .expect("host collection");
        let key = Rc::as_ptr(&task) as usize;
        let kept = interpreter.async_handles.borrow().contains_key(&key);
        if owners == 2 {
            assert!(kept, "the outside holder keeps the task");
            assert_eq!(
                task.borrow().owners,
                1,
                "the release of the Box drops one owner"
            );
            let cell = match &task.borrow().completion {
                Some(Completion::Value(Value::Handle(cell))) => *cell as usize,
                _ => panic!("an object completion"),
            };
            assert!(
                interpreter.context.is_live(cell),
                "the completion value stays"
            );
            assert_eq!(interpreter.context.live_count(), 1, "only the Cell stays");
        } else {
            assert!(!kept, "the task ends with its last holder");
            assert_eq!(interpreter.context.live_count(), 0);
        }
    }
}

/// `compiler.md` §350 rule 6 in the interpreter, which keeps its frames
/// outside the Context: after a loop that races a completed task against a
/// handle that never completes, the registered tasks and the waiters are
/// the same at 1,000 and 1,400 turns. Control: the same loop with
/// `Promise.all` keeps one aggregate and one waiter for each turn. Cost:
/// four interpreter runs.
#[test]
fn a_race_per_turn_keeps_no_waiter_on_the_input_that_lost() {
    let template = r#"
async function idle(): Promise<i32> { return 0; }
class Pair {
  first: Promise<i32>;
  second: Promise<i32>;
  constructor() { this.first = idle(); this.second = idle(); }
  start(): void { this.first = this.waitSecond(); this.second = this.waitFirst(); }
  async waitSecond(): Promise<i32> { await Context.suspend(); return await this.second; }
  async waitFirst(): Promise<i32> { await Context.suspend(); return await this.first; }
}
async function value(n: i32): Promise<i32> { return n; }
let never: boolean = false;
export async function main(): Promise<void> {
  const p: Pair = new Pair();
  p.start();
  let sum: i32 = 0;
  const alls: Promise<i32[]>[] = [];
  for (let i: i32 = 0; i < __N__; i += 1) { __FORM__ }
  if (never) { for (const h of alls) { await h; } }
  print(`${sum}`);
}
"#;
    let counts = |form: &str, repeats: u32| -> (usize, usize) {
        let source = template
            .replace("__N__", &repeats.to_string())
            .replace("__FORM__", form);
        let files = [SourceFile::new("s350-detach.ts", source)];
        let module = crate::lir::lower_module(&check_program(&files).expect("checked source"))
            .expect("verified LIR");
        let mut interpreter = Interpreter::new(&module).expect("interpreter");
        if let Some(initializer) = module.initializer {
            interpreter
                .call_function(initializer, Vec::new())
                .expect("initializer");
        }
        let Value::Coroutine(root) = interpreter
            .call_function(module.entry.expect("entry"), Vec::new())
            .expect("root")
        else {
            panic!("async root");
        };
        interpreter.async_kick(&root).expect("start");
        while interpreter.async_pending() != 0 {
            interpreter.async_step().expect("checkpoint");
        }
        let waiters = interpreter
            .async_handles
            .borrow()
            .values()
            .map(|handle| handle.borrow().waiters.len())
            .sum();
        (interpreter.async_tasks().len(), waiters)
    };
    let race = "sum += await Promise.race([value(1), p.first]);";
    assert_eq!(counts(race, 1000), counts(race, 1400));
    let all = "alls.push(Promise.all([value(1), p.first]));";
    let (tasks, waiters) = counts(all, 1000);
    assert_eq!(counts(all, 1400), (tasks + 400, waiters + 400));
}

/// `compiler.md` §358 rule 7 and §8.1a: with freed-handle diagnostics the
/// Context retains the freed array, so the blocks that the program allocates
/// next cannot take its address, and the second free traps at 9:3. Control:
/// the same run without the option is not asserted, because its result
/// depends on whether the system allocator reuses the address. On macOS
/// arm64 the outer array took the address in each run, so the second free
/// released it and the run trapped use-after-delete at 10:18.
#[test]
fn freed_handle_diagnostics_make_the_second_free_trap_after_reuse_pressure() {
    let source = r#"
export function main(): void {
  const values: i32[] = [1, 2, 3];
  Context.free(values);
  const keep: i32[][] = [];
  for (let i: i32 = 0; i < 16; i += 1) {
    keep.push([i, i, i]);
  }
  Context.free(values);
  print(`after ${keep.length}`);
}
"#;
    let files = [SourceFile::new("reuse.ts", source)];
    let module =
        crate::lir::lower_module(&check_program(&files).expect("checked source")).expect("LIR");
    let mut config = InterpretConfig {
        freed_handle_diagnostics: true,
        ..InterpretConfig::default()
    };
    for collection in [
        None,
        Some((subscript_runtime::context::CollectionMode::EachPoll, 0)),
    ] {
        config.collection = collection;
        let error = interpret_configured(&module, config).expect_err("the second free traps");
        let InterpretError::Execution { source, output } = error else {
            panic!("{collection:?}: no execution output: {error}");
        };
        assert!(output.is_empty(), "{collection:?}: {output:?}");
        let InterpretError::Trap { kind, pos, .. } = *source else {
            panic!("{collection:?}: not a trap: {source}");
        };
        assert_eq!(kind, "double-delete", "{collection:?}");
        assert_eq!((pos.line, pos.col), (9, 3), "{collection:?}");
    }
}

/// Cost: measured wall time 0.05 s on the development host.
/// Results are not retained. Collection is off, so all result blocks remain live.
#[test]
fn s421_interpreter_counts() {
    let files = [SourceFile::new(
        "strings.ts",
        include_str!("../../tests/support/string_expression.ts"),
    )];
    let module = crate::lir::lower_module(&check_program(&files).unwrap()).unwrap();
    let mut interpreter = Interpreter::new(&module).unwrap();
    assert!(interpreter
        .context
        .set_collection(subscript_runtime::context::CollectionMode::Off, 0));
    if let Some(init) = module.initializer {
        interpreter.call_function(init, Vec::new()).unwrap();
    }
    for row in 0..9 {
        let name = format!("form{row}");
        let function = module
            .functions
            .iter()
            .find(|f| f.source_name == name)
            .unwrap();
        let before = interpreter.context.live_count();
        for _ in 0..1_000 {
            interpreter.call_function(function.id, Vec::new()).unwrap();
        }
        let count = interpreter.context.live_count() - before;
        eprintln!("interpreter {name}: {count}");
        assert_eq!(
            count,
            if row == 7 {
                0
            } else if row == 6 {
                3_000
            } else {
                1_000
            },
            "{name}"
        );
    }
}

/// Cost: one interpreter run; no native compilation.
#[test]
fn interpreter_string_parts_match_development_golden() {
    let files = [SourceFile::new(
        "a562.ts",
        include_str!("../../../corpus/accept/a562-string-expression-parts.ts"),
    )];
    let hir = check_program(&files).unwrap();
    let lir = crate::lir::lower_module(&hir).unwrap();
    assert_eq!(
        super::interpret(&lir).unwrap(),
        include_bytes!("../../../corpus/accept/a562-string-expression-parts.expected")
    );
}

/// Cost: measured wall time under 0.6 s on the development host.
/// Collection is off. Free keeps the caller's Promise owner; the control adds one owner per environment.
#[test]
fn s423_interpreter_counts() {
    let files = [SourceFile::new(
        "free.ts",
        include_str!("../../tests/support/free_closure_regex.ts"),
    )];
    let module = crate::lir::lower_module(&check_program(&files).unwrap()).unwrap();
    let mut interpreter = Interpreter::new(&module).unwrap();
    assert!(interpreter
        .context
        .set_collection(subscript_runtime::context::CollectionMode::Off, 0));
    interpreter
        .context
        .set_freed_handle_diagnostics(true, 0, 1048576);
    if let Some(init) = module.initializer {
        interpreter.call_function(init, Vec::new()).unwrap();
    }
    for row in 0..7 {
        let name = format!("form{row}");
        let function = module
            .functions
            .iter()
            .find(|f| f.source_name == name)
            .unwrap();
        let owners_before: u32 = interpreter
            .async_handles
            .borrow()
            .values()
            .map(|h| h.borrow().owners)
            .sum();
        let before = interpreter.context.live_count();
        for _ in 0..1_000 {
            interpreter.call_function(function.id, Vec::new()).unwrap();
        }
        let count = interpreter.context.live_count() - before;
        let owners_after: u32 = interpreter
            .async_handles
            .borrow()
            .values()
            .map(|h| h.borrow().owners)
            .sum();
        assert_eq!(
            owners_after,
            owners_before + if row == 5 { 1000 } else { 0 }
        );
        eprintln!("interpreter {name}: {count}");
        assert_eq!(count, [0, 1000, 0, 3000, 0, 1000, 0][row], "{name}");
    }
}
