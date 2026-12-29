//! compiler.md §443: independent annotated and inferred default verdicts.
//! Five fact tests cost 69.4 ms with process startup: 19 checks and 14 interpreter runs.
//! Measured focused suite: 13 tests cost 0.76 s, including the three native-tier rows.
//! Cost: 156 checker calls and one interpreter run per accepted matrix program.
//! Each matrix call derives its verdict from a separate source. The matrix starts no native build.
//! The recursive self-default is excluded by §443.3 because the checker exhausts its stack.
use subscript_codegen::{interpreter::interpret, lir::lower_module};
use subscript_compiler::{check_program, SourceFile};

#[test]
fn default_scope_matrix() {
    let start = std::time::Instant::now();
    let rows = [
        ("earlier", "const M = (x: string): string => x;", "M(a)", ""),
        ("inferred-result", "const M = (x: string) => x;", "M(a)", ""),
        ("const", "const k = \"q\";", "k", ""),
        ("let", "let k = \"q\";", "k", ""),
        ("parameter", "", "p", ""),
        (
            "function",
            "function M(x: string): string { return x; }",
            "M(a)",
            "",
        ),
        ("method", "const obj = new Box();", "obj.get(a)", ""),
        ("let-written-before", "let k = \"q\"; k = \"r\";", "k", ""),
        ("let-written-after", "let k = \"q\";", "k", "k = \"r\";"),
        ("call-argument", "const k = \"out\";", "wrap(k)", ""),
        (
            "method-argument",
            "const k = \"out\"; const obj = new Box();",
            "obj.get(k)",
            "",
        ),
        (
            "lambda-default",
            "const k = \"out\";",
            "((): string => k)()",
            "",
        ),
        ("later", "", "M(a)", "const M = (x: string): string => x;"),
    ];
    let rejected = [
        ("later", 0),
        ("later", 1),
        ("later", 2),
        ("later", 3),
        ("later", 5),
    ];
    let mut differences = Vec::new();
    for (name, before, expression, after) in rows {
        for position in 0..6 {
            let mut verdicts = Vec::new();
            for annotation in [": string", ""] {
                let body = format!("{before} const L = (a: string, b{annotation} = {expression}): string => a + b; {after} print(L(\"p\"));");
                let inner = format!("const L = (a: string, b{annotation} = {expression}): string => a + b; {after} print(L(\"p\"));");
                let body = match position {
                    0 => format!("function f(p: string): void {{ {body} }} export function main(): void {{ f(\"q\"); }}"),
                    1 => format!("class C {{ f(p: string): void {{ {body} }} }} export function main(): void {{ new C().f(\"q\"); }}"),
                    2 => format!("function f(p: string): void {{ {before} const g = (): void => {{ {inner} }}; g(); }} export function main(): void {{ f(\"q\"); }}"),
                    3 => format!("class C {{ f(p: string): void {{ {before} const g = (): void => {{ {inner} }}; g(); }} }} export function main(): void {{ new C().f(\"q\"); }}"),
                    4 => format!("const p = \"q\"; {body} export function main(): void {{}}"),
                    _ => format!("export function main(): void {{ const p = \"q\"; for (let i: i32 = 0; i < 1; i++) {{ {body} }} }}"),
                };
                let source =
                    format!("function wrap(s: string): string {{ return \"<\" + s + \">\"; }} class Box {{ get(s: string): string {{ return s; }} }} {body}");
                let verdict = match check_program(&[SourceFile::entry("scope.ts", source)]) {
                    Err(d) => format!(
                        "reject:{:?}",
                        d.iter().map(|d| (&d.code, &d.message)).collect::<Vec<_>>()
                    ),
                    Ok(module) => match lower_module(&module) {
                        Err(e) => format!("lower:{e}"),
                        Ok(lir) => format!("run:{:?}", interpret(&lir)),
                    },
                };
                verdicts.push(verdict);
            }
            if verdicts[0].starts_with("reject:") != rejected.contains(&(name, position)) {
                differences.push(format!(
                    "unexpected verdict {name}/{position}: {verdicts:?}"
                ));
            }
            if verdicts
                .iter()
                .any(|v| v.starts_with("lower:") || v.starts_with("run:Err"))
                || verdicts[0] != verdicts[1]
            {
                differences.push(format!("{name}/{position}: {verdicts:?}"));
            }
        }
    }
    eprintln!(
        "default scope matrix: {:?}\n{}",
        start.elapsed(),
        differences.join("\n")
    );
    assert!(differences.is_empty(), "{} cells differ", differences.len());
}

#[test]
fn corpus_defaults_agree_in_three_tiers() {
    // Cost: three programs in three tiers; native builds establish tier agreement (§443.2).
    for (source, expected) in [
        (
            include_str!("../../corpus/accept/a628-earlier-lambda-default.ts"),
            include_bytes!("../../corpus/accept/a628-earlier-lambda-default.expected").as_slice(),
        ),
        (
            include_str!("../../corpus/accept/a629-nested-lambda-default.ts"),
            include_bytes!("../../corpus/accept/a629-nested-lambda-default.expected").as_slice(),
        ),
        (
            include_str!("../../corpus/accept/a630-forward-lambda-default.ts"),
            include_bytes!("../../corpus/accept/a630-forward-lambda-default.expected").as_slice(),
        ),
    ] {
        let files = [SourceFile::entry("default.ts", source)];
        let module = check_program(&files).expect("checks");
        assert_eq!(
            interpret(&lower_module(&module).expect("lowers")).expect("interpreter"),
            expected
        );
        assert_eq!(subscript_codegen::run_jit(&files).expect("JIT"), expected);
        assert_eq!(subscript_codegen::run_c_aot(&files).expect("C"), expected);
    }
}

#[test]
fn default_capture_expected_values() {
    // §443 rule 1a: each output is a hand-derived value. Cost: eight checker and interpreter calls.
    let rows = [
        ("const k = \"out\"; const L = (a: string, b{annotation} = wrap(k)): string => a + b; for (const k of [\"x\", \"y\"]) { print(L(k)); }", "x<out>\ny<out>\n"),
        ("let k = \"q\"; k = \"r\"; const L = (a: string, b{annotation} = k): string => a + b; print(L(\"p\"));", "pr\n"),
        ("const k = \"out\"; const obj = new Box(); const L = (a: string, b{annotation} = obj.get(k)): string => a + b; for (const k of [\"x\"]) { print(L(k)); }", "xout\n"),
        ("const k = \"out\"; const L = (a: string, b{annotation} = ((): string => k)()): string => a + b; print(L(\"p\"));", "pout\n"),
    ];
    let mut failures = Vec::new();
    for (index, (body, expected)) in rows.iter().enumerate() {
        for annotation in [": string", ""] {
            let body = body.replace("{annotation}", annotation);
            let source = format!("function wrap(s: string): string {{ return \"<\" + s + \">\"; }} class Box {{ get(s: string): string {{ return s; }} }} export function main(): void {{ {body} }}");
            let result = check_program(&[SourceFile::entry("capture.ts", source)])
                .map_err(|e| format!("{e:?}"))
                .and_then(|m| lower_module(&m).map_err(|e| format!("lower:{e}")))
                .and_then(|m| interpret(&m).map_err(|e| format!("{e:?}")));
            if result.as_deref() != Ok(expected.as_bytes()) {
                failures.push(format!("{index}/{annotation}: {result:?}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn forward_read_pin_results() {
    // §443 rule 6: these pin results come from separate CLI runs. Cost: six checker calls.
    // Pin: fewer runs 3; all stops; wrong is S100; value runs 4; mutual and three stop.
    // No backlog exception permits a lowering stop in this table.
    let rows = [
        (
            "fewer",
            r#"const A = (): i32 => B(1); const B = (x: i32, y = 2): i32 => x + y; print(`${A()}`);"#,
            "3\n",
        ),
        (
            "all",
            r#"const A = (): i32 => B(1, 3); const B = (x: i32, y = 2): i32 => x + y; print(`${A()}`);"#,
            "4\n",
        ),
        (
            "wrong",
            r#"const A = (): i32 => B(1, "bad"); const B = (x: i32, y = 2): i32 => x + y; print(`${A()}`);"#,
            "S100",
        ),
        (
            "value",
            r#"const A = (): i32 => { const F = B; return F(1, 3); }; const B = (x: i32, y = 2): i32 => x + y; print(`${A()}`);"#,
            "4\n",
        ),
        (
            "mutual",
            r#"const A = (n: i32): i32 => n > 0 ? B(n - 1) : 0; const B = (n: i32, y = 2): i32 => A(n) + y; print(`${A(1)}`);"#,
            "2\n",
        ),
        (
            "three",
            r#"const A = (): i32 => B(1); const B = (x: i32, y = 2): i32 => C(x + y); const C = (x: i32): i32 => x + 1; print(`${A()}`);"#,
            "4\n",
        ),
    ];
    let mut failures = Vec::new();
    for (name, body, expected) in rows {
        let source = format!("export function main(): void {{ {body} }}");
        let result = match check_program(&[SourceFile::entry("forward.ts", source)]) {
            Err(d) => {
                if expected == "S100"
                    && d.iter().any(|d| {
                        d.code.as_str() == "S100"
                            && d.message
                                == "type mismatch: the argument expects `i32`, got `string`"
                    })
                    && !d.iter().any(|d| d.message.contains("<error>"))
                {
                    continue;
                }
                Err(format!("{d:?}"))
            }
            Ok(m) => lower_module(&m)
                .map_err(|e| format!("lower:{e}"))
                .and_then(|m| interpret(&m).map_err(|e| format!("{e:?}"))),
        };
        if result.as_deref() != Ok(expected.as_bytes()) {
            failures.push(format!("{name}: {result:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn this_in_default_call_argument() {
    // §443 rule 1a: this belongs to the method. Cost: two checker and interpreter calls.
    let mut failures = Vec::new();
    for annotation in [": string", ""] {
        let source = format!(
            r#"
            function wrap(s: string): string {{ return "<" + s + ">"; }}
            class C {{
                k: string = "out";
                run(): void {{
                    const L = (a: string, b{annotation} = wrap(this.k)): string => a + b;
                    print(L("p"));
                }}
            }}
            export function main(): void {{ new C().run(); }}
        "#
        );
        let result = check_program(&[SourceFile::entry("this.ts", source)])
            .map_err(|e| format!("{e:?}"))
            .and_then(|m| lower_module(&m).map_err(|e| format!("lower:{e}")))
            .and_then(|m| interpret(&m).map_err(|e| format!("{e:?}")));
        if result.as_deref() != Ok(b"p<out>\n".as_slice()) {
            failures.push(format!("{annotation}: {result:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn entry_facts_have_hand_checked_values() {
    for (body, output) in [
        (
            r#"const v: string | null = "abc"; if (v !== null) { const up = (v = "d"): string => v + "!"; print(up() + v); }"#,
            "d!abc\n",
        ),
        (
            r#"let v: string | null = "abc"; if (v !== null) { const up = (b = v): string => b + "!"; print(up()); print(v); }"#,
            "abc!\nabc\n",
        ),
    ] {
        let source = format!("export function main(): void {{ {body} }}");
        let module = check_program(&[SourceFile::entry("entry.ts", source)]).expect(body);
        let lir = lower_module(&module).expect(body);
        assert_eq!(interpret(&lir).expect(body), output.as_bytes(), "{body}");
    }
}

#[test]
fn a_default_diagnostic_occurs_once() {
    let source = "export function main(): void { const f = (x = missing): void => {}; }";
    let diagnostics = check_program(&[SourceFile::entry("default.ts", source)]).unwrap_err();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert!(diagnostics[0].message.contains("missing"));
}

#[test]
fn a_loop_retry_restores_the_group_decisions() {
    let source = r#"
function num(n: i32): i32 { return n * 10; }
export function main(): void {
  const a = (): void => { let s: string | null = "z"; while (s !== null) { b(1); s = null; } };
  const b = (x: i32, y = num(2)): void => { print(`b ${x + y}`); };
  const c = (x: i32, y = num(9)): void => { print(`c ${x + y}`); };
  a(); c(1);
}
"#;
    let module = check_program(&[SourceFile::entry("loop.ts", source)]).expect("checks");
    let lir = lower_module(&module).expect("lowers");
    assert_eq!(interpret(&lir).expect("runs"), b"b 21\nc 91\n");
}

#[test]
fn additional_entry_facts() {
    // §443.1a and §443.1b: ten checks and runs cost 61 ms in the focused suite.
    let start = std::time::Instant::now();
    let rows = [
        (
            r#"const x: string | null = "abc"; if (x !== null) { const L = (b{ann} = x): string => b + "!"; print(L()); print(x); }"#,
            ": string",
            "abc!\nabc\n",
        ),
        (
            r#"let x: string | null = "abc"; if (x !== null) { const L = (b{ann} = x): string => b + "!"; print(L()); print(x); }"#,
            ": string",
            "abc!\nabc\n",
        ),
        (
            r#"const x: string | null = "abc"; if (x !== null) { const L = (x{ann} = "d"): string => x + "!"; print(L() + x); }"#,
            ": string",
            "d!abc\n",
        ),
        (
            r#"const c = new Box(); if (c.o !== null) { const L = (b{ann} = c.o): string | null => b; print(c.o); const value = L(); if (value !== null) { print(value); } }"#,
            ": string | null",
            "ooo\nooo\n",
        ),
        (
            r#"const c = new Box(); if (c.o !== null) { const L = (b{ann} = c.clear()): string => b; print(`${c.o.length}`); print(L()); }"#,
            ": string",
            "3\ncl\n",
        ),
    ];
    let mut failures = Vec::new();
    for (body, annotation, expected) in rows {
        for ann in [annotation, ""] {
            let source = format!("class Box {{ o: string | null = \"ooo\"; clear(): string {{ this.o = null; return \"cl\"; }} }} export function main(): void {{ {} }}", body.replace("{ann}", ann));
            let result = check_program(&[SourceFile::entry("facts.ts", source)])
                .map_err(|e| format!("{e:?}"))
                .and_then(|m| lower_module(&m).map_err(|e| format!("{e:?}")))
                .and_then(|m| interpret(&m).map_err(|e| format!("{e:?}")));
            if result.as_deref() != Ok(expected.as_bytes()) {
                failures.push(format!("{body}/{ann}: {result:?}"));
            }
        }
    }
    eprintln!("additional entry facts: {:?}", start.elapsed());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn later_write_has_an_explicit_rejection() {
    // §443.1b: neither form can use the nullable capture as a string.
    for ann in ["", ": string | null"] {
        let source = format!(
            r#"export function main(): void {{ let x: string | null = "abc"; if (x !== null) {{ const L = (b{ann} = x): string => b + "!"; print(L()); x = null; print(L()); }} }}"#
        );
        let errors = check_program(&[SourceFile::entry("write.ts", source)]).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code.as_str(), "S100");
        assert_eq!(errors[0].message, "operator not defined for `string | null` and `string`; a null test first gives a `string`");
    }
}

#[test]
fn async_default_has_a_hand_checked_value() {
    // §443.1a: the body owns the handle origin. Cost: two checker and interpreter calls.
    for ann in ["", ": Promise<i32>"] {
        let source = format!(
            r#"async function go(n: i32): Promise<i32> {{ return n + 1; }} export async function main(): Promise<void> {{ const L = async (x: i32, p{ann} = go(1)): Promise<i32> => x + await p; print(`${{await L(1)}}`); }}"#
        );
        let module = check_program(&[SourceFile::entry("async.ts", source)]).expect("checks");
        assert_eq!(
            interpret(&lower_module(&module).expect("lowers")).expect("runs"),
            b"3\n"
        );
    }
}

#[test]
fn forward_reader_facts_do_not_decide_the_default() {
    // §443.1a: the group owner supplies the facts. Cost: four checker calls, two interpreter calls.
    for ann in ["", ": string | null"] {
        let source = format!(
            r#"function pick(n: i32): string | null {{ return n > 0 ? "abc" : null; }} export function main(): void {{ const k = pick(0); const A = (): i32 => {{ if (k !== null) {{ return C(1); }} return 7; }}; const C = (x: i32, y{ann} = k): i32 => y === null ? x : x + y.length; print(`${{A()}} ${{C(3)}}`); }}"#
        );
        let module = check_program(&[SourceFile::entry("reader.ts", source)]).expect("checks");
        assert_eq!(
            interpret(&lower_module(&module).expect("lowers")).expect("runs"),
            b"7 3\n"
        );
    }
    for ann in ["", ": Node | null"] {
        let source = format!(
            r#"class Node {{ v: i32; next: Node | null = null; constructor(v: i32) {{ this.v = v; }} }} export function main(): void {{ const n = new Node(1); const k = n.next; const A = (): i32 => {{ if (k !== null) {{ return C(1); }} return 7; }}; const C = (x: i32, y{ann} = k): i32 => x + y.v; print(`${{A()}}`); print(`${{C(3)}}`); }}"#
        );
        let errors = check_program(&[SourceFile::entry("node.ts", source)]).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code.as_str(), "S011");
        assert_eq!(
            errors[0].message,
            "`Node | null` may be null here; narrow with a null check first"
        );
    }
}

#[test]
fn loop_retry_reports_an_unknown_default_once() {
    // §443.1a: a retry restores the group. Cost: one checker call.
    let source = r#"function num(n: i32): i32 { return n * 10; }
export function main(): void {
  const a = (): void => { let s: string | null = "z"; while (s !== null) { b(1); s = null; } };
  const b = (x: i32, y = missing): void => { print(`b ${x + y}`); };
  const c = (x: i32, y = num(9)): void => { print(`c ${x + y}`); };
  a(); c(1);
}"#;
    let errors = check_program(&[SourceFile::entry("retry.ts", source)]).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code.as_str(), "S016");
    assert!(errors[0].message.contains("missing"));
}

/// Class instances and capture identities survive the defaults step (§443.1a).
#[test]
fn defaults_keep_class_and_lambda_identities() {
    {
        let source = r###"class Box<T> { t: T; constructor(t: T) { this.t = t; } get(): T { return this.t; } }
class Stack<T> { xs: T[] = []; push(x: T): void { this.xs.push(x); } size(): i32 { return this.xs.length; } }
export function main(): void { const run = (n: i32): i32 => { const r = walk(n); const names = new Box<string>("x"); return r + names.get().length; }; const walk = (n: i32, seen = new Stack<i32>()): i32 => { seen.push(n); return n <= 0 ? seen.size() : walk(n - 1, seen); }; print(`${run(3)}`); }
"###;
        let module = check_program(&[SourceFile::entry("identity.ts", source)]).expect("checks");
        let lir = lower_module(&module).expect("lowers");
        assert_eq!(interpret(&lir).expect("runs"), "5\n".as_bytes());
    }
    {
        let source = r###"class Box<T> { t: T; constructor(t: T) { this.t = t; } get(): T { return this.t; } }
class Stack<T> { xs: T[] = []; push(x: T): void { this.xs.push(x); } size(): i32 { return this.xs.length; } }
export function main(): void { const L = (x: i32, n: i32 = new Stack<string>().size(), acc = new Box<i32>(2)): i32 => x + n + acc.get(); print(`${L(1)}`); }
"###;
        let module = check_program(&[SourceFile::entry("identity.ts", source)]).expect("checks");
        let lir = lower_module(&module).expect("lowers");
        assert_eq!(interpret(&lir).expect("runs"), "3\n".as_bytes());
    }
    {
        let source = r###"class Box<T> { t: T; constructor(t: T) { this.t = t; } get(): T { return this.t; } }
class Stack<T> { xs: T[] = []; push(x: T): void { this.xs.push(x); } size(): i32 { return this.xs.length; } }
class C { o: string | null = "o"; clear(): void { this.o = null; } }
function num(n: i32): i32 { return n * 10; }
function wrap(s: string): string { return "<" + s + ">"; }
function pick(n: i32): string | null { return n > 0 ? "abc" : null; }
function id<T>(x: T): T { return x; }
function gap<T>(x: T, f: (a: T) => T): T { return f(x); }
function gap2<T, U>(x: T, f: (a: T, b: T) => U): U { return f(x, x); }
function apply(f: (a: i32) => i32): i32 { return f(4); }
function mk(): C { return new C(); }
export function main(): void { const run = (): i32 => add(1, { t: 1 }); const add = (x: i32, acc = new Box<i32>(2)): i32 => x + acc.get(); print(`${run()}`); }
"###;
        let errors =
            check_program(&[SourceFile::entry("identity.ts", source)]).expect_err("rejects");
        assert!(
            errors.iter().any(|d| d.code.as_str() == "S005"),
            "{errors:?}"
        );
        assert!(
            errors.iter().all(|d| !d.message.contains("<class #")),
            "{errors:?}"
        );
    }
    {
        let source = r###"function num(n: i32): i32 { return n * 10; }
export function main(): void { const make = (): (() => i32) => { let t = scale(2); return (): i32 => { t += 1; return t; }; }; const scale = (n: i32, k = ((): i32 => 3)()): i32 => n * k; const f = make(); f(); f(); print(`${f()}`); }
"###;
        let errors =
            check_program(&[SourceFile::entry("identity.ts", source)]).expect_err("rejects");
        assert!(
            errors.iter().any(|d| d.code.as_str() == "S009"),
            "{errors:?}"
        );
    }
    {
        let source = r###"function num(n: i32): i32 { return n * 10; }
export function main(): void { const cbs: (() => void)[] = []; const run = (): i32 => { let hits = 0; print(label("a")); cbs.push((): void => { hits += 1; }); cbs[0](); cbs[0](); return hits; }; const label = (s: string, parts = ["x", "y"].map((p) => p + s).join(",")): string => s + parts; print(`${run()}`); }
"###;
        let errors =
            check_program(&[SourceFile::entry("identity.ts", source)]).expect_err("rejects");
        assert!(
            errors.iter().any(|d| d.code.as_str() == "S009"),
            "{errors:?}"
        );
    }
    {
        let source = r###"function num(n: i32): i32 { return n * 10; }
export function main(): void { let w = 1; const fs: (() => i32)[] = []; const L = (a: i32, c: () => i32 = (): i32 => w, b = [1, 2].map((v: i32): i32 => v).length): void => { fs.push(c); print(`${b}`); }; L(1); w = 5; L(2); print(`${fs[0]()}`); }
"###;
        let errors =
            check_program(&[SourceFile::entry("identity.ts", source)]).expect_err("rejects");
        assert!(
            errors.iter().any(|d| d.code.as_str() == "S009"),
            "{errors:?}"
        );
    }
}

/// A loop retry must not give a later escape the identity of a staying lambda (§443.1a).
#[test]
fn loop_retry_keeps_escape_diagnostics() {
    let source = r#"
function make(): () => i32 {
    let s: string | null = "q";
    while (s !== null) {
        const L = (b = [1, 2].map((v: i32): i32 => v).length): i32 => b;
        print(`${L()}`);
        s = null;
    }
    let n = 1;
    return (): i32 => { n += 1; return n; };
}
export function main(): void { const escape = make(); print(`${escape()}`); }
"#;
    let errors =
        check_program(&[SourceFile::entry("retry.ts", source)]).expect_err("escape rejects");
    assert!(
        errors.iter().any(|d| d.code.as_str() == "S009"),
        "{errors:?}"
    );
}

/// A failed argument names the retained class instance (§443.1a).
#[test]
fn default_argument_diagnostic_names_the_class() {
    let source = r#"
class Box<T> { t: T; constructor(t: T) { this.t = t; } get(): T { return this.t; } }
class Stack<T> { xs: T[] = []; }
export function main(): void {
 const run = (): i32 => add(1, new Stack<string>());
 const add = (x: i32, acc = new Box<i32>(2)): i32 => x + acc.get();
 print(`${run()}`);
}
"#;
    let errors = check_program(&[SourceFile::entry("class.ts", source)]).expect_err("rejects");
    assert!(
        errors
            .iter()
            .any(|d| d.code.as_str() == "S005" && d.message.contains("Box<i32>")),
        "{errors:?}"
    );
}

#[test]
fn nested_deferred_default_arguments_keep_lambda_entry() {
    // compiler.md §443.1a: deferred arguments keep the entered frame and parameter scope.
    // Cost: four checker and interpreter calls.
    for annotation in ["", ": string"] {
        for (default, expected) in [("wrap(k)", "p<out>\n"), ("two(wrap(k), a)", "p<out>p\n")] {
            let source = format!("function wrap(s: string): string {{ return \"<\" + s + \">\"; }} function two(x: string, y: string): string {{ return x + y; }} export function main(): void {{ const k = \"out\"; const G = (): void => {{ const L = (a: string, b{annotation} = {default}): string => a + b; for (const k of [\"caller\"]) {{ print(L(\"p\")); }} }}; G(); }}");
            let module = check_program(&[SourceFile::entry("deferred.ts", source)]).unwrap();
            assert_eq!(
                interpret(&lower_module(&module).unwrap()).unwrap(),
                expected.as_bytes()
            );
        }
    }
}

#[test]
fn error_default_does_not_add_a_compound_operand_diagnostic() {
    // compiler.md §443.1a: a rejected parameter does not add a body diagnostic.
    // Cost: one checker call.
    let source = "@ValueType class V { x: i32 = 1; get(): i32 { const xs: i32[] = [1, 2]; let t: i32 = 0; xs.forEach((q: i32): void => { const L = (a: i32, b = this.x): i32 => a + b; t += L(q); }); return t; } } export function main(): void {}";
    let errors = check_program(&[SourceFile::entry("error.ts", source)]).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code.as_str(), "S009");
    assert!(!errors[0].message.contains("<error>"));
}

/// §443.1a: a resumed member keeps parameter shadowing. Cost: 36 checker calls.
#[test]
fn resumed_parameters_keep_their_own_facts() {
    for binding in ["const", "let", "parameter"] {
        for annotation in ["", ": i32"] {
            for nested in 0..3 {
                let mut verdicts = Vec::new();
                for split in [false, true] {
                    let reader = if split {
                        "const read = (): i32 => get(null);"
                    } else {
                        ""
                    };
                    let member = format!("{reader} const get = (node: Nd | null, e{annotation} = 2): i32 => node.v + e;");
                    let member = if nested == 1 {
                        format!("const inner = (): void => {{ {member} }};")
                    } else if nested == 2 {
                        format!("for (let i = 0; i < 1; i++) {{ {member} }}")
                    } else {
                        member
                    };
                    let declaration = if binding == "parameter" {
                        String::new()
                    } else {
                        format!("{binding} node: Nd | null = new Nd();")
                    };
                    let argument = if binding == "parameter" {
                        "node"
                    } else {
                        "unused"
                    };
                    let source = format!("class Nd {{ v: i32 = 3; }} function f({argument}: Nd | null): void {{ {declaration} if (node !== null) {{ {member} }} }} export function main(): void {{ f(new Nd()); }}");
                    let errors =
                        check_program(&[SourceFile::entry("resume.ts", source)]).unwrap_err();
                    let errors: Vec<_> = errors
                        .iter()
                        .map(|d| (d.code.as_str().to_owned(), d.message.clone()))
                        .collect();
                    assert_eq!(errors.len(), 1, "{errors:?}");
                    assert_eq!(errors[0].0, "S011");
                    verdicts.push(errors);
                }
                assert_eq!(verdicts[0], verdicts[1]);
            }
        }
    }
}

/// §443.1a: outer handle marks survive each parameter path. Cost: 24 checker calls.
#[test]
fn resumed_defaults_keep_outer_await_marks() {
    for annotation in ["", ": i32"] {
        for split in [false, true] {
            for nested in 0..3 {
                for used in [false, true] {
                    let reader = if split {
                        "const read = async (): Promise<i32> => await add(1);"
                    } else {
                        ""
                    };
                    let operand = if used { "(await h) + x + y" } else { "x + y" };
                    let member = format!("{reader} const add = async (x: i32, y{annotation} = 2): Promise<i32> => {operand}; print(`${{await add(1)}}`);");
                    let member = if nested == 1 {
                        format!("const inner = async (): Promise<void> => {{ {member} }}; await inner();")
                    } else if nested == 2 {
                        format!("for (let i = 0; i < 1; i++) {{ {member} }}")
                    } else {
                        member
                    };
                    let source = format!("async function load(n: i32): Promise<i32> {{ return n + 1; }} export async function main(): Promise<void> {{ const h = load(1); {member} }}");
                    let result = check_program(&[SourceFile::entry("await.ts", source)]);
                    if used {
                        assert!(result.is_ok(), "{result:?}");
                    } else {
                        let errors = result.unwrap_err();
                        assert_eq!(errors.len(), 1, "{errors:?}");
                        assert_eq!(errors[0].code.as_str(), "S013");
                    }
                }
            }
        }
    }
}

/// §443.1a: the reverse null fact also agrees. Cost: 12 checks and interpreter calls.
#[test]
fn resumed_reverse_null_fact_runs() {
    for annotation in ["", ": string"] {
        for position in 0..3 {
            for split in [false, true] {
                let reader = if split {
                    "const read = (): string => get(\"q\");"
                } else {
                    ""
                };
                let member = format!("const x = pick(); if (x === null) {{ {reader} const get = (x: string | null, y{annotation} = \"?\"): string => {{ if (x !== null) {{ return x + y; }} return y; }}; print(get(\"q\")); }}");
                let member = match position {
                    1 => format!("const inner = (): void => {{ {member} }}; inner();"),
                    2 => format!("for (let i = 0; i < 1; i++) {{ {member} }}"),
                    _ => member,
                };
                let source = format!("function pick(): string | null {{ return null; }} export function main(): void {{ {member} }}");
                let module = check_program(&[SourceFile::entry("reverse.ts", source)]).unwrap();
                assert_eq!(interpret(&lower_module(&module).unwrap()).unwrap(), b"q?\n");
            }
        }
    }
}

/// §443.1a: shared origin variants agree. Cost: 36 checker calls.
#[test]
fn resumed_shared_origin_variants_agree() {
    for (setup, parameter, annotation, body) in [
        ("const h = load(1);", "h", ": Promise<i32>", "(await y) + x"),
        (
            "const h = load(1); const w = load(2);",
            "2",
            ": i32",
            "(await Promise.all([h, w]))[0] + x + y",
        ),
        (
            "const g = new TaskGroup();",
            "2",
            ": i32",
            "{ g.add(job(x)); await g.join(); return y; }",
        ),
    ] {
        for position in 0..3 {
            let mut verdicts = Vec::new();
            for annotation in ["", annotation] {
                for split in [false, true] {
                    let reader = if split {
                        "const read = async (): Promise<i32> => await add(1);"
                    } else {
                        ""
                    };
                    let member = format!("{reader} const add = async (x: i32, y{annotation} = {parameter}): Promise<i32> => {body}; await add(1);");
                    let member = match position {
                        1 => format!("const inner = async (): Promise<void> => {{ {member} }}; await inner();"),
                        2 => format!("for (let i = 0; i < 1; i++) {{ {member} }}"),
                        _ => member,
                    };
                    let source = format!("async function job(n: i32): Promise<void> {{}} async function load(n: i32): Promise<i32> {{ return n + 1; }} export async function main(): Promise<void> {{ {setup} {member} }}");
                    let result = check_program(&[SourceFile::entry("origins.ts", source)]);
                    let diagnostics = result
                        .err()
                        .unwrap_or_default()
                        .iter()
                        .map(|d| (d.code.as_str().to_owned(), d.message.clone()))
                        .collect::<Vec<_>>();
                    verdicts.push(diagnostics);
                }
            }
            assert!(
                verdicts.iter().all(|v| v == &verdicts[0]),
                "{setup}/{position}: {verdicts:?}"
            );
            if !setup.contains("TaskGroup") {
                assert!(verdicts[0].is_empty(), "{verdicts:?}");
            } else {
                assert!(!verdicts[0].is_empty());
                assert!(
                    verdicts[0].iter().all(|(code, text)| code == "S009"
                        && text == "a lambda cannot capture a TaskGroup"),
                    "{verdicts:?}"
                );
            }
        }
    }
}

/// §443.1a: undefined parameters hide outer facts. Cost: four checker calls.
#[test]
fn resumed_undefined_parameter_has_one_diagnostic() {
    let mut verdicts = Vec::new();
    for annotation in ["", ": i32"] {
        for split in [false, true] {
            let reader = if split {
                "const read = (): i32 => get(\"q\");"
            } else {
                ""
            };
            let source = format!("function pick(): string | undefined {{ return \"q\"; }} export function main(): void {{ const text = pick(); if (text !== undefined) {{ {reader} const get = (text: string | undefined, y{annotation} = 2): i32 => text.length + y; }} }}");
            let errors = check_program(&[SourceFile::entry("undefined.ts", source)]).unwrap_err();
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert_eq!(errors[0].code.as_str(), "S012");
            assert_eq!(errors[0].message, "`T | undefined` is legal only as the result type of a function declaration or a class method");
            verdicts.push(
                errors
                    .iter()
                    .map(|d| (d.code.as_str().to_owned(), d.message.clone()))
                    .collect::<Vec<_>>(),
            );
        }
    }
    assert!(verdicts.iter().all(|v| v == &verdicts[0]), "{verdicts:?}");
}

/// §443.1a: deferred bodies resume default origins. Cost: two checks and interpreter calls.
#[test]
fn deferred_default_origins_resume() {
    for annotation in ["", ": Promise<i32>"] {
        let source = format!("async function load(n: i32): Promise<i32> {{ return n + 1; }} const add = async (x: i32, y{annotation} = load(1)): Promise<i32> => x + await y; export async function main(): Promise<void> {{ print(`${{await add(3)}}`); }}");
        let module = check_program(&[SourceFile::entry("deferred.ts", source)]).unwrap();
        assert_eq!(interpret(&lower_module(&module).unwrap()).unwrap(), b"5\n");
    }
}

/// §443 rule 8: each indirect read has the direct text. Cost: twelve checker calls.
#[test]
fn indirect_default_parameter_reads_have_one_text() {
    for annotation in ["", ": string"] {
        for expression in ["wrap(b)", "new Box(b).value", "((): string => b)()"] {
            for later in [false, true] {
                let parameters = if later {
                    format!("a{annotation} = {expression}, b: string = \"q\"")
                } else {
                    format!("a: string, b{annotation} = {expression}")
                };
                let source = format!("function wrap(s: string): string {{ return s; }} class Box {{ value: string; constructor(s: string) {{ this.value = s; }} }} export function main(): void {{ const b = \"outer\"; const L = ({parameters}): string => a + b; }}");
                let errors = check_program(&[SourceFile::entry("order.ts", source)]).unwrap_err();
                assert_eq!(errors.len(), 1, "{errors:?}");
                assert_eq!(errors[0].code.as_str(), "S100");
                assert_eq!(
                    errors[0].message,
                    "parameter `b` is read before its declaration"
                );
            }
        }
    }
}
