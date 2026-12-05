//! compiler.md §406: an optional parameter of a value type is absent or a value.
//! Test module cost (debug): 87 in-process checker calls, no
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
            callee: hir::Callee::Func(symbol),
            args,
            ..
        } = &value.kind
        {
            if hir::source_name(symbol.full_text()) == callee {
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
            "function f(x?: i32): i32 { return 0; } export function main(): void { print(`${f(undefined)}`); }".to_string(),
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
/// Cost: 38 checker calls.
#[test]
fn each_place_of_rule_8_keeps_the_rejection() {
    for (source, message, control) in [
        // A `T` that is not a value type.
        (
            "function f(x?: string): i32 { return 0; } export function main(): void {}",
            "an optional parameter of type `string` implies `undefined`; write `x: string | null = null`",
            "function f(x: string | null = null): i32 { return 0; } export function main(): void {}",
        ),
        (
            "class Box { v: i32 = 1; } function f(b?: Box): i32 { return 0; } export function main(): void {}",
            "write `b: Box | null = null`",
            "class Box { v: i32 = 1; } function f(b: Box | null = null): i32 { return 0; } export function main(): void {}",
        ),
        (
            "function f(x?: i32[]): i32 { return 0; } export function main(): void {}",
            "write `x: i32[] | null = null`",
            "function f(x: i32[] | null = null): i32 { return 0; } export function main(): void {}",
        ),
        (
            "function f(g?: () => i32): i32 { return 0; } export function main(): void {}",
            "write `g: (() => i32) | null = null`",
            "function f(g: (() => i32) | null = null): i32 { return 0; } export function main(): void {}",
        ),
        (
            "function f(x?: (a: u64, b: string) => void): u64 { return 0; } export function main(): void {}",
            "an optional parameter of type `(a: u64, b: string) => void` implies `undefined`; write `x: ((a: u64, b: string) => void) | null = null`",
            "function f(x: ((a: u64, b: string) => void) | null = null): u64 { return 0; } export function main(): void {}",
        ),
        (
            "function f<T>(x?: T): i32 { return 0; } export function main(): void { print(`${f<i32>()}`); }",
            "an optional parameter needs a value type, and `T` is not one; give `x` a default value",
            "function f<T>(x: i32 = 0): i32 { return 0; } export function main(): void { print(`${f<i32>()}`); }",
        ),
        (
            "function f(x?: FixedArray<i32, 2>): i32 { return 0; } export function main(): void {}",
            "and `FixedArray<i32, 2>` is not one",
            "function f(x?: i32): i32 { return 0; } export function main(): void {}",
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
/// checks with no diagnostic when a program writes it. Cost: 14 checker
/// calls.
#[test]
fn the_suggested_form_of_rule_8_checks() {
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
            "{class} function f(x?: {annotation}): u64 {{ return 0; }} export function main(): void {{}}"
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

/// §406 rule 4: `??=` and `??` on an optional parameter with no presence
/// fact give the read diagnostic only. Cost: 2 checker calls.
#[test]
fn a_nullish_operator_gives_the_read_diagnostic_only() {
    for body in ["x ??= 2; return 0;", "return x ?? 3;"] {
        let source =
            format!("function f(x?: i32): i32 {{ {body} }} export function main(): void {{}}");
        let errors =
            check_program(&[SourceFile::entry("optional.ts", source.clone())]).expect_err(&source);
        assert!(
            errors.len() == 1 && errors[0].message.contains(READ_MESSAGE),
            "{source}: {errors:?}"
        );
    }
}
