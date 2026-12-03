//! Each measurement group runs once per tier and checks counts before teardown.

use super::*;
use crate::{
    emit_c, host_c_compiler, runtime_staticlib_path, runtime_system_libraries, ReloadSession,
};
use subscript_compiler::{check_program, SourceFile};

fn zero_in_three_tiers(label: &str, source: &str) {
    outcome_in_three_tiers(label, source, 0, false);
}

fn outcome_in_three_tiers(label: &str, source: &str, expected: usize, traps: bool) {
    outcome_with_output_in_three_tiers(label, source, expected, traps, None);
}

pub(super) fn outcome_with_output_in_three_tiers(
    label: &str,
    source: &str,
    expected: usize,
    traps: bool,
    stdout: Option<&[u8]>,
) {
    let files = [SourceFile::new("counted-measurement.ts", source)];
    let hir = check_program(&files).unwrap_or_else(|errors| panic!("{label}: {errors:?}"));
    let module = crate::lir::lower_module(&hir).expect("verified measurement");
    let mut interpreter = Interpreter::new(&module).expect("interpreter");
    // compiler.md §342 rule 16: the host calls of the harness are the
    // outermost exits of the native hosts below.
    let mut error = interpreter
        .script_call(|interpreter| {
            if let Some(initializer) = module.initializer {
                interpreter.call_function(initializer, Vec::new())?;
            }
            let Value::Coroutine(root) =
                interpreter.call_function(module.entry.expect("entry"), Vec::new())?
            else {
                panic!("async root");
            };
            interpreter.async_kick(&root)
        })
        .err();
    while error.is_none() && interpreter.async_pending() != 0 {
        error = interpreter.async_step().err();
    }
    if traps {
        assert!(
            matches!(
                error.map(InterpretError::settled),
                Some(InterpretError::Trap {
                    runtime_kind: Some(RuntimeTrapKind::UncaughtException),
                    ..
                })
            ),
            "{label}: interpreter trap"
        );
    } else {
        assert!(error.is_none(), "{label}: {error:?}\n{source}");
    }
    assert_eq!(
        interpreter.async_tasks().len(),
        expected,
        "{label}: interpreter"
    );
    if let Some(stdout) = stdout {
        assert_eq!(
            interpreter.context.stdout_bytes(),
            stdout,
            "{label}: interpreter stdout"
        );
    }
    let mut jit = ReloadSession::new(&files).expect("reload session");
    let mut error = jit.call_main().err();
    while error.is_none() && jit.async_pending() != 0 {
        error = jit.async_step().err();
    }
    if traps {
        assert!(
            matches!(error, Some(crate::RunError::Trap(ref record)) if record.rule == RuntimeTrapKind::UncaughtException),
            "{label}: {error:?}"
        );
    } else {
        assert!(error.is_none(), "{label}: {error:?}");
    }
    assert_eq!(jit.async_tasks().len(), expected, "{label}: JIT");
    if let Some(stdout) = stdout {
        assert_eq!(jit.take_output(), stdout, "{label}: JIT stdout");
    }
    let emitted = emit_c(&hir).expect("C emission");
    let dir = std::env::temp_dir().join(format!(
        "subscript-counted-measurement-{}-{label}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("fixture directory");
    std::fs::write(dir.join("program.c"), &emitted.source).expect("C source");
    std::fs::write(dir.join("program.h"), &emitted.host_header).expect("C header");
    std::fs::write(
        dir.join("program.alloc.h"),
        &emitted.allocation_metadata_header,
    )
    .expect("position header");
    let initialize = if module.initializer.is_some() {
        "subscript_init(ctx);"
    } else {
        ""
    };
    let host = crate::host_entry(r#"
#include <stdio.h>
static void visit(void* data, const subscript_rt_async_task_info* task) {
 (void)task; ++*(uint64_t*)data;
}
int main(void) {
 subscript_rt_context* ctx=subscript_rt_ctx_new();
 subscript_rt_ctx_enter_script(ctx);INITIALIZE;subscript_export_main(ctx);subscript_rt_ctx_exit_script(ctx);
 while (subscript_rt_ctx_async_pending(ctx) && !subscript_rt_ctx_trap_kind(ctx)) subscript_rt_ctx_async_step(ctx);
 uint64_t count=0;subscript_rt_ctx_visit_async_tasks(ctx,visit,&count);
 int result=(count != EXPECTED || subscript_rt_ctx_trap_kind(ctx) != TRAP);
 uint64_t length=0;const uint8_t* output=subscript_rt_ctx_stdout(ctx,&length);
 fwrite(output,1,(size_t)length,stdout);
 subscript_rt_ctx_release(ctx);return result;
}
"#, &emitted.host_header).expect("host entry").replace("INITIALIZE", initialize)
        .replace("EXPECTED", &expected.to_string()).replace("TRAP", if traps { "29" } else { "0" });
    std::fs::write(dir.join("host.c"), host).expect("C host");
    let compiler = host_c_compiler().expect("host compiler");
    let mut command = compiler.command();
    crate::add_c11_optimized_flags(&mut command, compiler.style());
    crate::add_object_directory(&mut command, &dir, compiler.style());
    command
        .arg(dir.join("program.c"))
        .arg(dir.join("host.c"))
        .arg(runtime_staticlib_path().expect("runtime"))
        .args(runtime_system_libraries(compiler.style()));
    let exe = dir.join(format!("measurement{}", std::env::consts::EXE_SUFFIX));
    crate::add_executable_output(&mut command, &exe, compiler.style());
    let built = command.output().expect("C build");
    assert!(
        built.status.success(),
        "{label}: {}",
        crate::tool_output_report(&built)
    );
    let ran = std::process::Command::new(&exe).output().expect("C run");
    assert!(
        ran.status.success(),
        "{label}: C retained a task or trapped: {}",
        crate::tool_output_report(&ran)
    );
    if let Some(stdout) = stdout {
        assert_eq!(ran.stdout, stdout, "{label}: C stdout");
    }
    std::fs::remove_dir_all(dir).expect("remove fixture");
}

#[test]
fn array_alias_measurement_rows_and_zero_controls_release_every_task() {
    let operations = [
        "",
        "b.pop();",
        "b.shift();",
        "b.splice(0,1);",
        "b.push(h);",
        "b[0]=h;",
        "b[0]=b[0];",
        "b.unshift(h);",
        "b.fill(b[0]);",
        "b.reverse();",
        "b.copyWithin(0,1);",
        "const removed=b.shift(); await removed;",
        "const removed=b.splice(0,1); await removed[0];",
    ];
    for alias in [
        "single",
        "const",
        "let",
        "conditional",
        "parameter",
        "async",
        "return",
        "global",
        "field",
        "nested",
    ] {
        let mut source = String::from(
            r#"
async function work(): Promise<void> { return; }
let stored: Promise<void>[] = [];
class Box { jobs: Promise<void>[]; constructor(jobs: Promise<void>[]) { this.jobs=jobs; } }
function identity(jobs: Promise<void>[]): Promise<void>[] { return jobs; }
"#,
        );
        let mut main = String::from("export async function main(): Promise<void> {\n");
        for (index, operation) in operations.iter().enumerate() {
            for control in [false, true] {
                let name = format!("probe{index}_{}", u8::from(control));
                let operation = if control { "" } else { operation };
                // The synchronous parameter returns both inputs to satisfy S013.
                let parameter = alias == "parameter" && !operation.contains("await");
                let asynchronous = alias == "async";
                let prelude = if parameter {
                    format!("function mutate{name}(b:Promise<void>[],h:Promise<void>):Promise<void>[] {{ const keep=b[0]; {operation} return [keep,h]; }}\n")
                } else if asynchronous {
                    format!("async function mutate{name}(b:Promise<void>[],h:Promise<void>):Promise<void> {{ await b[0]; await h; {operation} }}\n")
                } else {
                    String::new()
                };
                source.push_str(&prelude);
                source.push_str(&format!("async function {name}():Promise<void> {{\nconst h=work(); await h; const a:Promise<void>[]=[work(),h]; await a[0];\n"));
                let (setup, cleanup) = match alias {
                    "single" => ("", ""),
                    "const" => ("const b=a;", ""),
                    "let" => ("let b=a;", ""),
                    "conditional" => ("const b=true?a:a;", ""),
                    "return" => ("const b=identity(a);", ""),
                    "global" => ("stored=a; const b=stored;", "stored=[];"),
                    "field" => (
                        "const box=new Box(a); const b=box.jobs;",
                        "Context.free(box);",
                    ),
                    "nested" => ("const n:Promise<void>[][]=[a]; const b=n[0];", "n[0]=[];"),
                    _ => ("const b=a;", ""),
                };
                source.push_str(setup);
                source.push_str(if alias == "single" {
                    "await a[0];"
                } else {
                    "await b[0];"
                });
                if parameter {
                    source.push_str(&format!(
                        "const result=mutate{name}(b,h); await result[0]; await result[1];"
                    ));
                } else if asynchronous {
                    source.push_str(&format!("await mutate{name}(b,h);"));
                } else {
                    source.push_str(&if alias == "single" {
                        operation.replace("b.", "a.").replace("b[", "a[")
                    } else {
                        operation.to_string()
                    });
                }
                source.push_str(cleanup);
                source.push_str("}\n");
                main.push_str(&format!("await {name}();\n"));
            }
        }
        main.push_str("}\n");
        source.push_str(&main);
        zero_in_three_tiers(alias, &source);
    }
}

#[test]
fn inline_holders_and_completion_measurement_rows_release_every_task() {
    for shape in [
        "Promise<void>",
        "Promise<void>[]",
        "Promise<void>[][]",
        "FixedArray<Promise<void>,1>",
    ] {
        let payload = match shape {
            "Promise<void>" => "h",
            "Promise<void>[][]" => "[[h]]",
            _ => "[h]",
        };
        let inner = match shape {
            "Promise<void>" => "v",
            "Promise<void>[][]" => "v[0][0]",
            _ => "v[0]",
        };
        let mut source = format!("async function work():Promise<void> {{return;}}\nasync function make():Promise<{shape}> {{const h=work(); await h; return {payload};}}\nlet stored:Promise<void>[]=[];
function sync(h:Promise<void>):{shape} {{stored.push(h);stored.pop();return {payload};}}\n");
        let mut main = String::from("export async function main():Promise<void> {\n");
        for reads in 0..=2 {
            for control in [false, true] {
                let name = format!("probe{reads}_{}", u8::from(control));
                source.push_str(&format!("async function {name}():Promise<void> {{\n"));
                if control {
                    source.push_str("const h=work();await h;const outer=sync(h);\n");
                    source.push_str(&format!("{{const v=outer;if(false){{await {inner};}}}}\n"));
                } else {
                    source.push_str(&format!(
                        "const outer=make();if(false){{const v=await outer;await {inner};}}await Context.suspend();\n"
                    ));
                }
                for _ in 0..reads {
                    source.push_str(if control {
                        "{const v=outer;"
                    } else {
                        "{const v=await outer;"
                    });
                    source.push_str(&format!("await {inner};}}\n"));
                }
                source.push_str("}\n");
                main.push_str(&format!("await {name}();\n"));
            }
        }
        source.push_str(&format!(
            "async function discard():Promise<void>{{const v=await make();if(false){{await {inner};}}}}\n"
        ));
        main.push_str("await discard();}\n");
        source.push_str(&main);
        let label = shape.replace(['<', '>', '[', ']', ','], "_");
        zero_in_three_tiers(&label, &source);
    }
}

#[test]
fn exact_holder_rows_and_their_zero_controls_release_every_task() {
    let bodies = [
        "const h=work();await h;const a:Promise<void>[][][]=[[[h]]];await a[0][0][0];",
        "const h=work();await h;const a:Promise<void>[][][][]=[[[[h]]]];await a[0][0][0][0];",
        "const n:Promise<void>[][]=[[work()]];for(const a of n){await a[0];}",
        "const h=work();await h;const a:FixedArray<Promise<void>,1>=[h];await a[0];",
        "const a:Promise<void>[]=[work()];await a[0];const b=identity(a);await b[0];",
        "const a:Promise<void>[]=[work()];await a[0];const o=new Methods();const b=o.identity(a);await b[0];Context.free(o);",
        "const a:Promise<void>[]=[work()];await a[0];const o=new Methods();await o.consume(a);Context.free(o);",
        "const a:Promise<void>[]=[work()];await a[0];const o=new Holder(a);const b=o.jobs;await b[0];Context.free(o);",
        "const h=work();await h;const o=new Nested([[h]]);await o.jobs[0][0];Context.free(o);",
        "const h=work();await h;Static.jobs=[h];await Static.jobs[0];Static.jobs=[];",
        "const h=work();await h;const a:Promise<void>[]=[h];const copy=():Promise<void>[]=>a;const b=copy();await b[0];",
        "const h=work();await h;const a:Promise<void>[]=[h];const it=gen(a);it.next();it.next();",
        "const h=work();await h;const a:Promise<void>[]=[work(),h];const b=a;await a[0];b.copyWithin(0,1);await h;",
        "const h=work();await h;const a:Promise<void>[]=[work()];const b=a;await a[0];b.push(h);await h;",
        "const a:Promise<void>[]=[work()];await a[0];a.push(work());await a[a.length-1];",
        "const a:Promise<void>[]=[work()];await a[0];a[0]=work();await a[0];",
        "const a:Promise<void>[]=[work()];await a[0];a.unshift(work());await a[0];",
        "const a:Promise<void>[]=[work()];await a[0];const b=[...a];await b[0];const c=a.slice();await c[0];const d=a.concat(b);await d[0];await d[1];",
    ];
    let mut source = String::from(
        r#"
async function work():Promise<void>{return;}
function identity(a:Promise<void>[]):Promise<void>[]{return a;}
class Methods {
 identity(a:Promise<void>[]):Promise<void>[]{return a;}
 async consume(a:Promise<void>[]):Promise<void>{await a[0];}
}
class Holder {
 a:Promise<void>[];
 constructor(a:Promise<void>[]){this.a=a;}
 get jobs():Promise<void>[]{return this.a;}
}
class Nested { jobs:Promise<void>[][];constructor(a:Promise<void>[][]){this.jobs=a;} }
class Static { static jobs:Promise<void>[]=[]; }
let transfer:Promise<void>[]=[];
function consume(h:Promise<void>):void{transfer.push(h);}
function* gen(a:Promise<void>[]):Generator<i32>{const local=a;consume(local[0]);transfer.pop();yield 1;}
"#,
    );
    let mut main = String::from("export async function main():Promise<void>{");
    for (index, body) in bodies.iter().enumerate() {
        source.push_str(&format!(
            "async function row{index}(execute:boolean):Promise<void>{{if(execute){{{body}}}}}\n"
        ));
        main.push_str(&format!("await row{index}(false);await row{index}(true);"));
    }
    main.push('}');
    source.push_str(&main);
    zero_in_three_tiers("exact-holders", &source);
}

#[test]
fn failed_completion_rows_trap_and_observed_controls_release_every_task() {
    for shape in ["handle", "array"] {
        let (ty, value, inner) = if shape == "handle" {
            ("Promise<void>", "work()", "v")
        } else {
            ("Promise<void>[]", "[work()]", "v[0]")
        };
        for asynchronous in [true, false] {
            let prefix = if asynchronous { "async " } else { "" };
            let make_ty = if asynchronous {
                format!("Promise<{ty}>")
            } else {
                ty.into()
            };
            let read = if asynchronous {
                "await outer"
            } else {
                "make()"
            };
            for observed in [false, true] {
                let body = if observed {
                    format!("try{{await {inner};}}catch(e){{}}")
                } else {
                    format!("if(false){{await {inner};}}")
                };
                let hold = if asynchronous {
                    "const outer=make();"
                } else {
                    ""
                };
                let source = format!("async function work():Promise<void>{{throw new Error(\"inner\");}}\n{prefix}function make():{make_ty}{{return {value};}}\nasync function use():Promise<void>{{{hold}const v={read};{body}}}\nexport async function main():Promise<void>{{await use();}}");
                outcome_in_three_tiers(
                    &format!("failure-{shape}-{asynchronous}-{observed}"),
                    &source,
                    if observed { 0 } else { 2 },
                    !observed,
                );
            }
        }
    }
}

#[test]
fn fresh_mutation_rows_and_same_element_parameter_control_release_every_task() {
    for alias in ["const", "async", "return", "global", "field", "nested"] {
        let mut source = String::from(
            r#"
async function work():Promise<void>{return;}
let stored:Promise<void>[]=[];
class Box {jobs:Promise<void>[];constructor(a:Promise<void>[]){this.jobs=a;}}
function identity(a:Promise<void>[]):Promise<void>[]{return a;}
function same(a:Promise<void>[]):Promise<void>{const keep=a[0];a[0]=keep;return keep;}
"#,
        );
        let mut main = String::from("export async function main():Promise<void>{");
        for (index, operation) in [
            "b.push(work());await b[b.length-1];",
            "b.unshift(work());await b[0];",
            "b[0]=work();await b[0];",
        ]
        .iter()
        .enumerate()
        {
            // Item 2 records S013 for fresh index stores through these positions.
            if index == 2 && matches!(alias, "global" | "field" | "nested") {
                continue;
            }
            for control in [false, true] {
                let name = format!("row{index}_{}", u8::from(control));
                let operation = if control { "" } else { operation };
                if alias == "async" {
                    source.push_str(&format!("async function mutate{name}(b:Promise<void>[]):Promise<void>{{await b[0];{operation}}}\n"));
                }
                source.push_str(&format!("async function {name}():Promise<void>{{const a:Promise<void>[]=[work()];await a[0];"));
                let (setup, cleanup) = match alias {
                    "global" => ("stored=a;const b=stored;", "stored=[];"),
                    "field" => ("const o=new Box(a);const b=o.jobs;", "Context.free(o);"),
                    "nested" => ("const n:Promise<void>[][]=[a];const b=n[0];", "n[0]=[];"),
                    "return" => ("const b=identity(a);", ""),
                    _ => ("const b=a;", ""),
                };
                source.push_str(setup);
                source.push_str("await b[0];");
                source.push_str(if alias == "async" { "" } else { operation });
                if alias == "async" {
                    source.push_str(&format!("await mutate{name}(b);"));
                }
                source.push_str(cleanup);
                source.push_str("}\n");
                main.push_str(&format!("await {name}();"));
            }
        }
        source.push_str("async function parameter():Promise<void>{const a:Promise<void>[]=[work()];await a[0];const h=same(a);await h;}\n");
        main.push_str("await parameter();}");
        source.push_str(&main);
        zero_in_three_tiers(&format!("fresh-{alias}"), &source);
    }
}

#[test]
fn measured_fresh_index_positions_are_accepted_and_release_every_task() {
    for (label, setup, receiver, cleanup) in [
        ("global", "stored=a;", "stored", "stored=[];"),
        ("field", "const o=new Box(a);", "o.jobs", "Context.free(o);"),
        (
            "nested",
            "const n:Promise<void>[][]=[a];",
            "n[0]",
            "n[0]=[];",
        ),
    ] {
        let source = |value| {
            format!("async function work():Promise<void>{{return;}}\nlet stored:Promise<void>[]=[];\nclass Box{{jobs:Promise<void>[];constructor(a:Promise<void>[]){{this.jobs=a;}}}}\nasync function use():Promise<void>{{const h=work();await h;const a:Promise<void>[]=[work()];await a[0];{setup}await {receiver}[0];{receiver}[0]={value};await {receiver}[0];{cleanup}}}\nexport async function main():Promise<void>{{await use();}}")
        };
        // compiler.md §188.1 rule 3: a store into a field or a module
        // global discharges the fresh task; a store into an element of a
        // local adds it to the local, which the next await discharges.
        zero_in_three_tiers(&format!("observed-index-{label}"), &source("h"));
        zero_in_three_tiers(&format!("fresh-index-{label}"), &source("work()"));
    }
}

#[test]
fn deferred_reference_holders_keep_counts_and_generator_drop_releases() {
    let prelude = r#"
async function work():Promise<void>{return;}
class Box{jobs:Promise<void>[];constructor(a:Promise<void>[]){this.jobs=a;}}
let transfer:Promise<void>[]=[];
function consume(h:Promise<void>):void{transfer.push(h);}
function* gen(a:Promise<void>[]):Generator<i32>{const local=a;consume(local[0]);transfer.pop();yield 1;}
"#;
    for (label, body, control) in [
        (
            "field-scope",
            "const o=new Box([h]);await o.jobs[0];",
            "const o=new Box([h]);await o.jobs[0];Context.free(o);",
        ),
        (
            "map-array",
            "const m=new Map<i32,Promise<void>[]>();m.set(1,[h]);",
            "const m=new Map<i32,Promise<void>[]>();if(false){m.set(1,[h]);}",
        ),
        (
            "dropped-generator-array",
            "const it=gen([h]);it.next();",
            "const it=gen([h]);it.next();it.next();",
        ),
    ] {
        for (body, expected) in [
            (body, usize::from(label != "dropped-generator-array")),
            (control, 0),
        ] {
            let source = format!("{prelude}\nasync function use():Promise<void>{{const h=work();await h;{body}}}\nexport async function main():Promise<void>{{await use();}}");
            outcome_in_three_tiers(&format!("{label}-{expected}"), &source, expected, false);
        }
    }
}

#[test]
fn temporary_builtin_receivers_and_controls_release_every_task() {
    for method in ["pop", "push"] {
        for temporary in [false, true] {
            let setup = if temporary {
                ""
            } else {
                "const batch = [h, h];"
            };
            let receiver = if temporary { "[h, h]" } else { "batch" };
            let operation = if method == "pop" {
                format!("const last = {receiver}.pop(); await last;")
            } else {
                format!("{receiver}.push(h);")
            };
            let source = format!(
                r#"
async function work(): Promise<i32> {{ return 7; }}
async function use(): Promise<void> {{
 const h = work(); await h;
 {setup} {operation}
}}
export async function main(): Promise<void> {{ await use(); }}
"#
            );
            zero_in_three_tiers(&format!("builtin-{method}-{temporary}"), &source);
        }
    }
}

#[test]
fn counted_loop_subject_holds_end_on_every_exit() {
    for exit in ["", "break;", "return;", r#"throw new Error("exit");"#] {
        let source = format!(
            r#"
let queue: Promise<i32>[] = [];
async function work(): Promise<i32> {{ return 7; }}
function reset(): void {{ queue = []; }}
async function use(): Promise<void> {{
 const h = work(); await h; queue = [h,h];
 for (const job of queue) {{ reset(); await job; {exit} }}
}}
export async function main(): Promise<void> {{ try {{ await use(); }} catch {{}} }}
"#
        );
        zero_in_three_tiers(&format!("loop-exit-{}", exit.len()), &source);
    }
}

#[test]
fn counted_inputs_survive_user_code_in_later_operands() {
    let operations = [
        "const kept = queue.fill(resetHandle(h)); await kept[0];",
        "const kept = [queue, resetArray()]; await kept[0][0];",
        "const kept = [...queue, ...resetArray()]; await kept[0];",
        "const kept = queue[resetIndex()]; await kept;",
        "queue[0] = (resetIndex() === 0 ? h : h); await h;",
        "try { queue.fill(throwHandle()); await queue[0]; } catch {} queue = [];",
    ];
    for (index, operation) in operations.iter().enumerate() {
        let source = format!(
            r#"
let queue: Promise<i32>[] = [];
async function work(): Promise<i32> {{ return 7; }}
function resetHandle(h: Promise<i32>): Promise<i32> {{ queue = []; return h; }}
function resetArray(): Promise<i32>[] {{ queue = []; return []; }}
function resetIndex(): i32 {{ queue = []; return 0; }}
function throwHandle(): Promise<i32> {{ throw new Error("exit"); }}
async function use(): Promise<void> {{
 const h = work(); await h; queue = [h];
 {operation}
 queue = [];
}}
export async function main(): Promise<void> {{ await use(); }}
"#
        );
        zero_in_three_tiers(&format!("input-hold-{index}"), &source);
    }
}

#[test]
fn zero_length_store_and_pop_controls_release_each_counted_shape() {
    // Each row costs two C builds and measures counts before Context teardown.
    for (shape, ty, initializer, read) in [
        ("handle", "Promise<i32>[]", "[work(7), work(8)]", "jobs[0]"),
        (
            "handle-array",
            "Promise<i32>[][]",
            "[[work(7)], [work(8)]]",
            "jobs[0][0]",
        ),
        (
            "nested-array",
            "Promise<i32>[][][]",
            "[[[work(7)]], [[work(8)]]]",
            "jobs[0][0][0]",
        ),
    ] {
        for clear in [false, true] {
            let removal = if clear {
                "jobs.length = 0;"
            } else {
                "jobs.pop(); jobs.pop();"
            };
            let source = format!(
                r#"
async function work(n: i32): Promise<i32> {{ return n; }}
async function use(): Promise<void> {{
 const jobs: {ty} = {initializer};
 const alias = jobs;
 await {read};
 {removal}
 print(`${{alias.length}}`);
}}
export async function main(): Promise<void> {{ await use(); }}
"#
            );
            zero_in_three_tiers(&format!("zero-store-{shape}-{clear}"), &source);
        }
    }
}

#[test]
fn dropped_generator_corpus_releases_every_task() {
    // One input costs one interpreter run, one JIT session, and one C build.
    zero_in_three_tiers(
        "dropped-generator-frame",
        include_str!("../../../corpus/accept/a346-dropped-generator-frame.ts"),
    );
}

#[test]
fn each_generator_drop_shape_and_exhausted_control_releases_every_task() {
    // One C build checks the inner-block drop and all eight exhausted controls.
    let prelude = r#"
let transfer: Promise<i32>[] = [];
function consume(h: Promise<i32>): void { transfer.push(h); }
async function work(): Promise<i32> { return 7; }
function* gen(a: Promise<i32>[]): Generator<i32> {
    { const local = a; consume(local[0]); transfer.pop(); yield 1; }
    yield 2;
}
class Holder { g: Generator<i32>; constructor(g: Generator<i32>) { this.g = g; } }
"#;
    let mut source = prelude.to_string();
    source.push_str("async function use(shape:i32, exhausted:boolean):Promise<void> { const h=work(); await h; ");
    for (shape, setup, drop, control) in [
        (
            0,
            "",
            "for(const v of gen([h])){break;}",
            "for(const v of gen([h])){}",
        ),
        (
            1,
            "",
            "for(const v of gen([h])){return;}",
            "for(const v of gen([h])){} return;",
        ),
        (
            2,
            "const it=gen([h]);",
            "it.next();",
            "it.next();it.next();it.next();",
        ),
        (
            3,
            "const it=gen([h]);",
            "",
            "it.next();it.next();it.next();",
        ),
        (
            4,
            "const o=new Holder(gen([h]));",
            "o.g.next();Context.free(o);",
            "o.g.next();o.g.next();o.g.next();Context.free(o);",
        ),
        (
            5,
            "const gs:Generator<i32>[]=[gen([h])];",
            "gs[0].next();gs.pop();",
            "gs[0].next();gs[0].next();gs[0].next();gs.pop();",
        ),
        (
            6,
            "const it=gen([h]);",
            "{const copy=it;copy.next();}it.next();",
            "{const copy=it;copy.next();copy.next();copy.next();}it.next();",
        ),
        (
            7,
            "const it=gen([h]);",
            "it.next();",
            "it.next();it.next();it.next();",
        ),
    ] {
        source.push_str(&format!(
            "if(shape=={shape}){{ {setup} if(exhausted){{{control}}}else{{{drop}}} }}"
        ));
    }
    source.push_str("} export async function main():Promise<void>{");
    // a346 covers the first seven drop forms. Keep the inner-block drop and all exhausted controls.
    source.push_str("await use(7,false);");
    for shape in 0..8 {
        source.push_str(&format!("await use({shape},true);"));
    }
    source.push('}');
    zero_in_three_tiers("generator-drop-controls", &source);
}

#[test]
fn generator_reference_sweeps_and_exhausted_controls_release_every_task() {
    for shape in ["field", "map"] {
        for exhausted in [false, true] {
            let create = if shape == "field" {
                "const o = new Holder(gen([h])); const it = o.g;"
            } else {
                "const m = new Map<i32, Generator<i32>>(); m.set(1, gen([h])); const it = m.getOr(1, empty());"
            };
            let finish = if exhausted {
                "it.next(); it.next();"
            } else {
                ""
            };
            let source = format!(
                r#"
let transfer: Promise<i32>[] = [];
function consume(h: Promise<i32>): void {{ transfer.push(h); }}
async function work(): Promise<i32> {{ return 7; }}
function* gen(a: Promise<i32>[]): Generator<i32> {{ const local = a; consume(local[0]); transfer.pop(); yield 1; yield 2; }}
function* empty(): Generator<i32> {{ yield 0; }}
class Holder {{ g: Generator<i32>; constructor(g: Generator<i32>) {{ this.g = g; }} }}
async function use(): Promise<void> {{ const h = work(); await h; {create} it.next(); {finish} }}
export async function main(): Promise<void> {{ await use(); Context.collect(); }}
"#
            );
            zero_in_three_tiers(&format!("generator-sweep-{shape}-{exhausted}"), &source);
        }
    }
}

#[test]
fn spilled_receiver_keeps_a_generator_cycle_until_frame_completion() {
    let prelude = r#"
let transfer:Promise<i32>[]=[];
function touch(a:Promise<i32>[]):void { transfer.push(a[0]); transfer.pop(); }
async function fail():Promise<i32>{throw new Error("lost");}
async function bad():Promise<Promise<i32>[]> { const h=fail(); if(false){await h;} return [h]; }
class Sched { queue:Generator<i32>[]=[]; }
function* spawner(s:Sched,a:Promise<i32>[]):Generator<i32>{touch(a);yield 1;yield 2;}
async function build():Promise<void>{ {const s=new Sched();s.queue.push(spawner(s,await bad()));print("unstarted");}Context.collect();print("end"); }
"#;
    outcome_with_output_in_three_tiers(
        "spilled-receiver-cycle",
        &format!("{prelude} export async function main():Promise<void>{{await build();}}"),
        1,
        false,
        Some(b"unstarted\nend\n"),
    );
    outcome_with_output_in_three_tiers("spilled-receiver-cycle-release", &format!("{prelude} export async function main():Promise<void>{{await build();Context.collect();print(\"after collect\");}}"), 1, true, Some(b"unstarted\nend\n"));
}

// compiler.md §338 rule 7: debug best of three: 1.85 s; 5 C builds.
// Each counted kind needs a separate task to expose a missing or extra frame count.
#[test]
fn dropping_unstarted_generators_releases_each_counted_parameter_kind() {
    for (kind, ty, argument, declarations) in [
        ("handle", "Promise<void>", "h", ""),
        (
            "generator",
            "Generator<Promise<void>>",
            "inner(h)",
            "function* inner(h:Promise<void>):Generator<Promise<void>>{yield h;}",
        ),
        ("array", "Promise<void>[]", "[h]", ""),
        ("fixed-array", "FixedArray<Promise<void>,1>", "[h]", ""),
        (
            "iterator-result",
            "T",
            "inner(h).next()",
            "function* inner(h:Promise<void>):Generator<Promise<void>>{yield h;}",
        ),
    ] {
        let generics = if kind == "iterator-result" { "<T>" } else { "" };
        let source = format!(
            r#"
async function work():Promise<void>{{return;}}
{declarations}
function* take{generics}(value:{ty}):Generator<i32>{{yield 1;}}
async function probe():Promise<void>{{
  const h=work();await h;
  {{const unstarted=take({argument});}}
  await h;print("alive");
}}
export async function main():Promise<void>{{await probe();}}
"#
        );
        outcome_with_output_in_three_tiers(kind, &source, 0, false, Some(b"alive\n"));
        // Read the interpreter's exposed argument owner after the unstarted frame drops.
        let annotation = if kind == "fixed-array" {
            ":FixedArray<Promise<void>,1>"
        } else {
            ""
        };
        let observed = format!("async function work():Promise<void>{{return;}} {declarations} let h=work(); let argument{annotation}={argument}; function* take<T>(value:T):Generator<i32>{{yield 1;}} export function main():void{{const unstarted=take(argument);}}");
        let module = crate::lir::lower_module(
            &check_program(&[SourceFile::new("start-count.ts", observed)]).unwrap(),
        )
        .unwrap();
        let mut interpreter = Interpreter::new(&module).unwrap();
        interpreter
            .call_function(module.initializer.unwrap(), vec![])
            .unwrap();
        let global = module
            .globals
            .iter()
            .find(|global| global.source_name == "argument")
            .unwrap();
        let argument = interpreter.globals[global.id.0 as usize].borrow().clone();
        let before = argument_owner_count(&mut interpreter, &global.ty, &argument);
        interpreter
            .call_function(module.entry.unwrap(), vec![])
            .unwrap();
        let after = argument_owner_count(&mut interpreter, &global.ty, &argument);
        assert_eq!(after, before, "{kind}: argument count after drop");
        assert!(after > 0, "{kind}: the global keeps the argument");
    }
}

fn argument_owner_count(interpreter: &mut Interpreter<'_>, ty: &Type, value: &Value) -> u32 {
    match (ty, value) {
        (Type::AsyncHandle(_) | Type::Generator(_), Value::Coroutine(handle)) => {
            handle.borrow().owners
        }
        (Type::Array(_), Value::Handle(array)) => {
            assert!(interpreter.context.is_live(*array as usize));
            // SAFETY: the live counted-array header stores its holder count at offset 32 (§171).
            unsafe { array.add(32).cast::<u32>().read_unaligned() }
        }
        (Type::FixedArray(element, 1), Value::Blob(bytes)) => {
            let child = interpreter.unpack(element, bytes).unwrap();
            argument_owner_count(interpreter, element, &child)
        }
        (Type::IterResult(element), Value::Blob(bytes)) => {
            assert_eq!(bytes[0], 0);
            let offset = interpreter.type_layout(element).unwrap().align;
            let child = interpreter.unpack(element, &bytes[offset..]).unwrap();
            argument_owner_count(interpreter, element, &child)
        }
        _ => panic!("unexpected argument shape: {ty:?} {value:?}"),
    }
}

// compiler.md §373.2 item 3: each row of a counted `map` result and its
// `push` control leaves no task in each tier. One program holds every
// row, so the test costs one interpreter run, one JIT session, and one C
// build: about 1 s of wall time on arm64, most of it the C build. The JIT
// session is a reload build, so each call has a raise edge (§121).
#[test]
fn map_handle_result_rows_and_push_controls_release_every_task() {
    let started = std::time::Instant::now();
    let source = r#"
async function dbl(x: i32): Promise<i32> { return x * 2; }
function check(x: i32): i32 { if (x === 2) { throw new Error("two"); } return x; }
async function fails(x: i32): Promise<i32> { if (x === 2) { throw new Error("async two"); } return x; }
function pushed(xs: i32[], f: (x: i32) => Promise<i32>): Promise<i32>[] {
  const jobs: Promise<i32>[] = [];
  for (const x of xs) { jobs.push(f(x)); }
  return jobs;
}
function mapped(xs: i32[]): Promise<i32>[] { return xs.map(dbl); }
function pushedReturn(xs: i32[]): Promise<i32>[] { return pushed(xs, dbl); }
export async function main(): Promise<void> {
  const xs: i32[] = [1, 2, 3];
  const k: i32 = 10;
  // The three calls of problem 1, and their control.
  print((await Promise.all(xs.map(async (x: i32): Promise<i32> => (await dbl(x)) + k))).join(","));
  print((await Promise.all(xs.map((x: i32): Promise<i32> => dbl(x)))).join(","));
  print((await Promise.all(xs.map(dbl))).join(","));
  print((await Promise.all(pushed(xs, dbl))).join(","));
  // A sync callback that throws at the second element, in a `try`.
  try { await Promise.all(xs.map((x: i32): Promise<i32> => dbl(check(x)))); } catch (e) { print("caught map"); }
  try { await Promise.all(pushed(xs, (x: i32): Promise<i32> => dbl(check(x)))); } catch (e) { print("caught push"); }
  // A handle that rejects at the second element.
  try { await Promise.all(xs.map(fails)); } catch (e) { print("caught async map"); }
  try { await Promise.all(pushed(xs, fails)); } catch (e) { print("caught async push"); }
  // A result that the statement discards; the control is a block local
  // that `push` fills.
  xs.map(dbl);
  { const dropped: Promise<i32>[] = []; for (const x of xs) { dropped.push(dbl(x)); } }
  // A result that the program binds and does not await.
  const bound: Promise<i32>[] = xs.map(dbl);
  const boundPush: Promise<i32>[] = [];
  for (const x of xs) { boundPush.push(dbl(x)); }
  print(`${bound.length} ${boundPush.length}`);
  // A result that a function returns.
  print((await Promise.all(mapped(xs))).join(","));
  print((await Promise.all(pushedReturn(xs))).join(","));
  // A result that is the direct receiver or argument of `slice` and
  // `concat`, and its control.
  print((await Promise.all(xs.map(dbl).slice(1))).join(","));
  print((await Promise.all(pushed(xs, dbl).slice(1))).join(","));
  print((await Promise.all(xs.map(dbl).concat(xs.map(dbl)))).join(","));
  print((await Promise.all(pushed(xs, dbl).concat(pushed(xs, dbl)))).join(","));
  const held: Promise<i32>[] = pushed(xs, dbl);
  print((await Promise.all(held.concat(xs.map(dbl)))).join(","));
  print((await Promise.all(held.concat(pushed(xs, dbl)))).join(","));
  // The same with a callback that throws at the second element, in a `try`.
  try { await Promise.all(xs.map((x: i32): Promise<i32> => dbl(check(x))).slice(1)); } catch (e) { print("caught map slice"); }
  try { await Promise.all(pushed(xs, (x: i32): Promise<i32> => dbl(check(x))).slice(1)); } catch (e) { print("caught push slice"); }
  try { await Promise.all(xs.map(dbl).concat(xs.map((x: i32): Promise<i32> => dbl(check(x))))); } catch (e) { print("caught map concat"); }
  try { await Promise.all(pushed(xs, dbl).concat(pushed(xs, (x: i32): Promise<i32> => dbl(check(x))))); } catch (e) { print("caught push concat"); }
  // A `map` in a loop of two passes.
  for (let pass: i32 = 0; pass < 2; pass++) {
    const each: Promise<i32>[] = xs.map(dbl);
    const eachPush: Promise<i32>[] = pushed(xs, dbl);
    print(`${(await Promise.all(each)).join(",")} ${(await Promise.all(eachPush)).join(",")}`);
  }
}
"#;
    outcome_with_output_in_three_tiers(
        "s373-map-handle-result",
        source,
        0,
        false,
        Some(
            b"12,14,16\n2,4,6\n2,4,6\n2,4,6\ncaught map\ncaught push\ncaught async map\ncaught async push\n3 3\n2,4,6\n2,4,6\n4,6\n4,6\n2,4,6,2,4,6\n2,4,6,2,4,6\n2,4,6,2,4,6\n2,4,6,2,4,6\ncaught map slice\ncaught push slice\ncaught map concat\ncaught push concat\n2,4,6 2,4,6\n2,4,6 2,4,6\n",
        ),
    );
    eprintln!(
        "s373 map task count: {:.1} s",
        started.elapsed().as_secs_f64()
    );
}

// compiler.md §388 rule 5: each dropped array releases every task.
// Cost: three short programs, one C build per form. The test prints its wall time.
#[test]
fn dropped_handle_arrays_match_push_task_count() {
    let started = std::time::Instant::now();
    for (label, form) in [
        (
            "push",
            "const hs: Promise<i32>[] = []; hs.push(job(1)); hs.push(job(2));",
        ),
        ("literal", "const hs = [job(1), job(2)];"),
        ("returned", "returned();"),
    ] {
        let source = format!(
            "async function job(n: i32): Promise<i32> {{ await Context.suspend(); return n; }}\n\
             function returned(): Promise<i32>[] {{ return [job(1), job(2)]; }}\n\
             export async function main(): Promise<void> {{ {form} }}"
        );
        zero_in_three_tiers(&format!("s388-{label}"), &source);
    }
    eprintln!("s388 task count: {:.1} s", started.elapsed().as_secs_f64());
}
