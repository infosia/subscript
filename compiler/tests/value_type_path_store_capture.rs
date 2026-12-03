//! Test file cost (debug): 184 checker calls, measured 0.98 s; no native build.
//! A store to the storage of a value type binding is an assignment of the
//! binding for the capture rule (compiler.md §375 rules 1 to 13). Each case
//! has a control of the same shape that gives the other result. A test
//! that pins "accepted" reads the checker result only.
//!
//! Cost (debug): 135 checker calls in the test process; no native build.

use subscript_compiler::hir::ArrFn;
use subscript_compiler::{check_program, Diagnostic, RuleCode, SourceFile};

const PRELUDE: &str = "@ValueType class V {\n\
x: i32 = 0;\n\
bump(): void { this.x += 10; }\n\
read(): i32 { return this.x; }\n\
twice(): void { this.bump(); this.bump(); }\n\
both(): i32 { return this.read() + this.read(); }\n\
ping(n: i32): void { if (n > 0) { this.pong(n - 1); } else { this.x = 1; } }\n\
pong(n: i32): void { if (n > 0) { this.ping(n - 1); } }\n\
qa(n: i32): i32 { return n > 0 ? this.qb(n - 1) : 0; }\n\
qb(n: i32): i32 { return n > 0 ? this.qa(n - 1) : this.x; }\n\
get grow(): i32 { this.x += 1; return this.x; }\n\
get look(): i32 { return this.x; }\n\
sbump(): void { (this satisfies V).x += 1; }\n\
sread(): i32 { return (this satisfies V).x; }\n\
}\n\
@ValueType class P {\n\
v: V = new V();\n\
poke(): void { this.v.bump(); }\n\
peek(): i32 { return this.v.read(); }\n\
}\n\
@ValueType class Q { p: P = new P(); }\n\
class Box { n: i32 = 0; constructor(n: i32) { this.n = n; } }\n\
function run(f: () => void): void { f(); }\n";

/// The text of the rule 7 site.
const PATH_STORE_TEXT: &str = "a value type with a store to its storage at line";

fn check(source: &str) -> Result<(), Vec<Diagnostic>> {
    check_program(&[SourceFile::new("path_store.ts", source)]).map(|_| ())
}

/// The program with `body` as the body of an async `main`.
fn program(body: &str) -> String {
    format!(
        "{PRELUDE}export async function main(): Promise<void> {{\nconst xs: i32[] = [1, 2];\n{body}\n}}\n"
    )
}

fn diagnostics(source: &str) -> Vec<Diagnostic> {
    check(source).err().unwrap_or_default()
}

fn accepted(body: &str) {
    let source = program(body);
    check(&source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"));
}

/// Asserts that each diagnostic of `body` is S009 with the rule 7 text, and
/// returns the messages.
fn path_store_rejected(body: &str) -> Vec<String> {
    let called = body.replace(" const escaped = g;", "");
    if called != body && !called.contains("(g)") && !called.contains("(g,") {
        accepted(&called);
    }
    let source = program(body);
    let found = diagnostics(&source);
    assert!(
        !found.is_empty()
            && found
                .iter()
                .all(|d| d.code == RuleCode::S009 && d.message.contains(PATH_STORE_TEXT)),
        "{source}: {found:?}"
    );
    found.into_iter().map(|d| d.message).collect()
}

// Rule 1: each store form at the end of a field path, an element path, and
// nested paths of two and of three steps, after a `const` lambda that reads
// the place. The control is the same shape with a read in place of the
// store.
// Cost (debug): 56 checker calls; no native build.
#[test]
fn rule_1_each_store_form_and_each_path() {
    // (the declaration, the place)
    let paths = [
        ("const r = new V();", "r.x"),
        ("const r: FixedArray<i32, 2> = [0, 0];", "r[0]"),
        ("const r = new P();", "r.v.x"),
        ("const r = new Q();", "r.p.v.x"),
        ("const r: FixedArray<V, 2> = [new V(), new V()];", "r[1].x"),
        ("const r = new V();", "(r satisfies V).x"),
        (
            "const r: FixedArray<i32, 2> = [0, 0];",
            "(r satisfies FixedArray<i32, 2>)[0]",
        ),
    ];
    for (declaration, place) in paths {
        for store in ["PLACE = 5;", "PLACE += 5;", "PLACE++;", "--PLACE;"] {
            let body = |statement: &str| {
                format!(
                    "{declaration}\nconst g = (): i32 => {place}; const escaped = g;\n{}\nprint(`${{g()}}`);",
                    statement.replace("PLACE", place)
                )
            };
            path_store_rejected(&body(store));
            // Control: a read of the same place.
            accepted(&body("const t: i32 = PLACE;\nprint(`${t}`);"));
        }
    }
}

// Rule 2: a step through a reference ends the path. A store to a field of a
// reference element is not a path store of the `FixedArray`; a store of the
// element itself is one.
// Cost (debug): 4 checker calls; no native build.
#[test]
fn rule_2_a_step_through_a_reference_ends_the_path() {
    let setup = "const a: FixedArray<Box, 2> = [new Box(1), new Box(2)];\n";
    accepted(&format!(
        "{setup}const g = (): void => {{ a[0].n += 10; const escaped = g; }};\ng();\nprint(`${{a[0].n}}`);"
    ));
    accepted(&format!(
        "{setup}const g = (): i32 => a[0].n; const escaped = g;\na[0].n = 7;\nprint(`${{g()}}`);"
    ));
    // Control: the same shapes with a store of the element.
    path_store_rejected(&format!(
        "{setup}const g = (): void => {{ a[0] = new Box(11); const escaped = g; }};\ng();\nprint(`${{a[0].n}}`);"
    ));
    path_store_rejected(&format!(
        "{setup}const g = (): i32 => a[0].n; const escaped = g;\na[0] = new Box(7);\nprint(`${{g()}}`);"
    ));
}

// Rules 3 and 4: a call of a method that stores through `this` is a path
// store of its receiver, and a read of a read accessor that stores is one.
// The fact follows calls between methods, also mutual recursion. Each row
// has a control of the same shape with a member that does not store.
// Cost (debug): 16 checker calls; no native build.
#[test]
fn rules_3_and_4_methods_that_store_through_this() {
    // (the declaration, the read in the lambda, the use that stores, the
    // same use of a member that does not store)
    let rows = [
        ("const r = new V();", "r.x", "r.bump();", "r.read();"),
        ("const r = new V();", "r.x", "r.twice();", "r.both();"),
        ("const r = new V();", "r.x", "r.ping(3);", "r.qa(3);"),
        ("const r = new P();", "r.v.x", "r.v.bump();", "r.v.read();"),
        ("const r = new P();", "r.v.x", "r.poke();", "r.peek();"),
        (
            "const r = new V();",
            "r.x",
            "const t: i32 = r.grow;",
            "const t: i32 = r.look;",
        ),
        (
            "const r = new V();",
            "r.x",
            "(r satisfies V).bump();",
            "(r satisfies V).read();",
        ),
        ("const r = new V();", "r.x", "r.sbump();", "r.sread();"),
    ];
    for (declaration, read, stores, control) in rows {
        let body = |statement: &str| {
            format!("{declaration}\nconst g = (): i32 => {read}; const escaped = g;\n{statement}\nprint(`${{g()}}`);")
        };
        path_store_rejected(&body(stores));
        accepted(&body(control));
    }
}

// Rule 5: each binding kind and each position of the store. The control
// of each row is the same program with no store.
// Cost (debug): 16 checker calls; no native build.
#[test]
fn rule_5_each_binding_kind_and_each_position() {
    // Each binding kind, with the store after a `const` lambda.
    let kinds = [
        "const w = new V();\nconst g = (): i32 => w.x; const escaped = g;\nSTORE\nprint(`${g()}`);",
        "let w = new V();\nconst g = (): i32 => w.x; const escaped = g;\nSTORE\nprint(`${g()}`);",
        "const vs: V[] = [new V()];\nfor (const w of vs) {\nconst g = (): i32 => w.x; const escaped = g;\nSTORE\nprint(`${g()}`);\n}",
        "const vs: V[] = [new V()];\nconst [w] = vs;\nconst g = (): i32 => w.x; const escaped = g;\nSTORE\nprint(`${g()}`);",
    ];
    for kind in kinds {
        path_store_rejected(&kind.replace("STORE", "w.x = 5;"));
        accepted(&kind.replace("STORE", ""));
    }
    // A parameter.
    let parameter = "function f(w: V): i32 {\nconst g = (): i32 => w.x; const escaped = g;\nSTORE\nreturn g();\n}\nexport function main(): void { print(`${f(new V())}`); }";
    let found = diagnostics(&format!(
        "{PRELUDE}{}",
        parameter.replace("STORE", "w.x = 5;")
    ));
    assert!(
        !found.is_empty()
            && found
                .iter()
                .all(|d| d.code == RuleCode::S009 && d.message.contains(PATH_STORE_TEXT)),
        "{found:?}"
    );
    check(&format!("{PRELUDE}{}", parameter.replace("STORE", ""))).expect("no store");
    // Each position of the store: in the lambda, and in a second lambda
    // that stays, after it.
    for body in [
        "const w = new V();\nconst g = (): i32 => { STORE return w.x; }; const escaped = g;\nprint(`${g()}`);",
        "const w = new V();\nconst g = (): i32 => w.x; const escaped = g;\nxs.forEach((x: i32): void => { STORE });\nprint(`${g()}`);",
    ] {
        path_store_rejected(&body.replace("STORE", "w.x += 5;"));
        accepted(&body.replace("STORE", ""));
    }
    // compiler.md §376 rule 6: a store before the lambda cannot run after
    // it, so the lambda captures by value. The control has a second store
    // after the lambda.
    let before =
        "const w = new V();\nw.x += 5;\nconst g = (): i32 => w.x; const escaped = g;\nSTORE\nprint(`${g()}`);";
    accepted(&before.replace("STORE", ""));
    path_store_rejected(&before.replace("STORE", "w.x += 1;"));
}

// Rule 6: a staying lambda captures a binding with a path store by
// reference, in each staying position. The control is the same lambda in a
// `const` with a value use (compiler.md §387 rule 2).
// Cost (debug): 12 checker calls; no native build.
#[test]
fn rule_6_a_staying_lambda_captures_by_reference() {
    // (the setup, the call with the lambda at `ARG` or `(CALLEE)`, the
    // lambda)
    let staying = [
        ("", "xs.forEach(ARG);", "(x: i32): void => { w.x += x; }"),
        ("", "(CALLEE)();", "(): void => { w.x = 7; }"),
        (
            "const m = new Map<i32, i32>();\nm.set(1, 2);\n",
            "m.forEach(ARG);",
            "(v: i32, k: i32): void => { w.x += v + k; }",
        ),
        (
            "",
            "const r: i32 = xs.reduce(ARG, 0);\nprint(`${r}`);",
            "(acc: i32, x: i32): i32 => { w.bump(); return acc + x; }",
        ),
        ("", "xs.forEach(ARG);", "(x: i32): void => { a[0] += x; }"),
        ("", "xs.forEach(ARG);", "(x: i32): void => { w.bump(); }"),
    ];
    for (setup, call, lambda) in staying {
        let body = |call: &str| {
            format!(
                "const w = new V();\nconst a: FixedArray<i32, 2> = [0, 0];\n{setup}{call}\nprint(`${{w.x}} ${{a[0]}}`);"
            )
        };
        accepted(&body(
            &call.replace("CALLEE", lambda).replace("ARG", lambda),
        ));
        // Control: the same lambda with a value use (compiler.md §387 rule 2).
        let leaving = format!(
            "const g = {lambda}; const escaped = g;\n{}",
            call.replace("(CALLEE)", "g").replace("ARG", "g")
        );
        path_store_rejected(&body(&leaving));
    }
}

// Rules 7 and 8: each lambda that is not a staying lambda and captures a
// binding with a path store after it is S009 at the site of rule 7, and
// the message has the line of the store and the four accepted forms. The
// same lambda with no store is accepted (rule 8), and the same lambda
// with the store before it is accepted (compiler.md §376 rule 6).
// Cost (debug): 12 checker calls; no native build.
#[test]
fn rules_7_and_8_each_lambda_that_does_not_stay() {
    let forms = [
        // A `const` lambda.
        "export function main(): void {\nconst w = new V();\nconst g = (): i32 => w.x; const escaped = g;\nSTORE\nprint(`${g()}`);\n}",
        // A lambda that the function returns.
        "function make(): () => i32 {\nconst w = new V();\nconst g = (): i32 => w.x; const escaped = g;\nSTORE\nreturn g;\n}\nexport function main(): void { print(`${make()()}`); }",
        // An argument of a user function.
        "export function main(): void {\nconst w = new V();\nrun((): void => { print(`${w.x}`); });\nSTORE\n}",
        // An async arrow.
        "export async function main(): Promise<void> {\nconst w = new V();\nconst g = async (): Promise<i32> => w.x;\nSTORE\nprint(`${await g()}`);\n}",
    ];
    for form in forms {
        let source = format!("{PRELUDE}{}", form.replace("STORE", "w.x = 5;"));
        let found = diagnostics(&source);
        let store_line = source
            .lines()
            .position(|line| line == "w.x = 5;")
            .map(|index| index + 1)
            .expect("the store line");
        assert_eq!(found.len(), 1, "{source}: {found:?}");
        let message = &found[0].message;
        assert_eq!(found[0].code, RuleCode::S009, "{message}");
        assert!(
            message.contains(&format!("captures `w`, {PATH_STORE_TEXT} {store_line};"))
                && message.contains("the capture is a copy")
                && message.contains("callback of a built-in such as `forEach`")
                && message.contains(
                    "copy `w` into a `const` before the lambda if the lambda only reads it"
                )
                && message.contains("use a reference class"),
            "{message}"
        );
        // Rule 8: the same lambda with no store.
        check(&format!("{PRELUDE}{}", form.replace("STORE", ""))).expect("no store");
        // compiler.md §376 rule 6: the store before the lambda.
        let before = form
            .replace("\nSTORE", "")
            .replace("const w = new V();", "const w = new V();\nw.x = 5;");
        check(&format!("{PRELUDE}{before}")).expect("a store before the lambda");
    }
}

// Rule 10: the variable of a `for…of` with a path store is captured by
// reference by a staying lambda. The control is the variable with a whole
// assignment, which §374 rule 10 rejects.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_10_a_for_of_variable_with_a_path_store() {
    accepted(
        "const vs: V[] = [new V(), new V()];\nfor (const w of vs) {\nxs.forEach((x: i32): void => { w.x += x; });\nprint(`${w.x}`);\n}",
    );
    let source = program(
        "const vs: V[] = [new V(), new V()];\nfor (let w of vs) {\nw = new V();\nxs.forEach((x: i32): void => { w.x += x; });\nprint(`${w.x}`);\n}",
    );
    let found = diagnostics(&source);
    assert!(
        !found.is_empty()
            && found
                .iter()
                .all(|d| d.code == RuleCode::S009
                    && d.message.contains("the variable of a `for…of`")),
        "{source}: {found:?}"
    );
}

// Rule 11, as compiler.md §376 rule 13 changes it: a binding with a whole
// assignment and a path store has the sites of the two, and the message is
// that of the first write after the lambda. The control has the whole
// assignment first.
// Cost (debug): 3 checker calls; no native build.
#[test]
fn rule_11_the_message_is_that_of_the_first_write_after_the_lambda() {
    let body = "let w = new V();\nconst g = (): i32 => w.x; const escaped = g;\nFIRST\nSECOND\nprint(`${g()}`);";
    let found = diagnostics(&program(
        &body
            .replace("FIRST", "w = new V();")
            .replace("SECOND", "w.x = 5;"),
    ));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0]
            .message
            .contains("which the function assigns at line")
            && !found[0].message.contains(PATH_STORE_TEXT),
        "{found:?}"
    );
    path_store_rejected(
        &body
            .replace("FIRST", "w.x = 5;")
            .replace("SECOND", "w = new V();"),
    );
    path_store_rejected(&body.replace("FIRST", "w.x = 5;").replace("SECOND", ""));
}

// Rule 12: a copy in a `const` before the lambda stays a copy, and the
// lambda captures the copy. The control captures the binding with the
// store.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_12_a_copy_in_a_const_is_captured() {
    accepted(
        "const w = new V();\nconst c = w;\nconst g = (): i32 => c.x; const escaped = g;\nw.x = 5;\nprint(`${g()}`);",
    );
    path_store_rejected(
        "const w = new V();\nconst c = w;\nconst g = (): i32 => w.x; const escaped = g;\nw.x = 5;\nprint(`${g()} ${c.x}`);",
    );
}

// compiler.md §385 rule 1: both class kinds permit the staying callback.
// Cost (debug): 2 checker calls; no native build.
#[test]
fn rule_13_this_of_a_value_class_method_in_a_staying_lambda() {
    let class = "CLASS class S { x: i32 = 0; add(xs: i32[]): void { xs.forEach((x: i32): void => { this.x += x; }); } }";
    check(&class.replace("CLASS", "@ValueType")).expect("a value class");
    check(&class.replace("CLASS ", "")).expect("a reference class");
}

// Problem 8: no built-in method of a `FixedArray` stores to its receiver.
// The `FixedArray` surface is the callback family, and each of its methods
// reads the receiver only. The test compares the full surface with that
// list, so a new `FixedArray` method fails it until a decision says
// whether the method stores. A call of each method that stores (a method
// that moves elements, `fill`, `push`, and `pop`), with a valid argument
// list, is rejected outside the surface. The control is a call of a method
// in the surface.
// Cost (debug): 10 checker calls; no native build.
#[test]
fn problem_8_no_fixed_array_method_stores_to_its_receiver() {
    let mut surface: Vec<&str> = ArrFn::ALL
        .into_iter()
        .filter(|method| method.on_fixed_array())
        .map(|method| method.name())
        .collect();
    surface.sort_unstable();
    // The callback methods that do not store to the receiver.
    let mut reads = [
        ArrFn::Every,
        ArrFn::Filter,
        ArrFn::FindIndex,
        ArrFn::ForEach,
        ArrFn::Map,
        ArrFn::Reduce,
        ArrFn::ReduceRight,
        ArrFn::Some,
    ]
    .map(ArrFn::name);
    reads.sort_unstable();
    assert_eq!(surface, reads);
    // Each method that stores, with a valid argument list.
    let storing: Vec<ArrFn> = ArrFn::ALL
        .into_iter()
        .filter(|method| method.element_move().is_some() || *method == ArrFn::Fill)
        .collect();
    let arguments = |name: &str| match name {
        "reverse" | "sort" | "shift" | "pop" => "",
        "splice" | "copyWithin" => "0, 1",
        "unshift" | "fill" | "push" => "4",
        _ => panic!("no argument list for `{name}`"),
    };
    let names = storing
        .iter()
        .map(|method| method.name())
        .chain(["push", "pop"]);
    for name in names {
        let source = program(&format!(
            "const a: FixedArray<i32, 3> = [3, 1, 2];\nconst g = (): i32 => a[0]; const escaped = g;\na.{name}({});\nprint(`${{g()}}`);",
            arguments(name)
        ));
        let found = diagnostics(&source);
        assert!(
            !found.is_empty() && found.iter().all(|d| !d.message.contains(PATH_STORE_TEXT)),
            "{source}: {found:?}"
        );
    }
    // Control: a method of the `FixedArray` surface is accepted, and it is
    // not a path store.
    accepted("const a: FixedArray<i32, 3> = [3, 1, 2];\nconst g = (): i32 => a[0]; const escaped = g;\na.forEach((x: i32): void => {});\nprint(`${g()}`);");
}
