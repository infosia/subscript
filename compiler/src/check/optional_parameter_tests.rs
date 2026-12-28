//! compiler.md §415: an optional parameter is absent or a non-nullable value.
//! Test module cost (debug): 122 in-process checker calls, no
//! compiler, engine, or `tsc` subprocess.

use crate::{check_program, hir, Diagnostic, SourceFile};

/// Checks `body` in a function with the optional parameter `size`.
fn checks(body: &str) -> Result<hir::Module, Vec<Diagnostic>> {
    let source = format!(
        "function call(): boolean {{ return true; }}\n\
         function f(data: u8[], size?: u64): u64 {{\n\
         {body}\n\
         return 0;\n\
         }}\n\
         export function main(): void {{ print(`${{f([1])}}`); }}\n"
    );
    check_program(&[SourceFile::entry("optional.ts", source)])
}

/// Asserts that the first diagnostic of `files` has `code` and contains
/// `message`.
fn rejects_files(files: &[SourceFile], code: &str, message: &str) {
    let errors = check_program(files).expect_err(&files[0].source);
    assert!(
        errors
            .first()
            .is_some_and(|error| error.code.as_str() == code && error.message.contains(message)),
        "{}: {errors:?}",
        files[0].source
    );
}

fn rejects(source: &str, code: &str, message: &str) {
    rejects_files(
        &[SourceFile::entry("optional.ts", source.to_string())],
        code,
        message,
    );
}

const READ_MESSAGE: &str = "is an optional parameter, so a read needs the presence fact";

/// §406 rule 4: each arm of each test, an assignment, a join, a loop
/// head, and a lambda. Each accepted body has a control without the fact.
/// Cost: 24 checker calls.
#[test]
fn the_presence_fact_follows_the_rules_of_the_non_null_fact() {
    for (body, control) in [
        // The true arm of `!==` and of `!=`.
        (
            "if (size !== undefined) { return size; }",
            "if (call()) { return size; }",
        ),
        (
            "if (size != undefined) { return size; }",
            "if (size == undefined) { return size; }",
        ),
        // The false arm of `===` and of `==`, with the token on the left.
        (
            "if (size === undefined) { return 1; } else { return size; }",
            "if (size === undefined) { return size; }",
        ),
        (
            "if (undefined == size) { return 1; } return size;",
            "if (undefined == size) { return size; } return 1;",
        ),
        // An assignment gives the fact; a compound assignment reads it.
        ("size = 4; size += 1; return size;", "size += 1; return 1;"),
        ("size = 4; size++; return size;", "size++; return 1;"),
        // A join of two arms: each arm gives the fact.
        (
            "if (call()) { size = 1; } else { size = 2; } return size;",
            "if (call()) { size = 1; } return size;",
        ),
        (
            "if (size === undefined) { size = 3; } return size;",
            "if (size !== undefined) { size = 3; } return size;",
        ),
        // A loop head: the fact holds when no store in the loop ends it.
        (
            "if (size === undefined) { return 0; } let total: u64 = 0; for (let i = 0; i < 2; i++) { total += size; } return total;",
            "let total: u64 = 0; for (let i = 0; i < 2; i++) { total += size; } return total;",
        ),
        // A lambda reads the parameter where the fact holds in it.
        (
            "if (size !== undefined) { const g = (): u64 => size; return g(); }",
            "const g = (): u64 => size; return g();",
        ),
        // A template is a read.
        (
            "if (size !== undefined) { print(`${size}`); }",
            "print(`${size}`);",
        ),
        // The fact of `&&`.
        (
            "if (size !== undefined && size > 2) { return size; }",
            "if (size !== undefined || size > 2) { return 1; }",
        ),
    ] {
        checks(body).unwrap_or_else(|errors| panic!("{body}: {errors:?}"));
        let errors = checks(control).expect_err(control);
        assert!(
            errors
                .iter()
                .any(|error| error.code.as_str() == "S100" && error.message.contains(READ_MESSAGE)),
            "{control}: {errors:?}"
        );
    }
}

/// The parameters of `name` in `module`.
fn parameters<'m>(module: &'m hir::Module, name: &str) -> &'m [hir::Param] {
    &module
        .functions
        .iter()
        .find(|function| function.name == name)
        .unwrap_or_else(|| panic!("no function {name}"))
        .params
}

/// The argument lists of each direct call of `callee` in `body`.
fn call_arguments<'m>(body: &'m [hir::Stmt], callee: &str, out: &mut Vec<&'m [hir::Expr]>) {
    fn expression<'m>(value: &'m hir::Expr, callee: &str, out: &mut Vec<&'m [hir::Expr]>) {
        if let hir::ExprKind::Call {
            callee: target,
            args,
            ..
        } = &value.kind
        {
            if callee == "*"
                || matches!(target, hir::Callee::Func(symbol) if hir::source_name(symbol.full_text()) == callee)
            {
                out.push(args);
            }
        }
        for child in value.children() {
            match child {
                hir::HirChild::Expr(child) => expression(child, callee, out),
                hir::HirChild::Stmt(child) => {
                    call_arguments(std::slice::from_ref(child), callee, out)
                }
            }
        }
    }
    for statement in body {
        for child in statement.children() {
            match child {
                hir::HirChild::Expr(child) => expression(child, callee, out),
                hir::HirChild::Stmt(child) => {
                    call_arguments(std::slice::from_ref(child), callee, out)
                }
            }
        }
    }
}

/// §406 rule 6: the HIR function has a boolean parameter after each
/// optional parameter, and a call passes `true` with the argument and
/// `false` without it. A function with no optional parameter keeps its
/// parameters and its arguments. Cost: 1 checker call.
#[test]
fn a_call_passes_the_presence_of_each_optional_parameter() {
    let source = "function g(a: i32, b?: u64): u64 { return b !== undefined ? b : 0; }\n\
                  function plain(a: i32, b: u64 = 2): u64 { return b; }\n\
                  export function main(): void { print(`${g(1, 7)} ${g(1)} ${plain(1)} ${plain(1, 3)}`); }\n";
    let module = check_program(&[SourceFile::entry("optional.ts", source.to_string())])
        .unwrap_or_else(|errors| panic!("{errors:?}"));
    let names: Vec<_> = parameters(&module, "g")
        .iter()
        .map(|parameter| (parameter.name.as_str(), parameter.ty.clone()))
        .collect();
    assert_eq!(
        names,
        [
            ("a", crate::types::Type::I32),
            ("b", crate::types::Type::U64),
            ("[[present#b]]", crate::types::Type::Bool),
        ]
    );
    assert_eq!(parameters(&module, "plain").len(), 2);
    let main = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .expect("main");
    let mut calls = Vec::new();
    call_arguments(&main.body, "g", &mut calls);
    let flags: Vec<_> = calls
        .iter()
        .map(|args| {
            assert_eq!(args.len(), 3, "{args:?}");
            match &args[2].kind {
                hir::ExprKind::Bool(value) => *value,
                other => panic!("presence argument {other:?}"),
            }
        })
        .collect();
    assert_eq!(flags, [true, false]);
    let mut plain = Vec::new();
    call_arguments(&main.body, "plain", &mut plain);
    let counts: Vec<_> = plain.iter().map(|args| args.len()).collect();
    assert_eq!(counts, [1, 2]);
}

/// §406 rules 2, 4, 5, and 7: each form stays rejected, and the first
/// diagnostic names the form. Cost: 8 checker calls.
#[test]
fn the_rejected_forms_stay_rejected() {
    let main = "export function main(): void { print(\"x\"); }";
    for (source, code, message) in [
        (
            "function f(x: i32): i32 { return 0; } export function main(): void { print(`${f(undefined)}`); }".to_string(),
            "S012",
            "`undefined` is legal only",
        ),
        (
            format!("function f(x?: i32): i32 {{ return x; }} {main}"),
            "S100",
            "`x` is an optional parameter, so a read needs the presence fact; read it where `x !== undefined` holds",
        ),
        (
            format!("function f(x?: i32): i32 {{ x++; return 0; }} {main}"),
            "S100",
            READ_MESSAGE,
        ),
        (
            format!("function f(x?: i32): i32 {{ if (x === null) {{ return 1; }} return 0; }} {main}"),
            "S012",
            "test it with `x === undefined`",
        ),
        (
            format!("function f(x?: i32): i32 {{ if (null != x) {{ return 1; }} return 0; }} {main}"),
            "S012",
            "test it with `x === undefined`",
        ),
        (
            format!("function f(x?: i32): i32 {{ x = undefined; return 0; }} {main}"),
            "S012",
            "becomes absent only when a call omits its argument; assign a value, or test it with `x === undefined`",
        ),
        (
            format!("function f(x?: i32, y: i32): i32 {{ return y; }} {main}"),
            "S100",
            "A required parameter cannot follow an optional parameter",
        ),
        (
            format!("class C {{ m(x?: i32, y: i32): i32 {{ return y; }} }} {main}"),
            "S100",
            "A required parameter cannot follow an optional parameter",
        ),
    ] {
        rejects(&source, code, message);
    }
}

/// §406 rule 8: each place keeps the rejection, and the first diagnostic
/// names the place. A control with the place removed is accepted.
/// Cost: 36 checker calls.
#[test]
fn each_place_of_rule_8_keeps_the_rejection() {
    for (source, message, control) in [
        // compiler.md §415 rule 6: a nullable type has two absences.
        (
            "function f(x?: string | null): i32 { return 0; } export function main(): void {}",
            "an optional parameter of type `string | null` has a `null` absence and an `undefined` absence; write `x: string | null = null`",
            "function f(x: string | null = null): i32 { return 0; } export function main(): void {}",
        ),
        (
            "class Box { v: i32 = 1; } function f(b?: Box | null): i32 { return 0; } export function main(): void {}",
            "write `b: Box | null = null`",
            "class Box { v: i32 = 1; } function f(b: Box | null = null): i32 { return 0; } export function main(): void {}",
        ),
        (
            "function f(x?: i32[] | null): i32 { return 0; } export function main(): void {}",
            "write `x: i32[] | null = null`",
            "function f(x: i32[] | null = null): i32 { return 0; } export function main(): void {}",
        ),
        (
            "function f(g?: (() => i32) | null): i32 { return 0; } export function main(): void {}",
            "write `g: (() => i32) | null = null`",
            "function f(g: (() => i32) | null = null): i32 { return 0; } export function main(): void {}",
        ),
        (
            "function f(x?: ((a: u64, b: string) => void) | null): u64 { return 0; } export function main(): void {}",
            "an optional parameter of type `((a: u64, b: string) => void) | null` has a `null` absence and an `undefined` absence; write `x: ((a: u64, b: string) => void) | null = null`",
            "function f(x: ((a: u64, b: string) => void) | null = null): u64 { return 0; } export function main(): void {}",
        ),
        (
            "function f<T>(x?: T): i32 { return 0; } export function main(): void { print(`${f<i32>()}`); }",
            "an optional parameter of type `T` names the type parameter `T`, a type argument can be a value type with another form of absence; write `x: T | null = null`",
            "function f<T>(x: i32 = 0): i32 { return 0; } export function main(): void { print(`${f<i32>()}`); }",
        ),
        // A lambda, a function type, and an interface method.
        (
            "export function main(): void { const g = (x?: i32): i32 => 0; print(`${g(1)}`); }",
            "a lambda cannot declare the optional parameter `x`",
            "export function main(): void { const g = (x: i32 = 0): i32 => x; print(`${g(1)}`); }",
        ),
        (
            "type F = (x?: i32) => i32; export function main(): void {}",
            "optional parameters in function types are not supported",
            "type F = (x: i32) => i32; export function main(): void {}",
        ),
        (
            "interface I { m(x?: i32): i32; } export function main(): void {}",
            "an interface method cannot declare the optional parameter `x`",
            "interface I { m(x: i32): i32; } export function main(): void {}",
        ),
        // A parameter property and an index accessor.
        (
            "class C { constructor(public x?: i32) {} } export function main(): void {}",
            "the parameter property `x` cannot be optional",
            "class C { constructor(public x: i32) {} } export function main(): void {}",
        ),
        (
            "class C { [index: i32]: i32; get(index?: i32): i32 { return 0; } set(index: i32, value: i32): void {} } export function main(): void {}",
            "the `get` and `set` of an index signature cannot declare the optional parameter `index`",
            "class C { [index: i32]: i32; get(index: i32): i32 { return 0; } set(index: i32, value: i32): void {} } export function main(): void {}",
        ),
        (
            "class C { [index: i32]: i32; get(index: i32): i32 { return 0; } set(index: i32, value?: i32): void {} } export function main(): void {}",
            "cannot declare the optional parameter `value`",
            "class C { [index: i32]: i32; get(index: i32): i32 { return 0; } set(index: i32, value: i32): void {} } export function main(): void {}",
        ),
        // A function that the host calls, and a Worker entry.
        (
            "export function tick(x?: i32): void {} export function main(): void {}",
            "the host calls `tick`, and the C ABI has no omitted argument; declare `x` without `?`",
            "export function tick(x: i32): void {} export function main(): void {}",
        ),
        (
            "class M { v: i32 = 0; } function w(i: Inbox<M>, o: Outbox<M>, n?: i32): void {} export function main(): void { const a = Worker.spawn<M, M>(w); a.close(); a.join(); }",
            "the `Worker.spawn` entry `w` crosses the C ABI",
            "class M { v: i32 = 0; } function w(i: Inbox<M>, o: Outbox<M>, n: i32 = 0): void {} export function main(): void { const a = Worker.spawn<M, M>(w); a.close(); a.join(); }",
        ),
        // A function and a static method read as a value.
        (
            "function f(x?: i32): i32 { return 0; } export function main(): void { const g = f; print(`${g(1)}`); }",
            "`f` has an optional parameter, so it can only be called; pass a lambda that calls `f`",
            "function f(x?: i32): i32 { return 0; } export function main(): void { const g = (x: i32): i32 => f(x); print(`${g(1)}`); }",
        ),
        (
            "class C { static f(x?: i32): i32 { return 0; } } export function main(): void { const g = C.f; print(`${g(1)}`); }",
            "`C.f` has an optional parameter",
            "class C { static f(x?: i32): i32 { return 0; } } export function main(): void { const g = (x: i32): i32 => C.f(x); print(`${g(1)}`); }",
        ),
        // A presence test in a lambda in the body.
        (
            "function f(x?: i32): boolean { const g = (): boolean => x === undefined; return g(); } export function main(): void { print(`${f()}`); }",
            "a lambda cannot test the optional parameter `x`",
            "function f(x?: i32): boolean { const absent = x === undefined; const g = (): boolean => absent; return g(); } export function main(): void { print(`${f()}`); }",
        ),
    ] {
        rejects(source, "S012", message);
        check_program(&[SourceFile::entry("optional.ts", control.to_string())])
            .unwrap_or_else(|errors| panic!("{control}: {errors:?}"));
    }
    // A mirror declaration, with its control.
    let mirror = |parameter: &str| {
        [
            SourceFile::entry("optional.ts", "export function main(): void {}".to_string()),
            SourceFile::ambient(
                "mirror.d.ts",
                format!("// @subscript-c-header include=\"probe.h\"\ndeclare function take({parameter}): void;\n"),
            ),
        ]
    };
    rejects_files(
        &mirror("x?: i32"),
        "S012",
        "a mirror declaration crosses the C ABI, which has no omitted argument; declare `x` without `?`",
    );
    check_program(&mirror("x: i32")).unwrap_or_else(|errors| panic!("mirror: {errors:?}"));
}

/// §406 rule 8: the form that the message of each nullable type gives
/// checks with no diagnostic when a program writes it. Cost: 32 checker
/// calls.
#[test]
fn the_suggested_form_of_rule_8_checks() {
    for ty in ["T", "T[] | null", "T | null"] {
        let member = if ty.contains("=>") {
            format!("({ty})")
        } else {
            ty.to_string()
        };
        let form = if ty.contains("null") {
            format!("x: {ty} = null")
        } else {
            format!("x: {member} | null = null")
        };
        let message = if ty.contains("null") {
            format!("an optional parameter of type `{ty}` has a `null` absence and an `undefined` absence; write `{form}`")
        } else {
            format!("an optional parameter of type `{ty}` names the type parameter `T`, a type argument can be a value type with another form of absence; write `{form}`")
        };
        for template in [
            "function f<T>(PARAM): i32 { return 0; }",
            "class C<T> { m(PARAM): i32 { return 0; } }",
            "class C<T> { constructor(PARAM) {} }",
        ] {
            let source = format!(
                "{} export function main(): void {{}}",
                template.replace("PARAM", &format!("x?: {ty}"))
            );
            rejects(&source, "S012", &message);
            let fixed = format!(
                "{} export function main(): void {{}}",
                template.replace("PARAM", &form)
            );
            check_program(&[SourceFile::entry("fixed.ts", fixed)]).expect("suggested generic form");
        }
    }
    let class =
        "class Box<T> { v: T; constructor(v: T) { this.v = v; } } class Plain { v: i32 = 1; }";
    for annotation in [
        "(a: u64, b: string) => void",
        "() => i32",
        "u8[]",
        "((a: i32) => void)[]",
        "Plain",
        "string",
        "Box<i32>",
    ] {
        let source = format!(
            "{class} function f(x?: ({annotation}) | null): u64 {{ return 0; }} export function main(): void {{}}"
        );
        let errors =
            check_program(&[SourceFile::entry("optional.ts", source.clone())]).expect_err(&source);
        let message = &errors.first().unwrap_or_else(|| panic!("{source}")).message;
        let form = message
            .split_once("write `")
            .and_then(|(_, rest)| rest.split_once('`'))
            .map(|(form, _)| form)
            .unwrap_or_else(|| panic!("{source}: {message}"));
        let written = format!(
            "{class} function f({form}): u64 {{ return 0; }} export function main(): void {{}}"
        );
        check_program(&[SourceFile::entry("optional.ts", written.clone())])
            .unwrap_or_else(|errors| panic!("{written}: {errors:?}"));
    }
}

/// §412 rules 1 and 2: forwarding reads the flag; an explicit absence has zero and false.
/// Cost: 1 checker call.
#[test]
fn optional_parameter_forwarding_carries_presence() {
    let source = "function g(a: i32, b?: u64, c?: u64): u64 { return b ?? 8; }
        function f(x?: u64): u64 { return g(1, (x)); }
        export function main(): void { print(`${f()} ${g(1, undefined, 4)}`); }";
    let module = check_program(&[SourceFile::entry("optional.ts", source.to_string())]).unwrap();
    let body = |name: &str| {
        &module
            .functions
            .iter()
            .find(|f| f.name == name)
            .unwrap()
            .body
    };
    let mut calls = Vec::new();
    call_arguments(body("f"), "g", &mut calls);
    assert!(
        matches!(&calls[0][2].kind, hir::ExprKind::Local(name, _, _) if name == "[[present#x]]")
    );
    calls.clear();
    call_arguments(body("main"), "g", &mut calls);
    assert!(matches!(calls[0][1].kind, hir::ExprKind::Zero));
    assert!(matches!(calls[0][2].kind, hir::ExprKind::Bool(false)));
    assert!(matches!(calls[0][4].kind, hir::ExprKind::Bool(true)));
    assert!(matches!(calls[0][3].kind, hir::ExprKind::Int(4)));
}

/// §412 rules 1 to 4: required arguments, lambdas, and other reads keep the diagnostic.
/// Cost: 8 checker calls.
#[test]
fn optional_parameter_controls_keep_the_read_check() {
    for source in [
        "function g(x: u64): u64 { return x; } function f(x?: u64): u64 { return g(x); }",
        "function g(x?: u64): u64 { return 0; } function f(x?: u64): u64 { const h = (): u64 => g(x); return h(); }",
        "function f(x?: u64, y?: u64): u64 { return x ?? y; }",
        "function f(x?: u64): u64 { return x; }",
        "function f(x?: u64): u64 { x ||= 3; return 0; }",
    ] {
        rejects(&format!("{source} export function main(): void {{}}"), "S100", READ_MESSAGE);
    }
    rejects(
        "function g(x: u64): void {} export function main(): void { g(undefined); }",
        "S012",
        "`undefined` is legal only",
    );
    rejects("function f(x?: u64): u64 { const d: u64 = 1; return d ?? x; } export function main(): void {}", "S100", "left operand");
    check_program(&[SourceFile::entry(
        "optional.ts",
        "function f(x?: u64): u64 { x ??= 4; return x; } export function main(): void {}"
            .to_string(),
    )])
    .unwrap();
}

/// §412 rule 3: the default call occurs only in the absent arm.
/// Cost: 1 checker call.
#[test]
fn optional_parameter_default_is_conditional() {
    let module = check_program(&[SourceFile::entry("optional.ts", "function d(): u64 { return 7; } function f(x?: u64): u64 { return x ?? d(); } export function main(): void {}".to_string())]).unwrap();
    let f = module.functions.iter().find(|f| f.name == "f").unwrap();
    let hir::Stmt::Return {
        value: Some(value), ..
    } = &f.body[0]
    else {
        panic!("{:?}", f.body);
    };
    let hir::ExprKind::Cond { cond, then, els } = &value.kind else {
        panic!("{value:?}");
    };
    assert!(matches!(cond.kind, hir::ExprKind::Local(..)));
    assert!(matches!(then.kind, hir::ExprKind::Local(..)));
    assert!(matches!(els.kind, hir::ExprKind::Call { .. }));
}

/// §412 rule 5: constraint calls fill an omitted optional method parameter.
/// Cost: 2 checker calls.
#[test]
fn optional_parameter_interface_suffix() {
    let source = "interface I { m(): u64; } class C implements I { m(a?: u64): u64 { return a ?? 7; } } function call<T extends I>(t: T): u64 { return t.m(); } export function main(): void { print(`${call(new C())}`); }";
    let module = check_program(&[SourceFile::entry("optional.ts", source.to_string())]).unwrap();
    let mut calls = Vec::new();
    for function in &module.functions {
        call_arguments(&function.body, "*", &mut calls);
    }
    assert!(calls.iter().any(|args| args.len() == 2
        && matches!(args[0].kind, hir::ExprKind::Zero)
        && matches!(args[1].kind, hir::ExprKind::Bool(false))));
    rejects(
        &source
            .replace("m(a?: u64)", "m(a: u64)")
            .replace("return a ?? 7", "return a"),
        "S100",
        "interface requires",
    );
}

/// §412 rules 1 and 2: inference checks optional arguments before the call loop.
/// Cost: 3 checker calls.
#[test]
fn optional_parameter_prechecked_arguments() {
    let source = "function g<T>(v: T, x?: u64): u64 { return x ?? 7; }
        function f(x?: u64): u64 { return g(1, x); }
        export function main(): void { print(`${f()} ${g(1, undefined)}`); }";
    let module = check_program(&[SourceFile::entry("optional.ts", source.to_string())]).unwrap();
    let f = module.functions.iter().find(|f| f.name == "f").unwrap();
    let mut calls = Vec::new();
    call_arguments(&f.body, "*", &mut calls);
    assert!(calls.iter().any(|args| args.len() == 3
        && matches!(&args[2].kind, hir::ExprKind::Local(name, _, _) if name == "[[present#x]]")));

    for argument in ["x", "undefined"] {
        rejects(&format!("function g<T>(v: T, x: u64): u64 {{ return x; }} function f(x?: u64): u64 {{ return g(1, {argument}); }} export function main(): void {{}}"), if argument == "x" { "S100" } else { "S012" }, if argument == "x" { READ_MESSAGE } else { "`undefined` is legal only" });
    }
}

/// §412 rule 4: a loop can run zero times. Cost: 2 checker calls.
#[test]
fn optional_default_in_loop_does_not_give_a_fact_after_loop() {
    let source = "function f(run: boolean, x?: u64): u64 { while (run) { x ??= 7; } return x; } export function main(): void {}";
    rejects(source, "S100", READ_MESSAGE);
    check_program(&[SourceFile::entry(
        "optional.ts",
        source.replace("return x;", "x ??= 7; return x;"),
    )])
    .unwrap();
}

/// §412 rules 1 and 3: parentheses preserve the optional parameter. Cost: 3 checker calls.
#[test]
fn parenthesized_optional_arguments_and_defaults_have_read_controls() {
    let source = "function g(x?: u64): u64 { return (x) ?? 7; } function f(x?: u64): u64 { return g((x)); } export function main(): void {}";
    check_program(&[SourceFile::entry("optional.ts", source.to_string())]).unwrap();
    rejects(
        &source.replace("return (x) ?? 7;", "return (x);"),
        "S100",
        READ_MESSAGE,
    );
    rejects(
        &source
            .replace("g(x?: u64)", "g(x: u64)")
            .replace("return (x) ?? 7;", "return x;"),
        "S100",
        READ_MESSAGE,
    );
}

/// §412.2: `x ?? d` with a presence fact has a left type that is not nullable.
/// Cost: 2 checker calls.
#[test]
fn nullish_on_a_present_optional_parameter_is_not_nullable() {
    let source = "function f(x?: u64): u64 { if (x !== undefined) { return x ?? 7; } return 0; } export function main(): void {}";
    rejects(source, "S100", "left operand");
    check_program(&[SourceFile::entry(
        "optional.ts",
        source.replace("x ?? 7", "x"),
    )])
    .unwrap();
}

/// §412.2: generic declarations retain the read and undefined sites.
/// Cost: 4 checker calls.
#[test]
fn generic_required_parameter_uses_declared_type() {
    absence_sites(
        "function show<T>(v: T): T { return v; }",
        "show",
        "function show(v: u64): u64 { return v; }",
    );
}

/// §412.2: function values retain the read and undefined sites.
/// Cost: 4 checker calls.
#[test]
fn function_value_required_parameter_retains_read_sites() {
    absence_sites(
        "const show = (v: u64 = 3): void => {};",
        "show",
        "function show(v: u64): void {}",
    );
}

/// §412.2: generic constructors retain the read and undefined sites.
/// Cost: 4 checker calls.
#[test]
fn generic_constructor_required_parameter_uses_declared_type() {
    absence_sites(
        "class G<T> { v: T; constructor(v: T) { this.v = v; } }",
        "new G",
        "class G { v: u64; constructor(v: u64) { this.v = v; } }",
    );
}

fn absence_sites(declaration: &str, callee: &str, concrete: &str) {
    use super::rejection::RejectionSite;
    for argument in ["x", "undefined"] {
        for (declaration, control) in [(declaration, false), (concrete, true)] {
            let source = format!("{declaration} function f(x?: u64): void {{ {callee}({argument}); }} export function main(): void {{}}");
            super::rejection_total::clear_reached();
            let errors = check_program(&[SourceFile::entry("optional.ts", source)]).unwrap_err();
            let expected = match (control, argument) {
                (true, "x") => RejectionSite::RequiredOptionalArgument,
                (true, _) => RejectionSite::RequiredUndefinedArgument,
                (false, "x") => RejectionSite::OptionalParameterRead,
                (false, _) => RejectionSite::UndefinedValue,
            };
            assert!(
                super::rejection_total::take_reached()
                    .iter()
                    .any(|(site, _, _)| *site == expected),
                "{expected:?}: {errors:?}"
            );
        }
    }
}

/// §412 rules 1 and 2: later stores do not change an earlier argument's presence.
/// Cost: 3 checker calls.
#[test]
fn inferred_argument_presence_precedes_later_stores() {
    for source in [
        "function log<T>(tag: T, before?: u64, after?: u64): u64 { return before ?? 0; } function f(x?: u64): u64 { return log(1, x, x ??= 5); }",
        "function log<T>(tag: T, before?: u64, after?: u64): u64 { return before ?? 0; } function f(x?: u64): u64 { return log(1, x, x = 5); }",
        "class B<T> { constructor(tag: T, before?: u64, after?: u64) {} } function f(x?: u64): B<u64> { return new B(1, x, x ??= 5); }",
    ] {
        let module = check_program(&[SourceFile::entry("optional.ts", format!("{source} export function main(): void {{}}"))]).unwrap();
        let f = module.functions.iter().find(|f| f.name == "f").unwrap();
        let hir::Stmt::Return { value: Some(value), .. } = &f.body[0] else { panic!("{:?}", f.body) };
        let args = match &value.kind {
            hir::ExprKind::Call { args, .. } | hir::ExprKind::New { args, .. } => args,
            _ => panic!("{value:?}"),
        };
        assert!(matches!(&args[2].kind, hir::ExprKind::Local(name, _, _) if name == "[[present#x]]"), "{args:?}");
    }
}

/// §412 rule 3: a rejected fallback prevents another nullish diagnostic.
/// Cost: 2 checker calls.
#[test]
fn rejected_optional_fallback_has_error_type() {
    let source =
        "function f(x?: u64, y?: u64): u64 { return x ?? y ?? 1; } export function main(): void {}";
    let errors =
        check_program(&[SourceFile::entry("optional.ts", source.to_string())]).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    check_program(&[SourceFile::entry(
        "optional.ts",
        source.replace("x ?? y ?? 1", "x ?? 1"),
    )])
    .unwrap();
}

/// compiler.md §416 rule 4: class null facts on both arms.
/// Cost: six checker calls.
#[test]
fn class_presence_facts() {
    for (body, accepted) in [
        ("if (a !== undefined) { return a.x; } return 0;", true),
        (
            "if (a === undefined) { return 0; } else { return a.x; }",
            true,
        ),
        ("if (a !== undefined) { return 0; } return a.x;", false),
        ("if (a === undefined) { return a.x; } return 0;", false),
    ] {
        let source = format!("class A {{ x: i32 = 7; }} function f(a?: A): i32 {{ {body} }} export function main(): void {{}}");
        if accepted {
            check_program(&[SourceFile::entry("class.ts", source)]).expect("presence fact");
        } else {
            rejects(&source, "S011", "!== undefined");
        }
    }
    for call in ["f()", "f(new A())"] {
        let source = format!("class A {{ x: i32 = 7; }} function f(a?: A): i32 {{ return a !== undefined ? a.x : 0; }} export function main(): void {{ print(`${{{call}}}`); }}");
        let module =
            check_program(&[SourceFile::entry("class.ts", source)]).expect("call presence");
        let main = &module
            .functions
            .iter()
            .find(|f| f.name == "main")
            .expect("main")
            .body;
        let mut calls = Vec::new();
        call_arguments(main, "f", &mut calls);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].len(), 1);
        if call == "f()" {
            assert!(matches!(calls[0][0].kind, hir::ExprKind::Null));
        }
    }
}

/// compiler.md §416 rule 5: nested type parameters have nullable forms.
/// Cost: three checker calls.
#[test]
fn nested_optional_type_parameters_are_accepted() {
    for ty in ["T[]", "Box<T>"] {
        check_program(&[SourceFile::entry("generic.ts", format!("class Box<T> {{ value: T; constructor(value: T) {{ this.value = value; }} }} function f<T>(x?: {ty}): void {{}} export function main(): void {{}}"))]).unwrap();
    }
    check_program(&[SourceFile::entry("default.ts", "function f<T>(value: T, x: T = value): T { return x; } export function main(): void { print(`${f<i32>(1)}`); }")]).expect("type parameter default");
}

/// compiler.md §416 rules 1 and 3. Cost: one checker call.
#[test]
fn reference_optional_parameter_has_one_nullable_parameter() {
    let module = check_program(&[SourceFile::entry("reference.ts", "class A { x: i32 = 1; } function f(a?: A): void {} export function main(): void { const m = new Map<string, A>(); f(m.get(\"a\")); f(); }")]).unwrap();
    let f = module.functions.iter().find(|f| f.name == "f").unwrap();
    assert_eq!(f.params.len(), 1);
    assert!(matches!(f.params[0].ty, crate::types::Type::Nullable(..)));
    assert!(matches!(
        f.params[0].default.as_ref().unwrap().kind,
        hir::ExprKind::Null
    ));
}

/// compiler.md §416 rules 2 and 5. Cost: three checker calls.
#[test]
fn reference_generics_and_presence_only_handles() {
    for declaration in [
        "function f<T>(cb?: (v: T) => T): void {}",
        "function f<T>(m?: Map<string, T>): void {}",
    ] {
        check_program(&[SourceFile::entry(
            "generic.ts",
            format!("{declaration} export function main(): void {{ f<i32>(); }}"),
        )])
        .unwrap();
    }
    let module = check_program(&[SourceFile::entry(
        "promise.ts",
        "function f(p?: Promise<i32>): void {} export function main(): void { f(); }",
    )])
    .unwrap();
    let f = module.functions.iter().find(|f| f.name == "f").unwrap();
    assert_eq!(f.params.len(), 2);
    assert_eq!(f.params[1].name, "[[present#p]]");
}

/// compiler.md §416 rule 6: a trailing absence is a direct null value;
/// after an omitted source default, §256 fills both defaults, including
/// one default-function call for the null value, as for `A | null = null`.
/// Cost: three checker calls, no subprocess or native execution.
#[test]
fn omitted_reference_argument_has_the_nullable_default_cost() {
    for (declaration, argument_count) in [
        ("a?: A", 1),
        ("n: i32 = 1, a?: A", 0),
        ("n: i32 = 1, a: A | null = null", 0),
    ] {
        let source = format!("class A {{}} function f({declaration}): void {{}} export function main(): void {{ f(); }}");
        let module = check_program(&[SourceFile::entry("cost.ts", source)]).unwrap();
        let params = parameters(&module, "f");
        assert_eq!(params.len(), if argument_count == 1 { 1 } else { 2 });
        assert_eq!(
            params.last().unwrap().ty.absence(),
            Some(crate::types::Absence::Null)
        );
        assert!(matches!(
            params.last().unwrap().default.as_ref().unwrap().kind,
            hir::ExprKind::Null
        ));
        if argument_count == 0 {
            assert!(params[0].default.is_some());
        }
        let main = module.functions.iter().find(|f| f.name == "main").unwrap();
        let mut calls = Vec::new();
        call_arguments(&main.body, "f", &mut calls);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].len(), argument_count);
        if argument_count == 1 {
            assert!(matches!(calls[0][0].kind, hir::ExprKind::Null));
        }
    }
}

/// §416 rules 5, 7, and 8. Cost: 17 in-process checker calls.
#[test]
fn reference_optional_review_cases() {
    for (ty, body, ret) in [
        ("A", "return a?.x ?? -1;", "i32"),
        ("string", "return a?.length ?? -1;", "i32"),
        ("(v: i32) => void", "", "void"),
        ("i32[]", "return a?.length ?? -1;", "i32"),
    ] {
        let source = format!("class A {{ x: i32 = 7; }} interface I {{ m(a: {ty}): {ret}; }} class C implements I {{ m(a?: {ty}): {ret} {{ {body} }} }} export function main(): void {{}}");
        check_program(&[SourceFile::entry("review.ts", source)]).unwrap();
    }
    for decl in [
        "function g<T extends HasX>(q?: T): i32 { return 0; }",
        "class C { m<T extends HasX>(q?: T): i32 { return 0; } }",
        "class L<T extends HasX> { constructor(v?: T) {} }",
        "function f<K extends string>(m: i32, k?: K): void {}",
    ] {
        super::rejection_total::clear_reached();
        let source =
            format!("class HasX {{ x: i32 = 1; }} {decl} export function main(): void {{}}");
        assert!(check_program(&[SourceFile::entry("review.ts", source)]).is_err());
        assert!(super::rejection_total::take_reached()
            .iter()
            .any(|(site, _, _)| *site == super::rejection::RejectionSite::OptionalTypeParameter));
    }
    for decl in [
        "export function tick(name?: string): void {}",
        "function f(a?: A): void {} const v = f;",
        "const f = (a?: A): void => {};",
        "interface I { m(a?: A): void; }",
        "function f(a?: A | null): void {}",
        "function w(i: Inbox<A>, o: Outbox<A>, a?: A): void {} function f(): void { Worker.spawn<A, A>(w); }",
        "interface I { m(a: A): void; } class B { y: string = \"b\"; } class C implements I { m(a?: B): void {} }",
    ] {
        assert!(check_program(&[SourceFile::entry("review.ts", format!("class A {{ x: i32 = 7; }} {decl}"))]).is_err(), "{decl}");
    }
    for arg in ["ys", "m.get(\"a\")"] {
        let source = format!("function g<T>(xs?: T[]): i32 {{ return xs !== undefined ? xs.length : -1; }} function h(ys?: i32[]): i32 {{ const m = new Map<string, i32[]>(); return g({arg}); }} export function main(): void {{}}");
        check_program(&[SourceFile::entry("review.ts", source)]).unwrap();
    }
}

/// §416 rule 1: the slot reads the declaration. Cost: one checker call and two HIR walks.
#[test]
fn undefined_parameter_without_question_token_is_storage() {
    let mut module = check_program(&[SourceFile::entry(
        "slot.ts",
        "class A {} function f(a?: A): void {} export function main(): void {}",
    )])
    .unwrap();
    let parameter = &mut module
        .functions
        .iter_mut()
        .find(|f| f.name == "f")
        .unwrap()
        .params[0];
    let ty = match &parameter.ty {
        crate::types::Type::Nullable(inner, _) => {
            crate::types::Type::Nullable(inner.clone(), crate::types::Absence::Undefined)
        }
        _ => panic!("reference parameter"),
    };
    *parameter = hir::Param::new("a", ty, parameter.pos.clone());
    assert!(!super::undefined_spelling::outside_value_diagnostics(&mut module).is_empty());
}

/// §416 rule 8: multiple parameters and async methods. Cost: two checker calls.
#[test]
fn optional_string_and_async_methods_implement_required_members() {
    for source in [
        "interface I { log(msg: string, tag: string): void; } class C implements I { log(msg: string, tag?: string): void {} }",
        "interface I { load(url: string): Promise<i32>; } class C implements I { async load(url?: string): Promise<i32> { return 1; } }",
    ] {
        check_program(&[SourceFile::entry("method.ts", format!("{source} export function main(): void {{}}"))]).unwrap();
    }
}

/// §416 rule 9: absence diagnostics apply to every value. Cost: twelve checker calls.
#[test]
fn reference_absence_diagnostics_name_the_test() {
    for body in [
        "function f(a?: A): A { return a; }",
        "function req(a: A): void {} function f(a?: A): void { req(a); }",
        "class C { a: A = new A(); f(a?: A): void { this.a = a; } }",
        "function f(a?: A): void { const xs: A[] = []; xs.push(a); }",
        "function f(cb?: () => i32): i32 { return cb(); }",
        "function f(a?: A): i32 { return a!.x; }",
        "function f(d: A = new A()): i32 { return d.x; } function h(a?: A): i32 { return f(a); }",
        "function result(): A | undefined { return undefined; } function f(): A { const a = result(); return a; }",
    ] {
        let errors = check_program(&[SourceFile::entry(
            "message.ts",
            format!("class A {{ x: i32 = 7; }} {body}"),
        )])
        .unwrap_err();
        assert!(
            errors
                .iter()
                .any(|error| error.message.contains("!== undefined")),
            "{errors:?}"
        );
    }
    rejects(
        "class A {} function f(a?: A): void { a = undefined; }",
        "S012",
        "becomes absent only when a call omits its argument",
    );
    for constraint in ["", " extends A", " extends string"] {
        check_program(&[SourceFile::entry(
            "default.ts",
            format!("class A {{}} function f<T{constraint}>(x: T | null = null): void {{}}"),
        )])
        .unwrap();
    }
}

/// §429: nullable arguments carry the reserved absence; integers carry a false flag.
/// Cost: three checker calls.
#[test]
fn absent_alias_call_uses_its_absence_representation() {
    for (ty, prelude) in [
        ("A", "type A = \"x\" | \"y\";"),
        ("W", "type W = CEnum<{ x: -1; y: 9; }>;"),
        ("i32", ""),
    ] {
        let source = format!("{prelude} function f<T>(v: T, a?: {ty}): void {{}} export function main(): void {{ f<i32>(1); f(1, undefined); }}");
        let module = check_program(&[SourceFile::entry("optional.ts", source)]).unwrap();
        let main = module.functions.iter().find(|f| f.name == "main").unwrap();
        let mut calls = Vec::new();
        call_arguments(&main.body, "*", &mut calls);
        assert_eq!(calls.len(), 2);
        for args in calls {
            if ty != "i32" {
                assert_eq!(args.len(), 2);
                let alias = module
                    .string_aliases
                    .iter()
                    .find(|alias| alias.name == ty)
                    .unwrap();
                // Wire values -1 and 9 leave i32::MIN free; plain members reserve -1 (§52).
                let expected = if ty == "W" { i64::from(i32::MIN) } else { -1 };
                assert_eq!(alias.absence_discriminant(), expected);
                assert!(matches!(args[1].kind, hir::ExprKind::Int(value) if value == expected));
            } else {
                assert!(matches!(args[1].kind, hir::ExprKind::Zero));
                assert!(matches!(args[2].kind, hir::ExprKind::Bool(false)));
            }
        }
    }
}

/// §436: a declaration without a body cannot carry a default.
#[test]
fn bodyless_defaults() {
    let files = [SourceFile::entry(
        "main.ts",
        "interface I { m(x:i32=3):i32; }",
    )];
    let errors = check_program(&files).expect_err("a bodyless default is invalid");
    let rendered = crate::render_diagnostics(&files, &errors);
    assert!(rendered.contains("= subscript:"));
    assert!(!rendered.contains("= TypeScript accepts:"));
    rejects("interface I { m(x:i32=3):i32; }", "S100", "parameter `x`");
    rejects("type F=(x:i32=3)=>i32;", "S100", "parameter `x`");
    rejects(
        "class C { v: i32; constructor(a: i32 = 3); constructor(a: i32) { this.v = a; } }",
        "S100",
        "parameter `a`",
    );
    check_program(&[SourceFile::entry("main.ts", "interface I { m(x:i32):i32; } class C implements I { m(x:i32=3):i32{return x;} } type F=(x:i32)=>i32;")]).expect("body defaults are valid");
}

/// §436: only null-spelled alias places accept null literals.
#[test]
fn optional_alias_null() {
    for alias in ["type A=\"x\"|\"y\";", "type A=CEnum<{x:0;y:1}>;"] {
        for argument in ["null", "true ? null : \"x\""] {
            rejects(
                &format!("{alias} function f(v?:A):void{{}} f({argument});"),
                "S100",
                "null",
            );
        }
        check_program(&[SourceFile::entry("main.ts", format!("{alias} function f(v?:A):void{{}} function n(v:A|null):void{{}} f();f(\"x\");f(undefined);n(null);n(true ? null : \"x\");"))]).expect("valid alias arguments");
    }
}
