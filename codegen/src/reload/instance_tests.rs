use super::*;

fn source(body: &str) -> Vec<SourceFile> {
    vec![SourceFile::new("live.ts", body)]
}

// compiler.md §393 rules 1–5: two small JIT generations; no loops.
#[test]
fn generic_instance_reload() {
    let before = "function f<T>(x: T): T { return x; } export function main(): void { print(`${f<i32>(1)}`); }";
    let after = "function f<T>(x: T): T { return x; } export function main(): void { print(`${f<i32>(1)}`); print(`${f<f32>(2)}`); }";
    let mut session = ReloadSession::new(&source(before)).expect("session");
    session.call_main().expect("control");
    assert_eq!(session.take_output(), b"1\n");
    session.reload(&source(after)).expect("new instance");
    session.call_main().expect("edited body");
    let mut fresh = ReloadSession::new(&source(after)).expect("fresh");
    fresh.call_main().expect("fresh body");
    assert_eq!(session.take_output(), fresh.take_output());
}

// compiler.md §393 rule 1: two small JIT generations; no loops.
#[test]
fn promise_instance_reload() {
    let before = "export async function main(): Promise<void> { print(`1`); }";
    let after =
        "export async function main(): Promise<void> { print(`${await Promise.resolve(2)}`); }";
    let mut session = ReloadSession::new(&source(before)).expect("session");
    session.call_main().expect("control");
    while session.async_unfinished() != 0 {
        session.async_step().expect("step");
    }
    assert_eq!(session.take_output(), b"1\n");
    session.reload(&source(after)).expect("new instance");
    session.call_main().expect("edited body");
    while session.async_unfinished() != 0 {
        session.async_step().expect("step");
    }
    assert_eq!(session.take_output(), b"2\n");
}

// compiler.md §393 rules 1a, 4, 5: bounded generations; no script loop.
#[test]
fn instance_slots_survive_absence_and_signature_edits_fail() {
    let before = "function f<T>(x: T): T { return x; } export function main(): void { print(`${f<i32>(1)}`); }";
    let after = before.replace(
        "print(`${f<i32>(1)}`);",
        "print(`${f<i32>(1)}`); print(`${f<f32>(2)}`);",
    );
    let mut session = ReloadSession::new(&source(before)).expect("session");
    session.reload(&source(&after)).expect("add");
    let slots = session.slot_keys.clone();
    let retained = session.table.clone();
    session.reload(&source(before)).expect("remove");
    assert_eq!(session.slot_keys, slots);
    for (key, slot) in &slots {
        if key.contains("f<f32>") {
            assert_eq!(session.table[*slot as usize], retained[*slot as usize]);
        }
    }
    session.reload(&source(&after)).expect("restore");
    assert_eq!(session.slot_keys, slots);
    session.call_main().expect("restored body");
    assert_eq!(session.take_output(), b"1\n2\n");
    let mut signature_session = ReloadSession::new(&source(before)).expect("signature session");
    let changed = before.replace("x: T", "x: T, y: i32 = 0");
    let error = signature_session
        .reload(&source(&changed))
        .expect_err("signature control");
    assert!(
        matches!(error, ReloadError::DeclarationChanged { declaration } if declaration.contains("f<i32>")),
        "instance label"
    );
    session.call_main().expect("refusal preserves code");
    assert_eq!(session.take_output(), b"1\n2\n");
}

// compiler.md §393 rule 3: one retained value and two generations; no script loop.
#[test]
fn retained_plain_function_value_uses_new_instance_body() {
    let before = "function f<T>(x: T): i32 { return 1; } function g(x: i32): i32 { return f<i32>(x); } let saved: (x: i32) => i32 = g; export function main(): void { print(`${saved(0)}`); }";
    let mut session = ReloadSession::new(&source(before)).expect("session");
    session.call_main().expect("control");
    assert_eq!(session.take_output(), b"1\n");
    session
        .reload(&source(&before.replace("return 1", "return 2").replace(
            "print(`${saved(0)}`);",
            "print(`${saved(0)}`); f<f32>(0);",
        )))
        .expect("swap");
    session.call_main().expect("retained value");
    assert_eq!(session.take_output(), b"2\n");
}

// compiler.md §393 rule 6: a new class instance changes the class table and its layout hash.
// Cost: one JIT generation and two checker runs; no script loop.
#[test]
fn generic_class_instance_still_refuses() {
    let before = "class Box<T> { value: T; constructor(value: T) { this.value = value; } } export function main(): void { let b = new Box<i32>(1); print(`${b.value}`); }";
    let mut session = ReloadSession::new(&source(before)).expect("session");
    session.call_main().expect("control");
    assert_eq!(session.take_output(), b"1\n");
    let after = before.replace(
        "print(`${b.value}`);",
        "print(`${b.value}`); let c = new Box<f32>(2); print(`${c.value}`);",
    );
    let error = session.reload(&source(&after)).expect_err("new class");
    assert!(
        matches!(error, ReloadError::DeclarationChanged { declaration } if declaration.contains("class"))
    );
    session.call_main().expect("refusal control");
    assert_eq!(session.take_output(), b"1\n");
}

// compiler.md §393 rule 1a: two small JIT generations; no script loop.
#[test]
fn instance_lambda_escape_facts_allow_a_new_key() {
    let before = "function f<T>(x: T): T { let g = (c: () => T): T => c(); return g(() => x); } export function main(): void { print(`${f<i32>(1)}`); }";
    let after = before.replace(
        "print(`${f<i32>(1)}`);",
        "print(`${f<i32>(1)}`); print(`${f<f32>(2)}`);",
    );
    let mut session = ReloadSession::new(&source(before)).expect("session");
    session.call_main().expect("control");
    assert_eq!(session.take_output(), b"1\n");
    session
        .reload(&source(&after))
        .expect("new lambda instance");
    session.call_main().expect("edited body");
    assert_eq!(session.take_output(), b"1\n2\n");
}

// compiler.md §393 rule 1a: one JIT generation and two checker runs per case.
#[test]
fn instance_lambda_escape_edit_names_the_owner() {
    for (declaration, call, label) in [
        (
            "function f<T>(x: T): void { BODY }",
            "f<i32>(1)",
            "function f<i32>",
        ),
        (
            "class C { m<T>(x: T): void { BODY } }",
            "let c = new C(); c.m<i32>(1)",
            "function C.m<i32>",
        ),
    ] {
        let before = format!("function named(): i32 {{ return 0; }} let saved: () => i32 = named; {} export function main(): void {{ {call}; }}", declaration.replace("BODY", "let run = (cb: () => i32): void => { cb(); }; run(named);"));
        let after = before.replace("{ cb(); }", "{ saved = cb; }");
        let mut session = ReloadSession::new(&source(&before)).expect("session");
        session.reload(&source(&before)).expect("unchanged control");
        let error = session.reload(&source(&after)).expect_err("escape edit");
        assert!(
            matches!(error, ReloadError::DeclarationChanged { declaration } if declaration == label)
        );
    }
}

// compiler.md §393 rule 1a: one JIT generation and nine checker runs; no script loop.
#[test]
fn differing_instances_use_symbol_order() {
    let before = "function f<T>(x: T): T { return x; } export function main(): void { f<i32>(1); f<f32>(2); }";
    let mut session = ReloadSession::new(&source(before)).expect("session");
    let mut keys: Vec<_> = session.instance_signatures.keys().collect();
    keys.sort();
    let expected = format!("function {}", session.instance_signatures[keys[0]].0);
    let after = before.replace("x: T", "x: T, y: i32 = 0");
    for _ in 0..8 {
        let error = session
            .reload(&source(&after))
            .expect_err("both signatures change");
        assert!(
            matches!(error, ReloadError::DeclarationChanged { declaration } if declaration == expected)
        );
    }
    session.reload(&source(before)).expect("unchanged control");
}
