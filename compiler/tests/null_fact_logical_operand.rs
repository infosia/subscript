//! Three standalone debug runs (wall): 2.633s, 2.622s, 2.626s.
//! §452 twin blocks: 2,340 different programs, 798 checker calls.
//! A per source/spelling: 36 member + 36 typed argument + 24 span + 24 addition
//! and 12 copy, 36 class equality, 24 string equality = 192;
//! nine pairs give 1,728 cells.
//! B: member/span × (four forms × seven positions + one branch form × six
//! positions) × nine pairs = 612 cells. Else has no additional position here.
//! §453 accepts the 12 inferred copies: rejected per fact source A 36 member, B 34 member;
//! the no-fact source rejects zero. Calls: A 63 grouped + 594 twins + 88
//! controls = 745; B 18 grouped + 35 controls = 53.
use std::collections::{HashMap, HashSet};
use subscript_compiler::{check_program, SourceFile};
fn verdict(source: &str) -> Vec<String> {
    match check_program(&[SourceFile::new("main.ts", source)]) {
        Ok(_) => vec![],
        Err(ds) => {
            let mut codes: Vec<_> = ds.iter().map(|d| d.code.as_str().to_string()).collect();
            codes.sort();
            codes.dedup();
            codes
        }
    }
}
// §452.2: each cell has its own function and line for diagnostic attribution.
fn grouped_verdicts(globals: &str, functions: &[String]) -> Vec<Vec<String>> {
    let program = format!("{globals}\n{}", functions.join("\n"));
    let mut verdicts = vec![vec![]; functions.len()];
    if let Err(diagnostics) = check_program(&[SourceFile::new("main.ts", &program)]) {
        for diagnostic in diagnostics {
            let line = diagnostic.pos.line as usize;
            assert!(
                (2..functions.len() + 2).contains(&line),
                "{diagnostic:?}\n{program}"
            );
            verdicts[line - 2].push(diagnostic.code.as_str().to_string());
        }
    }
    for codes in &mut verdicts {
        codes.sort();
        codes.dedup();
    }
    verdicts
}
fn equal(a: &[String], b: &[String]) -> bool {
    a == b
}
#[test]
fn logical_operand_twins() {
    let mut twins = HashMap::new();
    let mut programs = HashSet::new();
    let mut rejected_cell = None;
    let mut accepted_twin = None;
    let mut total = [0; 2];
    let mut calls = [0; 2];
    for block in 0..2 {
        for spelling in ["null", "undefined"] {
            for source in 0..5 {
                // §451 forbids undefined fields; the path source has the null spelling.
                if spelling == "undefined" && source == 3 {
                    continue;
                }
                let mut rejected = 0;
                for read in 0..7 {
                    if block == 1 && read != 0 && read != 2 {
                        continue;
                    }
                    let place = if source == 3 { "h.a" } else { "a" };
                    let globals = format!("class A {{ x: i32 = 7; }} class H {{ a: string | null = null; }} function fill(h: H): void {{ h.a = \"bad\"; }} function take(a: string): boolean {{ return true; }} function sink(b: boolean): void {{}} function get(): string | {spelling} {{ return \"bad\"; }} ");
                    let globals = if read == 2 || read == 3 || read == 6 {
                        globals
                    } else {
                        globals.replace("string", "A").replace("\"bad\"", "new A()")
                    };
                    let prefix =
                        format!("{globals} function f(xs: string[]): boolean {{ let i: i32 = 0; ");
                    let setup = match source {
                0 => format!("let a: string | {spelling} = {spelling};"),
                1 => format!(
                    "let a: string | {spelling} = {spelling}; xs.forEach((v: string): void => {{ a = v; }});"
                ),
                2 => format!("let a = get(); if (a !== {spelling}) {{ return false; }}"),
                3 => "const h = new H(); h.a = null; fill(h);".into(),
                _ => "let a = get();".into(),
            };
                    let setup = if read == 2 || read == 3 || read == 6 {
                        setup
                    } else {
                        setup.replace("string", "A").replace("\"bad\"", "new A()")
                    };
                    let prefix = if read == 2 || read == 3 || read == 6 {
                        prefix
                    } else {
                        prefix.replace("string[]", "A[]")
                    };
                    if block == 0 {
                        calls[block] += 1;
                        assert!(verdict(&format!("{prefix}{setup} return false; }}")).is_empty());
                    }
                    if block == 0 && spelling == "null" && read == 0 {
                        // §452: accepted functions surround a rejected function, including
                        // the no-fact source's explicit null-store control.
                        let rejected_setup = if source == 4 {
                            "let a: A | null = null;"
                        } else {
                            &setup
                        };
                        let functions = vec![
                    "function before(xs: A[]): boolean { return false; }".to_string(),
                    format!("function rejected(xs: A[]): boolean {{ {rejected_setup} if ({place} !== null) {{ sink({place}.x > 0); }} return false; }}"),
                    "function after(xs: A[]): boolean { return false; }".to_string(),
                ];
                        calls[block] += 4;
                        let grouped = grouped_verdicts(&globals, &functions);
                        assert!(grouped[0].is_empty());
                        assert_eq!(grouped[1], vec!["S011"]);
                        assert!(grouped[2].is_empty());
                        for (function, actual) in functions.iter().zip(&grouped) {
                            assert_eq!(*actual, verdict(&format!("{globals}\n{function}")));
                        }
                    }

                    let mut functions = Vec::new();
                    let mut references = Vec::new();
                    let mut cells = Vec::new();
                    for test in 0..if block == 0 { 6 } else { 1 } {
                        for form in 0..6 {
                            for position in if block == 0 { 0..1 } else { 1..8 } {
                                // String truth tests are outside §452; copies use branch forms only.
                                if (read == 2 || read == 3 || read == 6) && test >= 4 {
                                    continue;
                                }
                                if read == 4 && form < 4 {
                                    continue;
                                }
                                if block == 1 && (form == 5 || (form == 4 && position == 6)) {
                                    continue;
                                }
                                let positive = [
                                    format!("{place} !== {spelling}"),
                                    format!("!({place} === {spelling})"),
                                    format!("{place} != {spelling}"),
                                    format!("!({place} == {spelling})"),
                                    place.into(),
                                    format!("!!{place}"),
                                ][test]
                                    .clone();
                                let negative = format!("!({positive})");
                                let r = match read {
                                    0 => format!("{place}.x > 0"),
                                    1 => format!("take({place})"),
                                    2 => format!("`e: ${{{place}}}` === \"e: bad\""),
                                    3 => format!("(\"e: \" + {place}) === \"e: bad\""),
                                    5 => format!("({place} === new A() || xs.length > 3)"),
                                    6 => format!("({place} === \"f\" || xs.length > 3)"),
                                    _ => "true".to_string(),
                                };
                                let expr = match form {
                                    0 => format!("{positive} && {r}"),
                                    1 => format!("{negative} || {r}"),
                                    2 => format!("xs.length > 0 && {positive} && {r}"),
                                    3 => format!("({positive}) && {r}"),
                                    4 => format!("{positive} && xs.length > 0"),
                                    _ => format!("{negative} || xs.length === 0"),
                                };
                                // §452 preserves the boolean surface at value positions.
                                let value_expr = if test == 4 && (4..=6).contains(&position) {
                                    format!("({expr}) ? true : false")
                                } else {
                                    expr.clone()
                                };
                                let branch = if form >= 4 {
                                    format!("sink({r});")
                                } else {
                                    String::new()
                                };
                                let action = match position {
                                    0 => format!("if ({expr}) {{ {branch} }}"),
                                    1 => {
                                        format!("while (i < 1 && ({expr})) {{ i += 1; {branch} }}")
                                    }
                                    2 => {
                                        format!("for (; i < 1 && ({expr}); i += 1) {{ {branch} }}")
                                    }
                                    3 => format!(
                                        "do {{ i += 1; }} while (i < 1 && ({expr})); {}",
                                        if form >= 4 {
                                            format!("if ({expr}) {{ {branch} }}")
                                        } else {
                                            String::new()
                                        }
                                    ),
                                    4 => format!(
                                        "const ok = {value_expr}; {}",
                                        if form >= 4 {
                                            format!("if ({expr}) {{ {branch} }}")
                                        } else {
                                            String::new()
                                        }
                                    ),
                                    5 => format!(
                                        "sink({value_expr}); {}",
                                        if form >= 4 {
                                            format!("if ({expr}) {{ {branch} }}")
                                        } else {
                                            String::new()
                                        }
                                    ),
                                    6 => {
                                        if form >= 4 {
                                            format!("if ({expr}) {{ {branch} }}")
                                        } else {
                                            format!("return {value_expr};")
                                        }
                                    }
                                    _ => format!(
                                        "{expr}; {}",
                                        if form >= 4 {
                                            format!("if ({expr}) {{ {branch} }}")
                                        } else {
                                            String::new()
                                        }
                                    ),
                                };
                                let action = if form == 5 {
                                    format!("if ({expr}) {{ }} else {{ {branch} }}")
                                } else {
                                    action
                                };
                                let twin = format!(
                                    "if ({positive}) {{ {}sink({r}); }}",
                                    if form == 2 || form >= 4 {
                                        "if (xs.length <= 0) { return false; }"
                                    } else {
                                        ""
                                    }
                                );
                                let (action, twin) = if read == 4 {
                                    let copy = format!("const copy = {place};");
                                    let action = if form == 5 {
                                        format!("if ({negative} || xs.length === 0) {{ }} else {{ {copy} }}")
                                    } else {
                                        format!("if ({positive} && xs.length > 0) {{ {copy} }}")
                                    };
                                    (
                                        action,
                                        format!(
                                            "if ({positive}) {{ if (xs.length > 0) {{ {copy} }} }}"
                                        ),
                                    )
                                } else {
                                    (action, twin)
                                };
                                assert!(programs.insert(format!("{globals}{setup}{action}")), "duplicate block={block} read={read} test={test} form={form} position={position}");
                                functions.push(format!("function f{}(xs: {}[]): boolean {{ let i: i32 = 0; {setup}{action} return false; }}", functions.len(), if read == 2 || read == 3 || read == 6 { "string" } else { "A" }));
                                references.push(format!("{prefix}{setup}{twin} return false; }}"));
                                cells.push((test, form, position));
                            }
                        }
                    }
                    calls[block] += 1;
                    let actuals = grouped_verdicts(&globals, &functions);
                    for (index, (actual, reference)) in actuals.iter().zip(&references).enumerate()
                    {
                        let (test, form, position) = cells[index];
                        if spelling == "null" && test == 0 && form == 0 && read == 0 {
                            calls[block] += 1;
                            assert_eq!(
                                *actual,
                                verdict(&format!("{globals}\n{}", functions[index])),
                                "isolated source={source} position={position}"
                            );
                        }
                        if !twins.contains_key(reference) {
                            calls[block] += 1;
                        }
                        let expected = twins
                            .entry(reference.clone())
                            .or_insert_with(|| verdict(reference));
                        assert!(equal(actual, expected), "spelling={spelling} source={source} test={test} form={form} position={position} read={read}\n{}\n{actual:?} != {expected:?}", functions[index]);
                        if source == 0 && !actual.is_empty() {
                            rejected_cell = Some(actual.clone());
                        }
                        if source == 4 && expected.is_empty() {
                            accepted_twin = Some(expected.clone());
                        }
                        rejected += usize::from(!actual.is_empty());

                        total[block] += 1;
                    }
                }
                assert_eq!(
                    rejected,
                    if block == 0 {
                        if source == 4 {
                            0
                        } else {
                            36
                        }
                    } else if source == 4 {
                        0
                    } else {
                        34
                    },
                    "block={block} {spelling}/{source}"
                );
            }
        }
    }
    assert_eq!(total, [1728, 612]);
    assert_eq!(calls, [745, 53]);
    assert_eq!(twins.len(), 594);
    assert_eq!(programs.len(), total.iter().sum::<usize>());
    assert!(!equal(
        &rejected_cell.expect("a rejected cell from the literal-store source"),
        &accepted_twin.expect("an accepted twin from the no-fact source"),
    ));
}
#[test]
fn using_undefined_and_control() {
    for init in ["c ? undefined : new D()", "new D()"] {
        let s = format!("class D {{ [Symbol.dispose](): void {{}} }} function f(c: boolean): void {{ using a: D | undefined = {init}; }}");
        assert!(verdict(&s).is_empty(), "{s}");
    }
    let rejected = "class D { [Symbol.dispose](): void {} } function f(): void { using a: D | undefined = null; }";
    assert_eq!(verdict(rejected), vec!["S012"]);
}

// §452 rule 3a: a span accepts its direct read, with the ordinary type check.
#[test]
fn null_fact_string_uses() {
    let prefix = "class L { err: string | null = null; work(): void { this.err = \"bad\"; } go(v: boolean): void { this.err = null; this.work();";
    for (body, expected) in [
        (
            "if (this.err !== null) { print(`e: ${this.err}`); }",
            vec![],
        ),
        (
            "if (this.err !== null && v) { print(`e: ${this.err}`); }",
            vec![],
        ),
        (
            "if (this.err !== null) { print(\"e: \" + this.err); }",
            vec![],
        ),
        (
            "if (this.err !== null) { print(`${this.err.length}`); }",
            vec!["S011"],
        ),
        (
            "if (this.err !== null) { const s = this.err; print(s); }",
            vec![],
        ),
    ] {
        assert_eq!(verdict(&format!("{prefix}{body} }} }}")), expected);
    }
}

// §452 rule 3a retains the ordinary operand checks and member-read rejection.
#[test]
fn string_uses_keep_operand_checks() {
    for expr in ["`e: ${a}`", "\"e: \" + a"] {
        let prefix = "class A { x: i32 = 7; } function f(): void {";
        let fact = format!("{prefix} let a: A | null = null; [new A()].forEach((v: A): void => {{ a = v; }}); if (a !== null) {{ print({expr}); }} }}");
        let ordinary = format!("{prefix} const a = new A(); print({expr}); }}");
        assert_eq!(verdict(&fact), verdict(&ordinary));
    }
    assert_eq!(verdict("class A { x: string = \"bad\"; } function f(): void { let a: A | null = null; [new A()].forEach((v: A): void => { a = v; }); if (a !== null) { print(\"e: \" + a.x); } }"), vec!["S011"]);
}

// §452 rule 3a: only the other non-never string operand supplies the use.
#[test]
fn string_addition_other_operand() {
    for expr in ["a + b", "a + a"] {
        for body in [
            format!("print({expr});"),
            format!("const s: string = {expr};"),
            format!("return {expr};"),
            format!("print(`${{{expr} === \"x\"}}`);"),
        ] {
            let program = format!("function f(): string {{ let a: string | null = null; let b: string | null = null; if (a !== null && b !== null) {{ {body} }} return \"\"; }}");
            assert_eq!(verdict(&program), vec!["S011"], "{program}");
        }
    }
    for expr in ["a + \" \" + b", "\"x\" + a", "a + \"x\"", "a + m"] {
        let program = format!("type Mode = \"dark\" | \"light\"; function f(): void {{ let a: Mode | null = null; let b: string | null = null; let m: Mode = \"dark\"; if (a !== null && b !== null) {{ print({expr}); }} }}");
        assert!(
            verdict(&program).is_empty(),
            "{program}: {:?}",
            verdict(&program)
        );
    }
    assert!(verdict("function f(): void { let a: string | null = null; let out = \"log: \"; if (a !== null) { out += a; } }").is_empty());
}

// §402 rule 1 expressions cannot supply the other string operand of §452 rule 3a.
#[test]
fn string_addition_never_expressions() {
    for expr in [
        "a + (c ? a : b)",
        "(c ? a : b) + a",
        "(c ? a : b) + (c ? b : a)",
        "a + id(b)",
        "id(a) + id(b)",
    ] {
        let s = format!("function id<T>(v: T): T {{ return v; }} function f(c: boolean): void {{ let a: string | null = null; let b: string | null = null; if (a !== null && b !== null) {{ print({expr}); }} }}");
        assert_eq!(verdict(&s), vec!["S011"], "{s}");
    }
}

#[test]
fn expression_extent_and_addition_state() {
    // §452 rules 6a–6c: stated verdicts, independent of the twin comparison.
    for absence in ["null", "undefined"] {
        for logical in [false, true] {
            for place in ["local", "parameter", "global"] {
                // §451 permits the undefined spelling only for locals here.
                if absence == "undefined" && place != "local" {
                    continue;
                }
                let test = format!(
                    "a !== {absence}{}",
                    if logical { " && xs.length > 0" } else { "" }
                );
                for action in [
                    "if (a === \"f\" || a === \"g\") {}",
                    "if (a === \"f\" && xs.length > 0) {}",
                    "const s = a === \"f\" ? \"x\" : \"y\"; print(s);",
                    "const s: string = a + \"x\"; print(s);",
                    "print(id(a + \"x\"));",
                    "print(a + \"x\" + a);",
                    "if (a !== ABSENCE && xs.length > 0) {}",
                ] {
                    let setup =
                        format!("a = {absence}; xs.forEach((v: string): void => {{ a = v; }});");
                    let globals = "function id<T>(v: T): T { return v; }";
                    let make = |action: &str| {
                        let body = format!("{setup} if ({test}) {{ {action} }}");
                        let program = match place {
                            "parameter" => format!("{globals} function f(a: string | {absence}, xs: string[]): void {{ {body} }}"),
                            "global" => format!("{globals} let a: string | {absence} = {absence}; function f(xs: string[]): void {{ {body} }}"),
                            _ => format!("{globals} function f(xs: string[]): void {{ let a: string | {absence} = {absence}; {body} }}"),
                        };
                        program.replace("ABSENCE", absence)
                    };
                    let program = make(action);
                    assert!(
                        verdict(&program).is_empty(),
                        "{program} {:?}",
                        check_program(&[SourceFile::new("main.ts", &program)])
                    );
                    let control = make("print(`${a.length}`);");
                    assert_eq!(verdict(&control), ["S011"], "{control}");
                }
            }
        }
    }
    let pre = "const xs: string[] = [\"f\"]; let a: string | null = null; xs.forEach((v: string): void => { a = v; }); if (a !== null) {";
    assert_eq!(
        verdict(&format!(
            "{pre} const s = xs.length > 0 ? a : a; print(`${{s.length}}`); }}"
        )),
        ["S011"]
    );
    assert_eq!(
        verdict(&format!("{pre} print(\"x\" + 3 + a); }}")),
        ["S100"]
    );
    let fields = "function id<T>(v: T): T { return v; } class H { err: string | null = null; note: string | null = null; load(): void { this.err = \"f\"; this.note = \"g\"; } go(): void { this.err = null; this.note = null; this.load(); if (this.err !== null && this.note !== null) { print(this.err + id(this.note)); } } }";
    let ds = check_program(&[SourceFile::new("main.ts", fields)]).unwrap_err();
    assert_eq!(
        ds.iter().map(|d| d.code.as_str()).collect::<Vec<_>>(),
        ["S011", "S011"]
    );
}
