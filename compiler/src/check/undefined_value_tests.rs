//! §450.2: capture/place twins and consumer/operand/destination twins.
//! 252 place cells (252 accepts, including 36 Map.get cells) and 1,508 operand
//! cells (480 accepts). Debug cost is measured by the standalone test.
//! §451: 720 written-local cells, 243 accepted; 29 per reference type,
//! 40 for a type parameter, zero for i32. Standalone debug cost: 1.33 s.
use crate::{check_program, hir, SourceFile};

fn check(source: &str) -> Result<hir::Module, Vec<crate::Diagnostic>> {
    check_program(&[SourceFile::entry("value.ts", source)])
}
#[test]
fn twin_matrix() {
    let start = std::time::Instant::now();
    let mut count = 0;
    let mut accepted = 0;
    for ty in [
        "A",
        "A[]",
        "Map<string, A>",
        "(() => i32)",
        "string",
        "Box<i32>",
    ] {
        let before = accepted;
        for place in 0..7 {
            for position in 0..6 {
                let action = [
                    "a = undefined;",
                    "const r = (a = undefined) === undefined;",
                    "a = b = undefined;",
                    "const r = k > 0 ? undefined : a;",
                    "const r = k > 0 ? a : undefined;",
                    "const r = a ?? undefined;",
                ][position];
                let init = if place == 1 { "map.get(\"x\")" } else { "gu()" };
                let action = match place {
                    3 | 4 => format!("const write = (): void => {{ {action} }}; write();"),
                    6 => format!("const write = (): void => {{ {action} }}; const before = a === undefined; write();"),
                    5 => format!("for (let i: i32 = 0; i < 1; i += 1) {{ {action} }}"),
                    _ => action.to_string(),
                };
                let (param, local) = if place == 2 || place == 4 {
                    (format!("a?: {ty}"), String::new())
                } else {
                    (String::new(), format!("let a = {init};"))
                };
                let source = format!("interface I {{ get(): i32; }} class A {{ x: i32 = 1; }} class Box<T> {{ x: i32 = 1; }} class Impl implements I {{ get(): i32 {{ return 1; }} }} function gu(): {ty} | undefined {{ return undefined; }} function f({param}): void {{ const k: i32 = 1; const map = new Map<string, {ty}>(); {local} let b = gu(); {action} }} export function main(): void {{ f(); }}");
                let twin = source
                    .replace(&format!("a?: {ty}"), &format!("a: {ty} | null"))
                    .replace("f();", "f(null);");
                // Only an optional parameter requires the explicit twin argument.
                let twin = if param.is_empty() {
                    source.clone()
                } else {
                    twin
                };
                let twin = twin.replace("undefined", "null");
                check(&source.replace(&action, ""))
                    .unwrap_or_else(|e| panic!("prelude {ty}: {e:?}"));
                let original = check(&source);
                let other = check(&twin);
                // §195: Map.get has a fixed undefined spelling; substitution
                // cannot construct a null-spelled builtin result.
                if place == 1 {
                    assert!(
                        original.is_ok(),
                        "Map.get {ty}/{position}: {:?}",
                        original.err()
                    );
                    accepted += 1;
                    count += 1;
                    continue;
                }
                assert_eq!(
                    original.is_ok(),
                    other.is_ok(),
                    "{ty}/{place}/{position}: {:?} / {:?}",
                    original.as_ref().err(),
                    other.as_ref().err()
                );
                if original.is_ok() && other.is_ok() {
                    accepted += 1;
                }
                count += 1;
            }
        }
        assert_eq!(accepted - before, 42, "accepted {ty}");
    }
    assert_eq!(count, 252);
    assert_eq!(accepted, 252);
    eprintln!("§450: {count} twin cells, {:?}", start.elapsed());
}
#[test]
fn writes_establish_null_facts_and_value_writes_clear_them() {
    for param in [false, true] {
        for absence in ["undefined", "null"] {
            for (write, accepts) in [
                (format!("a = {absence};"), false),
                (format!("a = {absence}; a = new A();"), true),
                (format!("if (k > 0) {{ a = {absence}; }}"), false),
            ] {
                let parameter = if param {
                    if absence == "undefined" {
                        "a?: A"
                    } else {
                        "a: A | null"
                    }
                } else {
                    ""
                };
                let local = if param { "" } else { "let a = gu();" };
                let source = format!("class A {{ x: i32 = 1; }} function gu(): A | {absence} {{ return {absence}; }} function f({parameter}): void {{ const k: i32 = 1; {local} {write} print(`${{a.x}}`); }}");
                let result = check(&source);
                assert_eq!(
                    result.is_ok(),
                    accepts,
                    "{source}: {:?}",
                    result.as_ref().err()
                );
                if let Err(errors) = result {
                    assert_eq!(errors[0].code.to_string(), "S011");
                }
            }
        }
    }
}

#[test]
fn other_positions_keep_their_exact_text() {
    let token = "`undefined` is legal only as a result `T | undefined`, as a result `void`, in an absence comparison, as an argument at an optional parameter position, and as a value of a `T | undefined` type";
    for (source, message) in [
        ("function f(): void { let a = undefined; }", token),
        ("function f(): void { const a = [undefined]; }", token),
        ("function f(n?: i32): void { n = undefined; }", "the optional parameter `n` becomes absent only when a call omits its argument; assign a value, or test it with `n === undefined`"),
    ] {
        let errors = check(source).unwrap_err();
        assert_eq!(errors[0].code.to_string(), "S012");
        assert_eq!(errors[0].message, message);
    }
    let errors =
        check("class A {} function req(a: A): void {} function f(): void { req(undefined); }")
            .unwrap_err();
    assert_eq!(errors[0].code.to_string(), "S012");
    assert_eq!(errors[0].message, token);
}

#[test]
fn assignment_results_have_the_place_type() {
    let errors = check("class A {} function gu(): A | undefined { return undefined; } function f(): void { let a = gu(); const r = (a = undefined); }").unwrap_err();
    assert_eq!(
        errors[0].message,
        "cannot infer a type from `undefined`; annotate the declaration"
    );
    let source = "class A {} function gu(): A | undefined { return undefined; } function gs(): string | undefined { return undefined; } function f(): void { let a = gu(); let s = gs(); a = s = undefined; }";
    assert!(check(source).is_err());
}

#[test]
fn nonnullable_peer_and_generic_fallback() {
    for action in [
        "const a = k > 0 ? undefined : mk();",
        "const a = k > 0 ? mk() : undefined;",
        "opt(k > 0 ? undefined : mk());",
    ] {
        let source = format!("class A {{}} function mk(): A {{ return new A(); }} function opt(a?: A): void {{}} function f(k: i32): void {{ {action} }}");
        check(&source).unwrap();
        check(
            &source
                .replace("a?: A", "a: A | null")
                .replace("undefined", "null"),
        )
        .unwrap();
    }
    check("function g<T>(xs?: T[]): void { const ys = xs ?? undefined; }").unwrap();
}

#[test]
fn body_twins_and_comparison_control() {
    assert!(!same_verdict(
        check("const x = undefined;").is_ok(),
        check("const x = 1;").is_ok()
    ));
    let prefix = "class A {} function gu(): A | undefined { return undefined; } ";
    for body in [
        "function f(): void { let a = gu(); a = undefined; }",
        "const f = (): void => { let a = gu(); a = undefined; };",
        "class C { f: () => void = (): void => { let a = gu(); a = undefined; }; }",
        "function f(a?: A, n: i32 = (a = undefined) === undefined ? 1 : 2): void {}",
        "class C { m(): void { let a = gu(); a = undefined; } }",
        "class C { constructor() { let a = gu(); a = undefined; } }",
        "function f(c: boolean): void { let a = gu(); let b = gu(); c ? (a = undefined) : (b = undefined); }",
    ] {
        let source = format!("{prefix}{body}");
        let twin = source.replace("a?: A", "a: A | null").replace("undefined", "null");
        check(&source).unwrap();
        check(&twin).unwrap();
    }
    assert!(check("function f(): void { const a = undefined; }").is_err());
    assert!(check("function f(): void { const a = 1; }").is_ok());
}

#[test]
fn symbolic_peers_keep_the_parameter_identity() {
    check("function g<T>(xs?: T[]): void { const ys = xs ?? undefined; }").unwrap();
    check("function gu<T>(): T[] | undefined { return undefined; } function g<T>(xs: T[], k: i32): T[] | undefined { let ys = gu<T>(); ys = k > 0 ? undefined : xs; return k > 0 ? xs : undefined; }").unwrap();
    for bound in ["", " extends A"] {
        let source = format!("class A {{ x: i32 = 1; }} class M<V{bound}> {{ m: Map<string, V> = new Map<string, V>(); two(k: string): V | undefined {{ return k.length > 0 ? undefined : this.m.get(k); }} }}");
        check(&source).unwrap();
    }
}

#[test]
fn optional_chain_fallback_preserves_undefined_spelling() {
    check("class A { xs: A[] = []; } function f(a?: A): A[] | undefined { return a?.xs ?? undefined; }").unwrap();
}

/// §450.2: axes generate cells; incompatible syntax/type pairs are omitted.
#[test]
fn consumer_operand_type_and_destination_axes() {
    let start = std::time::Instant::now();
    let mut count = 0;
    let mut accepted = 0;
    for (ty, bound) in [
        ("A", ""),
        ("A[]", ""),
        ("Map<string, A>", ""),
        ("(() => i32)", ""),
        ("string", ""),
        ("Box<i32>", ""),
        ("V[]", ""),
        ("V", ""),
        ("V", " extends A"),
        ("Map<string, V>", ""),
        ("Box<V>", ""),
        ("(() => V)", ""),
        ("i32", ""),
        ("A | null", ""),
    ] {
        let scalar = ty == "i32";
        let null_peer = ty == "A | null";
        let nullable = if null_peer {
            ty.to_string()
        } else {
            format!("{ty} | undefined")
        };
        let null_type = if null_peer {
            ty.to_string()
        } else {
            format!("{ty} | null")
        };
        let helpers = if scalar {
            String::new()
        } else {
            format!("gu(): {nullable} {{ return {}; }} opt(a?: {ty}): void {{}} nul(a: {null_type}): void {{}}", if null_peer { "null" } else { "undefined" })
        };
        let helpers = if ty == "V" || null_peer {
            helpers.replace(&format!("opt(a?: {ty}): void {{}}"), "")
        } else {
            helpers
        };
        let prefix = format!("class A {{ x: i32 = 1; }} class Box<W> {{ x: i32 = 1; }} class H<W> {{ v: W | null = null; }} class M<V{bound}> {{ {helpers} get(x: {ty}): {ty} {{ return x; }} req(a: {ty}): void {{}} ");
        let setup = if scalar {
            String::new()
        } else {
            "let u = this.gu();".into()
        };
        let prelude = format!("{prefix} f(x: {ty}, c: boolean): void {{ {setup} }} }}");
        check(&prelude).unwrap_or_else(|e| panic!("prelude {ty}/{bound}: {e:?}"));
        let before = accepted;
        let mut programs = std::collections::HashSet::new();
        for form in 0..9 {
            let peer = match form {
                0 => "x",
                1 => "this.get(x)",
                2 if ty == "A" => "new A()",
                3 if ty == "string" => "\"one\"",
                4 if ty == "string" => "`one`",
                5 if scalar => "1",
                6 if ty == "A[]" => "[new A()]",
                7 => "c ? x : x",
                8 => "(x = x)",
                _ => continue,
            };
            for consumer in 0..4 {
                if scalar && consumer >= 2 {
                    continue;
                }
                if consumer >= 2 && form != 0 {
                    continue;
                }
                for destination in 0..11 {
                    if destination == 7 && (ty == "V" || null_peer) {
                        continue;
                    }
                    let expr = match consumer {
                        0 => format!("c ? undefined : ({peer})"),
                        1 => format!("c ? ({peer}) : undefined"),
                        2 => "(u = undefined)".into(),
                        _ => "u ?? undefined".into(),
                    };
                    let result = match destination {
                        4 => nullable.clone(),
                        5 => null_type.clone(),
                        6 => ty.into(),
                        _ => "void".into(),
                    };
                    // Value types cannot have nullable declarations (§195).
                    if scalar && matches!(destination, 1 | 2 | 4 | 5 | 7 | 8 | 10) {
                        continue;
                    }
                    let action = match destination {
                        0 => format!("const r = {expr};"),
                        1 => format!("u = {expr};"),
                        2 => format!("let r: {null_type} = {expr};"),
                        3 => format!("const r: {ty} = {expr};"),
                        4..=6 => format!("return {expr};"),
                        7 => format!("this.opt({expr});"),
                        8 => format!("this.nul({expr});"),
                        9 => format!("this.req({expr});"),
                        _ => format!(
                            "const h = new H<{}>(); h.v = {expr};",
                            if null_peer { "A" } else { ty }
                        ),
                    };
                    let argument = match ty {
                        "A[]" | "V[]" => "[new A()]",
                        "Map<string, A>" | "Map<string, V>" => "new Map<string, A>()",
                        "(() => i32)" => "(): i32 => 1",
                        "(() => V)" => "(): A => new A()",
                        "string" => "\"one\"",
                        "Box<i32>" => "new Box<i32>()",
                        "Box<V>" => "new Box<A>()",
                        "i32" => "1",
                        _ => "new A()",
                    };
                    let source = format!("{prefix} f(x: {ty}, c: boolean): {result} {{ {setup} {action} }} }} export function main(): void {{ const m = new M<A>(); m.f({argument}, true); m.f({argument}, false); }}");
                    if !programs.insert(source.clone()) {
                        continue;
                    }
                    if let Ok(dir) = std::env::var("SUBSCRIPT_450_MATRIX") {
                        std::fs::create_dir_all(&dir).unwrap();
                        std::fs::write(
                            std::path::Path::new(&dir).join(format!("cell-{count}.ts")),
                            &source,
                        )
                        .unwrap();
                    }
                    let twin = source
                        .replace(&format!("a?: {ty}"), &format!("a: {null_type}"))
                        .replace("undefined", "null");
                    let original = check(&source);
                    let other = check(&twin);
                    accepted += usize::from(original.is_ok());
                    let rule = if scalar || null_peer {
                        Some((
                            6,
                            if null_peer && consumer != 2 {
                                "S011"
                            } else {
                                "S100"
                            },
                        ))
                    } else if consumer == 2 && destination == 0 {
                        Some((5, "S100"))
                    } else if matches!(destination, 2 | 3 | 5 | 6 | 8 | 9 | 10) {
                        Some((
                            5,
                            if matches!(destination, 3 | 6 | 9) {
                                if ty == "A"
                                    || ty == "V"
                                    || ty.starts_with("Map<")
                                    || ty.starts_with("Box<")
                                {
                                    "S005"
                                } else {
                                    "S100"
                                }
                            } else {
                                "S012"
                            },
                        ))
                    } else {
                        None
                    };
                    if let Some((rule, code)) = rule {
                        let errors = original.unwrap_err();
                        assert_eq!(
                            errors[0].code.to_string(),
                            code,
                            "§450 rule {rule}: {ty}/{form}/{consumer}/{destination}: {errors:?}"
                        );
                    } else {
                        assert!(
                            same_verdict(original.is_ok(), other.is_ok()),
                            "{ty}/{form}/{consumer}/{destination}: {original:?} / {other:?}"
                        );
                    }
                    count += 1;
                }
            }
        }
        let expected = match ty {
            "A" | "A[]" => 47,
            "string" => 55,
            "V" => 29,
            "i32" | "A | null" => 0,
            _ => 39,
        };
        assert_eq!(accepted - before, expected, "accepted {ty}/{bound}");
        eprintln!("§450 type {ty}/{bound}: {} accepted", accepted - before);
    }
    assert_eq!(count, 1508);
    assert_eq!(accepted, 480);
    eprintln!(
        "§450 axes: {count} cells, {accepted} accepted, in {:?}",
        start.elapsed()
    );
}

#[test]
fn undefined_diagnostics_preserve_user_names() {
    let errors = check("class A { x: i32 = 1; } function gu(): A | undefined { return undefined; } function f(): void { let nullItem = gu(); nullItem = undefined; let b = nullItem; b = new A(); }").unwrap_err();
    assert!(
        errors.iter().any(|d| d.message.contains("`nullItem`")),
        "{errors:?}"
    );
    assert!(errors.iter().all(|d| !d.message.contains("undefinedItem")));
    for expr in ["c ? undefined : 1.5", "c ? 1.5 : undefined"] {
        let errors = check(&format!(
            "function f(c: boolean): void {{ const x = {expr}; }}"
        ))
        .unwrap_err();
        assert_eq!(
            errors[0].message,
            "conditional branches have no common type: `undefined` and `f64`"
        );
    }
}

fn same_verdict(left: bool, right: bool) -> bool {
    left == right
}

#[test]
fn narrowed_reads_keep_the_declared_spelling() {
    for action in [
        "let best = gu(); best = undefined; const xs: A[] = [new A()]; xs.forEach((v: A): void => { best = v; }); if (best !== undefined) { print(best.x); }",
        "const map = new Map<string, A>(); let best = map.get(\"k\"); if (best === undefined) { const xs: A[] = [new A()]; xs.forEach((v: A): void => { best = v; }); if (best !== undefined) { print(best.x); } }",
    ] {
        let errors = check(&format!("class A {{ x: i32 = 7; }} function gu(): A | undefined {{ return undefined; }} function f(): void {{ {action} }}")).unwrap_err();
        assert!(errors.iter().any(|d| d.message.contains("keeps the undefined fact")), "{errors:?}");
        assert!(errors.iter().all(|d| !d.message.contains("before the null test") && !d.message.contains("null as T | null")));
    }
}

#[test]
fn discarded_conditionals_accept_absence_leaves() {
    for peer in ["foo()", "xs.push(1)", "undefined"] {
        for expr in [
            format!("c ? {peer} : undefined"),
            format!("c ? undefined : {peer}"),
        ] {
            check(&format!("function foo(): void {{}} function f(c: boolean): void {{ const xs: i32[] = []; {expr}; }}")).unwrap();
        }
    }
}

#[test]
fn scalar_conditional_uses_the_twin_rejection_site() {
    for peer in ["1", "true", "E.One", "new Date()"] {
        for expr in [
            format!("c ? {peer} : undefined"),
            format!("c ? undefined : {peer}"),
        ] {
            let source =
                format!("enum E {{ One }} function f(c: boolean): void {{ const r = {expr}; }}");
            let errors = check(&source).unwrap_err();
            let twin = check(&source.replace("undefined", "null")).unwrap_err();
            assert_eq!(errors[0].code, twin[0].code, "{source}");
            assert_eq!(errors[0].divergence, twin[0].divergence, "{source}");
            assert_eq!(errors[0].example, twin[0].example, "{source}");
            assert_eq!(errors[0].rule, twin[0].rule, "{source}");
            assert_eq!(errors[0].note, twin[0].note, "{source}");
            assert_eq!(errors[0].resolution, twin[0].resolution, "{source}");
        }
    }
}

#[test]
fn null_copy_uses_the_innermost_owner() {
    let errors = check("class A {} function gn(): A | null { return null; } function f(c: boolean): void { const map = new Map<string, A>(); let a = map.get(\"k\"); if (c) { let a = gn(); a = null; let b = a; b = new A(); } }").unwrap_err();
    assert!(
        errors.iter().any(|d| d
            .message
            .contains("infers `null` for `b` after the null store")),
        "{errors:?}"
    );
}

#[test]
fn scalar_optional_chain_fallback_names_nullish_operator() {
    let errors =
        check("class A { x: i32 = 7; } function f(a?: A): void { const r = a?.x ?? undefined; }")
            .unwrap_err();
    assert!(
        errors
            .iter()
            .any(|d| d.message.contains("`??` operands have no common type")),
        "{errors:?}"
    );
    assert!(errors
        .iter()
        .all(|d| !d.message.contains("conditional branches")));
}

// §451: 720 cells, 243 accepted (29 per reference type, 40 for T, zero i32).
// Debug cost: 1.33 s for the standalone test.
#[test]
fn written_local_twins() {
    let mut total = 0;
    let mut counts = Vec::new();
    for (ty, value, member) in [
        ("A", "new A()", "a.x"),
        ("A[]", "[new A()]", "a.length"),
        ("Map<string, A>", "new Map<string, A>()", "a.size"),
        ("Set<A>", "new Set<A>()", "a.size"),
        ("(() => i32)", "(): i32 => 7", "a()"),
        ("string", "\"hello\"", "a.length"),
        ("Box<i32>", "new Box<i32>()", "a.x"),
        ("T", "value", "a === value"),
        ("i32", "7", "a + 1"),
    ] {
        let prefix = format!("class A {{ x: i32 = 7; }} class Box<T> {{ x: i32 = 7; }} class Test<T> {{ mk(value: T): {ty} {{ return {value}; }} gu(): {ty} | undefined {{ return undefined; }} gn(): {ty} | null {{ return null; }} f(value: T, c: boolean): void {{");
        let prefix = if ty == "i32" {
            prefix
                .replace("i32 | undefined { return undefined; }", "i32 { return 7; }")
                .replace("i32 | null { return null; }", "i32 { return 7; }")
        } else {
            prefix
        };
        check(&format!("{prefix} }} }}")).unwrap();
        let mut accepted = 0;
        for binding in ["let", "const"] {
            for (index, initializer) in [
                "",
                " = undefined",
                " = this.mk(value)",
                " = this.gu()",
                " = this.gn()",
                " = null",
                " = c ? undefined : this.mk(value)",
                " = this.gu() ?? undefined",
            ]
            .iter()
            .enumerate()
            {
                for action in [
                    format!("const read = {member};"),
                    format!("if (a !== undefined) {{ const read = {member}; }}"),
                    "a = this.mk(value);".into(),
                    "a = undefined;".into(),
                    "const write = (): void => { a = this.mk(value); };".into(),
                ] {
                    let source = format!(
                        "{prefix} {binding} a: {ty} | undefined{initializer}; {action} }} }}"
                    );
                    let result = check(&source);
                    let twin_source = source.replace("undefined", "null");
                    let twin = check(&twin_source);
                    if index != 0 && index != 4 && index != 5 {
                        assert_eq!(
                            result.is_ok(),
                            twin.is_ok(),
                            "{source}\n{result:?}\n{twin:?}"
                        );
                    }
                    if ty != "i32" && (index == 4 || index == 5) {
                        assert!(
                            result
                                .as_ref()
                                .unwrap_err()
                                .iter()
                                .any(|d| d.code.as_str() == "S012"),
                            "§451 rule 4: {source}"
                        );
                    }
                    if ty == "i32" {
                        let code = if binding == "const" && index == 0 {
                            "S100"
                        } else {
                            "S011"
                        };
                        assert!(
                            result
                                .as_ref()
                                .unwrap_err()
                                .iter()
                                .any(|d| d.code.as_str() == code),
                            "§451 rule 2 (rule 5 const syntax first): {source}"
                        );
                    }
                    if ty != "i32" && index == 0 {
                        let expected = if binding == "const"
                            || (ty == "(() => i32)" && action.starts_with("const read"))
                        {
                            Some("S100")
                        } else if ty != "T" && action.starts_with("const read") {
                            Some("S011")
                        } else {
                            None
                        };
                        if let Some(code) = expected {
                            assert!(
                                result
                                    .as_ref()
                                    .unwrap_err()
                                    .iter()
                                    .any(|d| d.code.as_str() == code),
                                "§451 rule 5: {source}"
                            );
                        } else {
                            assert!(result.is_ok(), "§451 rule 5: {source}");
                        }
                    }
                    accepted += usize::from(result.is_ok());
                    total += 1;
                }
            }
        }
        counts.push(accepted);
    }
    assert_eq!(total, 720);
    assert_eq!(counts, [29, 29, 29, 29, 29, 29, 29, 40, 0]);
    assert_ne!(
        check("function f(): void { let a: string | undefined; const read = a === undefined; }")
            .is_ok(),
        check("function f(): void { let a: string | null; const read = a === null; }").is_ok()
    );
}

#[test]
fn written_local_implicit_initializer_control() {
    check("class A {} function f(): void { let a: A | undefined; const read = a === undefined; }")
        .unwrap();
    let errors =
        check("class A {} function f(): void { let a: A | null; const read = a === null; }")
            .unwrap_err();
    assert!(errors.iter().any(|d| d.code.as_str() == "S100"));
}

#[test]
fn written_local_no_initializer_fact_control() {
    let body = "class A { x: i32 = 7; } function f(): void { const xs = [new A()]; let found: A | undefined; xs.forEach((v: A): void => { found = v; }); if (found !== undefined) { const read = found.x; } }";
    check(body).unwrap();
    let errors = check(&body.replace(
        "let found: A | undefined;",
        "let found: A | undefined = undefined;",
    ))
    .unwrap_err();
    assert!(errors.iter().any(|d| d.code.as_str() == "S011"));
}

#[test]
fn written_local_other_positions() {
    let message = "`T | undefined` is legal only as the result type of a function declaration or a class method, and as the type of a local";
    for form in [
        "function f(a: A | undefined): void {}",
        "class C { a: A | undefined; }",
        "let g: A | undefined = undefined;",
        "function f(): void { const a = new Box<A | undefined>(); }",
        "type U = A | undefined;",
        "function f(a: () => A | undefined): void {}",
        "function f(): void { const a = (): A | undefined => undefined; }",
        "async function f(): Promise<A | undefined> { return undefined; }",
        "function* f(): Generator<A | undefined> { yield undefined; }",
    ] {
        let errors = check(&format!("class A {{}} class Box<T> {{}} {form}")).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|d| d.code.as_str() == "S012" && d.message == message),
            "{form}: {errors:?}"
        );
    }
    for (form, code, text) in [
        ("let a: A | null | undefined;", "S011", "`T | null | undefined` has no representation; a nullable type has one absence spelling, `null` or `undefined`"),
        ("let a: undefined;", "S012", "`undefined` is legal only in `T | undefined`, the result type of a function declaration or a class method, or the type of a local"),
    ] {
        let errors = check(&format!("class A {{}} function f(): void {{ {form} }}")).unwrap_err();
        assert!(errors.iter().any(|d| d.code.as_str() == code && d.message == text), "{form}: {errors:?}");
    }
}

#[test]
fn written_local_diagnostic_controls() {
    let pre = "class A { x: i32 = 7; } function mk(): A { return new A(); } ";
    for (body, code, text) in [
        (
            "let n: i32 | undefined = undefined;",
            "S011",
            "is not a reference type union",
        ),
        ("let n: i32 | null = null;", "S011", "is none of these"),
        (
            "let a: A | undefined = true ? null : mk();",
            "S012",
            "do not convert to each other",
        ),
    ] {
        let errors = check(&format!("{pre} function f(): void {{ {body} }}")).unwrap_err();
        assert_eq!(errors.len(), 1, "{body}: {errors:?}");
        assert_eq!(errors[0].code.as_str(), code);
        assert!(errors[0].message.contains(text), "{errors:?}");
    }
    for absence in ["undefined", "null"] {
        let body = format!("{pre} function f(): void {{ for (let a: A | {absence} = mk(); a !== {absence}; a = {absence}) {{ const read = a.x; }} }}");
        let errors = check(&body).unwrap_err();
        assert!(
            errors.iter().all(|d| d.code.as_str() == "S011"),
            "{errors:?}"
        );
        assert!(
            errors.iter().any(|d| d.message.contains(&format!(
                "may be {absence} at the loop head: this store can set it to {absence}"
            ))),
            "{errors:?}"
        );
        let body = format!("{pre} function f(): void {{ let a: A | {absence} = mk(); while (true) {{ const read = a.x; a = {absence}; }} }}");
        let errors = check(&body).unwrap_err();
        assert!(
            errors.iter().any(|d| d
                .note
                .is_some_and(|note| note.contains(&format!("test the value for {absence} again")))),
            "{errors:?}"
        );
    }
}
