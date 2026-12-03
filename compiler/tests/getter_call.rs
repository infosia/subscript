//! Test file cost (debug): 38 checker calls, measured 0.45 s; no native build.
//! A call of a getter calls the value that the getter returns
//! (compiler.md §381). Each test pairs a form with a control of the same
//! shape that gives the other result.
//!
//! Cost: each test checks two to eight programs of a few lines with
//! `check_program` only. No test builds or runs code; the corpus entry
//! a534 runs the forms in each tier.
//!
//! `tsc` 5.9.2 (`--strict`, with `prelude/lang.d.ts`) on each program of
//! this file, measured: it accepts each program that this file accepts.
//! It rejects each instance and static getter call of type
//! `i32` (TS6234), a wrong argument count (TS2554), a wrong argument type
//! (TS2345), a result of a wrong type (TS2322), a `private` getter call
//! and read from outside (TS2341), and the getter forms of the dispatch
//! control (TS2322, TS2349). Two rejected programs are accepted by `tsc`:
//! the `const` lambda with a storing value class getter call (§375, C5),
//! and `await` of a getter value that returns no handle, which the await
//! of a field value also rejects.

use subscript_compiler::{check_program, hir, Diagnostic, RuleCode, SourceFile};

const PRELUDE: &str = "let n: i32 = 0;\nfunction hd(): void { n += 1; }\n";

fn check(source: &str) -> Result<hir::Module, Vec<Diagnostic>> {
    check_program(&[SourceFile::new("test.ts", format!("{PRELUDE}{source}"))])
}

fn accepts(source: &str) {
    if let Err(diagnostics) = check(source) {
        panic!("the program must check: {diagnostics:?}\n{source}");
    }
}

/// The one diagnostic of a rejected program. `line` counts from the
/// first line of `source`.
fn rejects(source: &str, code: RuleCode, line: u32) -> Diagnostic {
    let diagnostics = match check(source) {
        Ok(_) => panic!("the program must fail:\n{source}"),
        Err(diagnostics) => diagnostics,
    };
    assert_eq!(diagnostics.len(), 1, "diagnostics: {diagnostics:?}");
    let diagnostic = diagnostics.into_iter().next().expect("one diagnostic");
    assert_eq!(diagnostic.code, code, "{diagnostic:?}");
    assert_eq!(diagnostic.pos.line, line + 2, "{diagnostic:?}");
    diagnostic
}

fn rejects_getter_call(source: &str, line: u32) {
    let diagnostic = rejects(source, RuleCode::S100, line);
    assert_eq!(
        diagnostic.message,
        "`g` is a getter of type `i32`, not a method; read it with no call: `.g`, not `.g()`"
    );
}

/// Rule 4: each receiver form calls the value of a getter of a function
/// type. The control is the same receiver form with a getter of type
/// `i32`, which rule 3 rejects.
#[test]
fn each_receiver_form_calls_the_value_of_the_getter() {
    let forms = [
        // A local.
        "export function main(): void { const h = new H(); h.g(); }\n",
        // `this`.
        "class U { h: H = new H(); run(): void { this.h.g(); } }\nexport function main(): void { new U().run(); }\n",
        // A field path.
        "class O { h: H = new H(); }\nclass P { o: O = new O(); }\nexport function main(): void { const p = new P(); p.o.h.g(); }\n",
        // A call result.
        "function mk(): H { return new H(); }\nexport function main(): void { mk().g(); }\n",
    ];
    for form in forms {
        accepts(&format!(
            "class H {{ get g(): () => void {{ return hd; }} }}\n{form}"
        ));
        let call = form.lines().position(|text| text.contains(".g()"));
        let line = call.expect("a call of `g`") as u32 + 2;
        rejects_getter_call(
            &format!("class H {{ get g(): i32 {{ return 1; }} }}\n{form}"),
            line,
        );
    }
    // `this` as the receiver of the getter itself.
    accepts("class H { get g(): () => void { return hd; } run(): void { this.g(); } }\nexport function main(): void { new H().run(); }\n");
    rejects_getter_call(
        "class H { get g(): i32 { return 1; } run(): void { this.g(); } }\nexport function main(): void { new H().run(); }\n",
        1,
    );
}

/// Rule 1: the result of the call is the result of the value, not the
/// value. The control reads the getter with no call.
#[test]
fn the_call_has_the_result_of_the_value() {
    let class = "class H { get s(): () => i32 { return (): i32 => 7; } }\n";
    accepts(&format!(
        "{class}export function main(): void {{ const h = new H(); const v: i32 = h.s(); print(`${{v}}`); }}\n"
    ));
    accepts(&format!(
        "{class}export function main(): void {{ const h = new H(); const f: () => i32 = h.s; print(`${{f()}}`); }}\n"
    ));
    rejects(
        &format!("{class}export function main(): void {{ const h = new H(); const f: () => i32 = h.s(); }}\n"),
        RuleCode::S100,
        2,
    );
    // A result used with a wrong type.
    rejects(
        &format!("{class}export function main(): void {{ const h = new H(); const v: string = h.s(); }}\n"),
        RuleCode::S100,
        2,
    );
}

/// Rule 2: the value has the rules of an indirect call.
#[test]
fn the_value_has_the_rules_of_an_indirect_call() {
    let class = "function add(a: i32, b: i32): i32 { return a + b; }\nclass H { get op(): (a: i32, b: i32) => i32 { return add; } }\n";
    accepts(&format!(
        "{class}export function main(): void {{ const h = new H(); print(`${{h.op(2, 3)}}`); }}\n"
    ));
    // A wrong argument count.
    let count = rejects(
        &format!(
            "{class}export function main(): void {{ const h = new H(); print(`${{h.op(2)}}`); }}\n"
        ),
        RuleCode::S100,
        3,
    );
    assert!(
        count.message.contains("expects 2 argument(s), got 1"),
        "{count:?}"
    );
    // A wrong argument type.
    let ty = rejects(
        &format!("{class}export function main(): void {{ const h = new H(); print(`${{h.op(2, \"x\")}}`); }}\n"),
        RuleCode::S100,
        3,
    );
    assert!(ty.message.contains("expects `i32`, got `string`"), "{ty:?}");
}

/// Rule 3 for an instance and a static getter. The control is the same
/// getter with a function type.
#[test]
fn a_getter_of_a_type_that_is_not_a_function_type_is_rejected() {
    rejects_getter_call(
        "class H { get g(): i32 { return 1; } }\nexport function main(): void { const h = new H(); h.g(); }\n",
        2,
    );
    accepts("class H { get g(): () => void { return hd; } }\nexport function main(): void { const h = new H(); h.g(); }\n");
    rejects_getter_call(
        "class H { static get g(): i32 { return 1; } }\nexport function main(): void { H.g(); }\n",
        2,
    );
    accepts("class H { static get g(): () => void { return hd; } }\nexport function main(): void { H.g(); }\n");
    // An argument of a rejected call is still checked.
    let diagnostics = check(
        "class H { get g(): i32 { return 1; } }\nexport function main(): void { const h = new H(); h.g(missing); }\n",
    )
    .expect_err("the program must fail");
    assert_eq!(diagnostics.len(), 2, "diagnostics: {diagnostics:?}");
}

/// Rule 6 and §375 rule 3: a getter of a value class that stores
/// through `this` stores at a call. A staying lambda takes the binding
/// by reference, as does a called lambda (compiler.md §387 rule 3).
/// The control is a getter that does not store.
#[test]
fn a_storing_value_class_getter_call_is_a_path_store() {
    let storing = "@ValueType class V { x: i32 = 0; get g(): () => i32 { this.x += 1; const x = this.x; return (): i32 => x; } }\n";
    let reading = "@ValueType class V { x: i32 = 0; get g(): () => i32 { const x = this.x; return (): i32 => x; } }\n";
    let staying = "export function main(): void { const w = new V(); [1, 2].forEach((k: i32): void => { w.g(); }); print(`${w.x}`); }\n";
    let copied = "export function main(): void {\n  const w = new V();\n  const read = (): i32 => w.x;\n  w.g();\n  print(`${read()}`);\n}\n";
    accepts(&format!("{storing}{staying}"));
    accepts(&format!("{reading}{staying}"));
    accepts(&format!("{storing}{copied}"));
    let leaving = copied.replace("  w.g();", "  const escaped = read;\n  w.g();");
    let diagnostic = rejects(&format!("{storing}{leaving}"), RuleCode::S009, 4);
    assert!(
        diagnostic
            .message
            .contains("a value type with a store to its storage at line 8"),
        "{diagnostic:?}"
    );
    accepts(&format!("{reading}{copied}"));
}

/// Rule 6: a `private` getter called from outside its class is rejected
/// as a read is. The control calls it from inside the class.
#[test]
fn a_private_getter_call_has_the_access_rule_of_a_read() {
    let class =
        "class H { private get g(): () => void { return hd; } run(): void { this.g(); } }\n";
    accepts(&format!(
        "{class}export function main(): void {{ new H().run(); }}\n"
    ));
    let call = rejects(
        &format!("{class}export function main(): void {{ const h = new H(); h.g(); }}\n"),
        RuleCode::S100,
        2,
    );
    let read = rejects(
        &format!("{class}export function main(): void {{ const h = new H(); const f = h.g; }}\n"),
        RuleCode::S100,
        2,
    );
    assert_eq!(call.message, read.message);
}

/// The control of the dispatch: a method of the same shape returns the
/// function value, and the getter call returns the result of the value.
#[test]
fn a_method_of_the_same_shape_returns_the_function_value() {
    let method = "class H { g(): () => void { return hd; } }\n";
    let getter = "class H { get g(): () => void { return hd; } }\n";
    let keep =
        "export function main(): void { const h = new H(); const f: () => void = h.g(); f(); }\n";
    accepts(&format!("{method}{keep}"));
    rejects(&format!("{getter}{keep}"), RuleCode::S100, 2);
    let twice = "export function main(): void { const h = new H(); h.g()(); }\n";
    accepts(&format!("{method}{twice}"));
    rejects(&format!("{getter}{twice}"), RuleCode::S100, 2);
}

/// Rule 1 for an awaited call: the getter value is an async function.
/// The control is a getter of a synchronous function value.
#[test]
fn an_awaited_getter_call_awaits_the_value() {
    accepts("class H { get g(): () => Promise<void> { return async (): Promise<void> => { n += 1; }; } }\nexport async function main(): Promise<void> { const h = new H(); await h.g(); }\n");
    let diagnostic = rejects(
        "class H { get g(): () => void { return hd; } }\nexport async function main(): Promise<void> { const h = new H(); await h.g(); }\n",
        RuleCode::S100,
        2,
    );
    assert_eq!(
        diagnostic.message,
        "await requires a call that returns an async handle"
    );
}

fn main_call(source: &str) -> hir::Expr {
    let module = match check(source) {
        Ok(module) => module,
        Err(diagnostics) => panic!("the program must check: {diagnostics:?}"),
    };
    let main = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .expect("main function");
    main.body
        .iter()
        .find_map(|statement| match statement {
            hir::Stmt::Expr(expression) => Some(expression.clone()),
            _ => None,
        })
        .expect("an expression statement")
}

/// Acceptance item 5: the call is an indirect call of a getter read, and
/// the receiver is evaluated one time. The control spells the read as a
/// method call; the aligned columns keep each position equal.
#[test]
fn the_call_is_an_indirect_call_of_a_getter_read() {
    let sugar = "class H { get g(): (a: i32) => void { return (a: i32): void => {}; } }\nexport function main(): void { const h = new H(); h.g  (1); }\n";
    let spelled = "class H {     g(): (a: i32) => void { return (a: i32): void => {}; } }\nexport function main(): void { const h = new H(); h.g()(1); }\n";
    let call = main_call(sugar);
    assert_eq!(call, main_call(spelled));
    let hir::ExprKind::Call {
        callee: hir::Callee::Value(value),
        args,
        ..
    } = &call.kind
    else {
        panic!("an indirect call: {call:?}");
    };
    assert_eq!(args.len(), 1);
    let hir::ExprKind::Call {
        callee: hir::Callee::Method { recv, name },
        args: read_args,
        ..
    } = &value.kind
    else {
        panic!("a getter read: {value:?}");
    };
    assert!(read_args.is_empty());
    assert_eq!(name.source_name(), "g");
    assert!(
        matches!(&recv.kind, hir::ExprKind::Local(local, ..) if local == "h"),
        "{recv:?}"
    );
}
