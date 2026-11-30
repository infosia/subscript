//! `Promise.resolve` at the checker (`specs/blocks/compiler.md` §366).

use super::*;

const DECLS: &str = "class Box { v: i32 = 1; }\n\
async function one(): Promise<i32> { return 1; }\n\
function take(p: Promise<u8>): Promise<u8> { return p; }\n";

fn program(body: &str) -> String {
    format!("{DECLS}export async function main(): Promise<void> {{ {body} }}\n")
}

fn accept(source: &str) -> hir::Module {
    check_one(source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"))
}

fn reject(source: &str) -> Vec<Diagnostic> {
    check_one(source).expect_err(source)
}

/// The value types of the `Promise.resolve` helpers of `module`.
fn helper_types(module: &hir::Module) -> Vec<Type> {
    module
        .functions
        .iter()
        .filter(|function| function.name.starts_with("[[Promise.resolve]]"))
        .map(|function| {
            assert!(function.is_async, "{}", function.name);
            function.ret.clone()
        })
        .collect()
}

/// Rule 3: a type argument, and the place `Promise<U>` of a `return`, an
/// annotated declaration, an argument, and an `await` operand, give `T`.
/// Control: the same literal with no place gives `i32`.
#[test]
fn s366_the_place_gives_the_value_type() {
    let places = [
        format!("{DECLS}function small(): Promise<u8> {{ return Promise.resolve(7); }}\nexport async function main(): Promise<void> {{ await small(); }}\n"),
        program("const p: Promise<u8> = Promise.resolve(7); await p;"),
        program("await take(Promise.resolve(7));"),
        program("const x: u8 = await Promise.resolve(7);"),
        program("const x = await Promise.resolve<u8>(7);"),
    ];
    for source in &places {
        assert_eq!(helper_types(&accept(source)), vec![Type::U8], "{source}");
    }
    let control = accept(&program("const x = await Promise.resolve(7);"));
    assert_eq!(helper_types(&control), vec![Type::I32]);
    // Control: the type argument is the place of the argument.
    assert!(!reject(&program("const x = await Promise.resolve<string>(7);")).is_empty());
}

/// Rule 3: the `return` of an async function with the result `Promise<u8>`
/// gives `u8`, in a function body and in an arrow expression body. Control:
/// a generic async call has the same place there. A literal out of range is
/// the range diagnostic of the literal.
#[test]
fn s366_an_async_return_gives_the_value_type() {
    let generic = "async function id<T>(x: T): Promise<T> { return x; }\n";
    for (form, control) in [
        (
            "async function af(): Promise<u8> { return Promise.resolve(7); }",
            "async function af(): Promise<u8> { return id(7); }",
        ),
        (
            "const af = async (): Promise<u8> => Promise.resolve(7);",
            "const af = async (): Promise<u8> => id(7);",
        ),
    ] {
        for (declaration, helpers) in [(form, vec![Type::U8]), (control, vec![])] {
            let source = format!(
                "{generic}{declaration}\nexport async function main(): Promise<void> {{ const x: u8 = await af(); print(`${{x}}`); }}\n"
            );
            assert_eq!(helper_types(&accept(&source)), helpers, "{source}");
        }
    }
    let source = "async function af(): Promise<u8> { return Promise.resolve(300); }\n\
export async function main(): Promise<void> { await af(); }\n";
    let errors = reject(source);
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, RuleCode::S008);
    assert_eq!(
        errors[0].message,
        "integer literal 300 out of range for `u8`"
    );
}

/// Rule 3: a nullable class place takes `null`, and one helper serves each
/// call with the same value type.
#[test]
fn s366_a_nullable_place_takes_null() {
    let module = accept(&program(
        "const a = await Promise.resolve<Box | null>(null); const b = await Promise.resolve<Box | null>(new Box()); print(`${a === null} ${b === null}`);",
    ));
    assert_eq!(helper_types(&module).len(), 1);
    // Control: `null` with no place gives no candidate.
    let errors = reject(&program("const a = await Promise.resolve(null);"));
    assert!(
        errors.iter().any(|error| error.message
            == "cannot infer type parameter `T` of `Promise.resolve`: no candidate; use explicit type arguments"),
        "{errors:?}"
    );
}

/// Rule 4: `Promise.resolve()` is a `Promise<void>`. Control: it gives no
/// value.
#[test]
fn s366_no_argument_is_a_void_handle() {
    accept(&program(
        "await Promise.resolve(); const p: Promise<void> = Promise.resolve(); await p;",
    ));
    assert!(!reject(&program("const x: i32 = await Promise.resolve();")).is_empty());
}

/// Rule 5: a handle argument is S013 with a block. Control: the same call
/// with a value is accepted.
#[test]
fn s366_a_handle_argument_is_rejected() {
    let source = program("const x: i32 = await Promise.resolve(one());");
    let files = [SourceFile::new("test.ts", source.as_str())];
    let errors = check_program(&files).expect_err("a handle argument");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, RuleCode::S013);
    assert_eq!(
        errors[0].message,
        "Promise.resolve takes a value, not an async handle; use the handle itself"
    );
    let rendered = render_diagnostics(&files, &errors);
    assert!(rendered.contains("TypeScript accepts"), "{rendered}");
    accept(&program(
        "const x: i32 = await Promise.resolve(await one());",
    ));
}

/// Rule 6: each form that `tsc` rejects is S013 with no block. Control:
/// one argument with one type argument is accepted.
#[test]
fn s366_forms_that_tsc_rejects_have_no_block() {
    for (body, message) in [
        (
            "await Promise.resolve(1, 2);",
            "Promise.resolve takes one argument, or no argument and no type argument for `Promise<void>`",
        ),
        (
            "await Promise.resolve<i32>();",
            "Promise.resolve takes one argument, or no argument and no type argument for `Promise<void>`",
        ),
        (
            "const xs: i32[] = [1]; await Promise.resolve(...xs);",
            "Promise.resolve takes one argument, not a spread argument",
        ),
        (
            "await Promise.resolve<i32, i32>(1);",
            "Promise.resolve takes at most one type argument",
        ),
    ] {
        let errors = reject(&program(body));
        assert_eq!(errors.len(), 1, "{body}: {errors:?}");
        assert_eq!(errors[0].code, RuleCode::S013, "{body}");
        assert_eq!(errors[0].message, message, "{body}");
        assert_eq!(errors[0].divergence, None, "{body}");
    }
    accept(&program("await Promise.resolve<i32>(1);"));
}

/// Rule 6: the arity is checked before the type argument, so
/// `Promise.resolve<void>()` gives one S013. Control: with one argument,
/// the type argument `void` still gives its S100.
#[test]
fn s366_a_rejected_arity_gives_one_diagnostic() {
    let errors = reject(&program("await Promise.resolve<void>();"));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, RuleCode::S013);
    assert_eq!(
        errors[0].message,
        "Promise.resolve takes one argument, or no argument and no type argument for `Promise<void>`"
    );
    let errors = reject(&program("await Promise.resolve<void>(1);"));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, RuleCode::S100);
    assert!(
        errors[0].message.starts_with("`void` is only allowed as"),
        "{errors:?}"
    );
}

/// Rule 8: each other static is the S013 of `PromiseStaticCall` in each
/// position, and no position gives S016. Control: `Promise.resolve` in the
/// same positions is accepted.
#[test]
fn s366_other_statics_have_one_message_in_each_position() {
    let positions = [
        "await Promise.NAME(ARG);",
        "const p = Promise.NAME(ARG); await p;",
        "await take(Promise.NAME(ARG));",
    ];
    for (name, argument) in [
        ("reject", "new Error(\"no\")"),
        ("any", "[one()]"),
        ("allSettled", "[one()]"),
        ("withResolvers", ""),
    ] {
        let returned = format!(
            "{DECLS}function r(): Promise<i32> {{ return Promise.{name}({argument}); }}\nexport function main(): void {{}}\n"
        );
        let sources = positions
            .iter()
            .map(|position| program(&position.replace("NAME", name).replace("ARG", argument)))
            .chain([returned]);
        for source in sources {
            let errors = reject(&source);
            assert_eq!(errors.len(), 1, "{source}: {errors:?}");
            assert_eq!(errors[0].code, RuleCode::S013, "{source}");
            assert_eq!(
                errors[0].message,
                format!("Promise static `Promise.{name}(...)` is not in the language"),
                "{source}"
            );
        }
    }
    for position in positions {
        accept(&program(
            &position.replace("NAME", "resolve").replace("ARG", "7"),
        ));
    }
}

/// Rule 2: a statement `Promise.resolve(1);` drops its handle. Control: the
/// awaited statement is accepted.
#[test]
fn s366_a_dropped_handle_is_rejected() {
    let errors = reject(&program("Promise.resolve(1);"));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, RuleCode::S013);
    assert_eq!(
        errors[0].message,
        "an async handle is dropped without any await of its completion"
    );
    accept(&program("await Promise.resolve(1);"));
}

/// Rule 7: the call is an element of `Promise.all` and `Promise.race`.
#[test]
fn s366_an_element_of_an_aggregate() {
    accept(&program(
        "const xs = await Promise.all([Promise.resolve(4), one()]); const y = await Promise.race([one(), Promise.resolve(5)]); print(`${xs[0]} ${y}`);",
    ));
}
