use super::*;
use subscript_runtime::context::CollectionMode;
use subscript_runtime::TrapKind;

const SOURCE: &str = r#"
class Node {
    v: i32;
    constructor(v: i32) { this.v = v; }
}
const kept: Node = new Node(73);
export function churn(): void {
    let total: i32 = 0;
    for (let i: i32 = 0; i < 100; i += 1) {
        const n: Node = new Node(i);
        total += n.v;
    }
    print(`${total}`);
}
export function read(): void { print(`${kept.v}`); }
"#;

fn files(source: &str) -> Vec<SourceFile> {
    vec![SourceFile::new("collection.ts", source)]
}

fn session() -> ReloadSession {
    ReloadSession::new_configured(
        &files(SOURCE),
        crate::RunConfig {
            collection: Some((CollectionMode::Off, 128)),
            ..crate::RunConfig::default()
        },
    )
    .expect("session")
}

// compiler.md §391 rules 1, 4, 5: control retains garbage until the host collects.
// Cost: two small JIT builds, 20 calls each, and two host collections.
#[test]
fn host_collection_releases_garbage_and_keeps_generation_roots() {
    for step in [false, true] {
        let mut host_root = Box::new(0usize);
        let mut session = session();
        *host_root = session.ctx.alloc_str(b"host root", 0) as usize;
        // SAFETY: the boxed slot stays readable until after the session drops.
        unsafe {
            session
                .ctx
                .root_add((&*host_root as *const usize) as usize, 1)
        };
        session.call_export("read").expect("read before");
        let before = session.take_output();
        let base = session.live_bytes();
        for _ in 0..10 {
            session.call_export("churn").expect("churn");
        }
        let first = session.live_bytes();
        for _ in 0..10 {
            session.call_export("churn").expect("control churn");
        }
        assert!(session.live_bytes() > first);
        assert!(first > base);
        let dirty = session.live_bytes();
        assert_eq!(session.collect_step(0).expect("refused step"), -1);
        assert_eq!(session.live_bytes(), dirty);
        // A retained generation keeps its global roots after a swap.
        session
            .reload(&files(&format!("\n{SOURCE}")))
            .expect("reload");
        if step {
            assert_eq!(session.collect_step(1).expect("completed step"), 0);
        } else {
            session.collect().expect("collection");
        }
        assert!(session.live_bytes() < dirty);
        assert_eq!(
            session.live_allocations(),
            2,
            "one shared global and one host root"
        );
        let _ = session.take_output();
        session.call_export("read").expect("read after");
        assert_eq!(session.take_output(), before);
        let rooted = session.live_bytes();
        *host_root = 0;
        session.collect().expect("collection");
        assert!(session.live_bytes() < rooted);
        assert_eq!(session.live_allocations(), 1, "one shared global");
    }
}

// compiler.md §391 rule 1: the unchanged Off session is the control.
// Cost: two small JIT builds and 20 export calls.
#[test]
fn automatic_mode_collects_after_build() {
    for automatic in [false, true] {
        let mut session = session();
        if automatic {
            assert!(session.set_collection(CollectionMode::Automatic, 128));
        }
        session.reset_collection_stats();
        for _ in 0..10 {
            session.call_export("churn").expect("churn");
        }
        assert_eq!(
            session.collection_stats().automatic_collections > 0,
            automatic
        );
    }
}

// compiler.md §391 rules 1, 2: script depth refuses changes; a body swap keeps them.
// Cost: one small JIT build and one body swap.
#[test]
fn settings_survive_reload_and_refused_calls() {
    let mut session = session();
    assert!(session.set_collection(CollectionMode::Automatic, 4096));
    assert!(session.set_collection_step(17));
    assert_eq!(session.ctx.collection_step_budget(), 17);
    let settings = session.collection;
    session.ctx.enter_script();
    assert!(!session.set_collection_step(99));
    assert!(!session.set_collection(CollectionMode::Off, 99));
    assert_eq!(session.collect_step(1).expect("refused step"), -1);
    assert_eq!(session.collection, settings);
    assert_eq!(session.ctx.collection_step_budget(), 17);
    session.ctx.exit_script();
    session
        .reload(&files(&format!("\n{SOURCE}")))
        .expect("reload");
    assert_eq!(session.ctx.collection_mode(), CollectionMode::Automatic);
    assert_eq!(session.ctx.collection_min_headroom(), 4096);
    assert_eq!(session.ctx.collection_step_budget(), 17);
}

// compiler.md §391 rule 3: unchanged configured values are the control.
// Cost: two small JIT builds and two initializer replacements.
#[test]
fn replacement_uses_current_settings() {
    let source = "const xs: i32[] = [1]; const n: i32 = xs[2]; export function read(): void { print(`${n}`); }";
    for change in [false, true] {
        let (mut session, trap) = ReloadSession::new_capturing_initializer_trap_configured(
            &files(source),
            crate::RunConfig {
                collection: Some((CollectionMode::Off, 128)),
                ..crate::RunConfig::default()
            },
        )
        .expect("session");
        assert!(trap.is_some());
        let default_budget = session.ctx.collection_step_budget();
        if change {
            assert!(session.set_collection(CollectionMode::Automatic, 4096));
            assert!(session.set_collection_step(17));
        }
        session
            .reload(&files(&source.replace("xs[2]", "xs[0]")))
            .expect("replacement");
        assert_eq!(
            session.ctx.collection_mode(),
            if change {
                CollectionMode::Automatic
            } else {
                CollectionMode::Off
            }
        );
        assert_eq!(
            session.ctx.collection_min_headroom(),
            if change { 4096 } else { 128 }
        );
        assert_eq!(
            session.ctx.collection_step_budget(),
            if change { 17 } else { default_budget }
        );
        session.call_export("read").expect("read");
        assert_eq!(session.take_output(), b"1\n");
    }
}

// compiler.md §391 rule 5: an empty global is the control for the exact root count.
// Cost: one small JIT build, one body swap, and one collection.
#[test]
fn empty_globals_hold_no_allocations() {
    let source = SOURCE
        .replace(
            "const kept: Node = new Node(73);",
            "const kept: Node | null = null;",
        )
        .replace("print(`${kept.v}`);", "");
    let mut session = ReloadSession::new_configured(
        &files(&source),
        crate::RunConfig {
            collection: Some((CollectionMode::Off, 128)),
            ..crate::RunConfig::default()
        },
    )
    .expect("session");
    session
        .reload(&files(&format!("\n{source}")))
        .expect("reload");
    session.collect().expect("collection");
    assert_eq!(session.live_allocations(), 0);
}

// compiler.md §392 rules 1, 3, 4: an awaited failure is the control.
// Cost: four small JIT builds, four async runs, and six collections.
#[test]
fn host_collection_returns_unobserved_task_traps() {
    for step in [false, true] {
        for observed in [false, true] {
            let source = format!(
                r#"
class Holder {{ task: Promise<void>; constructor(task: Promise<void>) {{ this.task = task; }} }}
async function fail(): Promise<void> {{ throw new Error("lost"); }}
export async function main(): Promise<void> {{
    const task = fail();
    if ({observed}) {{ try {{ await task; }} catch (e) {{}} }}
    const holder = new Holder(task);
}}
"#
            );
            let mut session = ReloadSession::new_configured(
                &files(&source),
                crate::RunConfig {
                    collection: Some((CollectionMode::Off, 128)),
                    ..crate::RunConfig::default()
                },
            )
            .expect("session");
            session.run_main().expect("async run");
            let result = if step {
                session.collect_step(1).map(|value| assert_eq!(value, 0))
            } else {
                session.collect()
            };
            if observed {
                result.expect("observed failure");
            } else {
                let Err(RunError::Trap(trap)) = result else {
                    panic!("expected collection trap, step={step}");
                };
                assert_eq!(trap.rule, TrapKind::UncaughtException);
                assert_eq!(trap.message, "Error: lost");
                assert_eq!((trap.pos.line, trap.pos.col), (3, 40));
                assert_eq!(session.collect_step(1).expect("next step"), 0);
            }
        }
    }
}

// compiler.md §392 rule 4a: each collection clears the earlier host trap.
// Cost: one small JIT build and three export calls.
#[test]
fn host_collections_clear_earlier_host_traps() {
    let mut session = ReloadSession::new_configured(
        &files("export function fail(): void { throw new Error(\"host\"); }"),
        crate::RunConfig {
            collection: Some((CollectionMode::Off, 128)),
            ..crate::RunConfig::default()
        },
    )
    .expect("session");
    for operation in 0..3 {
        assert!(matches!(
            session.call_export("fail"),
            Err(RunError::Trap(_))
        ));
        match operation {
            0 => session.collect().expect("collection after host trap"),
            1 => assert_eq!(
                session
                    .collect_step(0)
                    .expect("refused step after host trap"),
                -1
            ),
            _ => assert_eq!(session.collect_step(1).expect("step after host trap"), 0),
        }
    }
}

// compiler.md §417 rule 5: two automatic calls and one explicit call give three pauses.
// Cost: one small JIT build, one global Node allocation, no ship build.
#[test]
fn session_reports_three_collection_pauses() {
    let mut session = session();
    assert!(session.set_collection(CollectionMode::EachPoll, 0));
    session.reset_collection_stats();
    for _ in 0..2 {
        session.call_export("read").expect("read");
    }
    session.collect().expect("explicit collection");
    let stats = session.collection_stats();
    assert_eq!(stats.automatic_collections, 2);
    assert_eq!(stats.explicit_collections, 1);
    assert_eq!(stats.pauses, 3);
}
