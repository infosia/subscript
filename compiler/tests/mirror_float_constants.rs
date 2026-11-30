//! A mirror constant can be a float: `declare const X: T & V;` with an
//! `f32` or an `f64` type `T` (compiler.md §368 rules 1–6). Each test has
//! the float literal form as its control. The run on every engine is in
//! `codegen/tests/module_global_names.rs`.
//! Cost: warm debug test execution under 0.2 s, checker only.

use subscript_compiler::{check_program, hir, Diagnostic, Pos, RuleCode, SourceFile, Type};

/// An `f32` constant, an `f32` constant with an integer spelling, an
/// `f32` constant that has no exact `f32` value, a negative `f64`
/// constant, and an alias constant.
const MIRROR: &str = "type Real = f32;\n\
                      declare const SCALE: f32 & 0.5;\n\
                      declare const ONE: f32 & 1;\n\
                      declare const TENTH: f32 & 0.1;\n\
                      declare const NEG: f64 & -2.5;\n\
                      declare const QUARTER: Real & 0.25;\n";

fn check(mirror: &str, program: &str) -> Result<hir::Module, Vec<Diagnostic>> {
    check_program(&[
        SourceFile::ambient("mirror.d.ts", mirror),
        SourceFile::entry("main.ts", program),
    ])
}

fn triples(errors: &[Diagnostic]) -> Vec<(RuleCode, String, Pos)> {
    errors
        .iter()
        .map(|error| (error.code, error.message.clone(), error.pos.clone()))
        .collect()
}

fn program(body: &str) -> String {
    format!(
        "function take32(x: f32): void {{ print(`${{x}}`); }}\n\
         function take64(x: f64): void {{ print(`${{x}}`); }}\n\
         export function main(): void {{ {body} }}"
    )
}

fn accepted(body: &str) -> hir::Module {
    check(MIRROR, &program(body)).unwrap_or_else(|errors| panic!("{body}: {:?}", triples(&errors)))
}

/// The statement `let name` in `main`: its type and its initializer.
fn local(module: &hir::Module, name: &str) -> (Type, hir::Expr) {
    let main = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .expect("main");
    main.body
        .iter()
        .find_map(|statement| match statement {
            hir::Stmt::Let {
                name: n, ty, init, ..
            } if n == name => Some((ty.clone(), init.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("local `{name}`"))
}

fn local_type(module: &hir::Module, name: &str) -> Type {
    local(module, name).0
}

/// The float value of the initializer of `name`, which is a constant.
fn local_float(module: &hir::Module, name: &str) -> f64 {
    match local(module, name).1.kind {
        hir::ExprKind::Float(value) => value,
        other => panic!("`{name}` is not a float constant: {other:?}"),
    }
}

#[test]
fn a_float_mirror_constant_is_read() {
    let module = check(
        "declare const SCALE: f32 & 0.5;\n",
        "export function main(): void { const s: f32 = SCALE; print(`${s}`); }",
    )
    .unwrap_or_else(|errors| panic!("{:?}", triples(&errors)));
    assert!(module.globals.is_empty(), "{:?}", module.globals);
}

/// §368 rule 4: each place that gives a float literal a type gives the
/// reference that type: an `f32` place, an `f64` place, an argument, and
/// an array element.
#[test]
fn a_reference_takes_the_type_that_its_place_gives_a_float_literal() {
    for (reference, literal) in [
        ("const v: f32 = SCALE;", "const v: f32 = 0.5;"),
        ("const v: f64 = SCALE;", "const v: f64 = 0.5;"),
        ("const v: f64 = ONE;", "const v: f64 = 1.0;"),
        ("const v: f32 = NEG;", "const v: f32 = -2.5;"),
        ("const v: f64 = QUARTER;", "const v: f64 = 0.25;"),
        ("const v: f32 = -SCALE;", "const v: f32 = -0.5;"),
    ] {
        for body in [reference, literal] {
            let module = accepted(&format!("{body} print(`${{v}}`);"));
            let expected = if body.contains("f32") {
                Type::F32
            } else {
                Type::F64
            };
            assert_eq!(local_type(&module, "v"), expected, "{body}");
        }
    }
    for body in [
        "take32(SCALE); take64(SCALE); take32(NEG); take64(QUARTER);",
        "take32(0.5); take64(0.5); take32(-2.5); take64(0.25);",
        "const xs: f32[] = [SCALE, 1, NEG]; print(`${xs.length}`);",
        "const xs: f32[] = [0.5, 1, -2.5]; print(`${xs.length}`);",
        "const xs: f64[] = [TENTH, ONE]; print(`${xs.length}`);",
        "const xs: f64[] = [0.1, 1.0]; print(`${xs.length}`);",
    ] {
        accepted(body);
    }
}

/// §368 rule 2: the value is `V` read as a literal of the scalar of `T`.
/// So `TENTH` is the `f32` value nearest 0.1, also in an `f64` place, and
/// the literal `0.1` in an `f64` place is the `f64` value.
#[test]
fn the_value_is_the_literal_read_at_the_scalar_of_the_type() {
    let module = accepted(
        "const a: f64 = TENTH; const b: f64 = 0.1; const c: f32 = TENTH; const d: f64 = NEG; \
         print(`${a} ${b} ${c} ${d}`);",
    );
    assert_eq!(local_float(&module, "a"), f64::from(0.1_f32));
    assert_eq!(local_float(&module, "b"), 0.1_f64);
    assert_eq!(local_float(&module, "c"), f64::from(0.1_f32));
    assert_eq!(local_float(&module, "d"), -2.5);
    // `-0` is the negative zero of `bind` for the C value `-0.0`, and the
    // literal `-0.0` is the control.
    let module = check(
        "declare const NZ: f64 & -0;\ndeclare const NZ32: f32 & -0;\n",
        "export function main(): void { const a: f64 = NZ; const b: f64 = -0.0; \
         const c: f32 = NZ32; print(`${a} ${b} ${c}`); }",
    )
    .unwrap_or_else(|errors| panic!("{:?}", triples(&errors)));
    for name in ["a", "b", "c"] {
        assert_eq!(
            local_float(&module, name).to_bits(),
            (-0.0_f64).to_bits(),
            "{name}"
        );
    }
}

/// §368 rule 4: where the place gives no type, the reference has the
/// type `T`, and a float literal has `f64`. An operand literal takes its
/// place from the constant (§367 rule 2a).
#[test]
fn a_reference_with_no_type_from_its_place_has_its_type() {
    let module = accepted(
        "const p = SCALE * 2; const q = 1 / SCALE; const r = QUARTER; let acc = ONE; \
         acc += SCALE; const n = NEG; print(`${p} ${q} ${r} ${acc} ${n}`);",
    );
    for (name, ty) in [
        ("p", Type::F32),
        ("q", Type::F32),
        ("r", Type::F32),
        ("acc", Type::F32),
        ("n", Type::F64),
    ] {
        assert_eq!(local_type(&module, name), ty, "{name}");
    }
    // Control: the literal form, and a numeric literal `const` of a float
    // literal (§367 rule 2a), have `f64`.
    let module = accepted(
        "const H = 0.5; const p = 0.5 * 2; const q = 1 / H; const q2 = 1.0 / 0.5; \
         let acc = 1.0; acc += 0.5; print(`${p} ${q} ${q2} ${acc}`);",
    );
    for name in ["p", "q", "q2", "acc"] {
        assert_eq!(local_type(&module, name), Type::F64, "{name}");
    }
}

/// §368 rule 4: in an integer place a reference has the diagnostic of the
/// float literal there, also for an integer spelling (`f32 & 1`).
#[test]
fn a_reference_in_an_integer_place_has_the_diagnostic_of_a_float_literal() {
    for (reference, literal) in [
        ("const n: i32 = SCALE;", "const n: i32 = 0.5;"),
        ("const n: u8 = ONE;", "const n: u8 = 1.0;"),
    ] {
        let outcome = |body: &str| {
            let errors = check(
                MIRROR,
                &format!("export function main(): void {{ {body} }}"),
            )
            .expect_err(body);
            errors
                .iter()
                .map(|error| (error.code, error.message.clone()))
                .collect::<Vec<_>>()
        };
        let reference_errors = outcome(reference);
        let literal_errors = outcome(literal);
        assert_eq!(
            reference_errors.len(),
            1,
            "{reference}: {reference_errors:?}"
        );
        assert_eq!(reference_errors[0].0, literal_errors[0].0, "{reference}");
        assert!(
            reference_errors[0]
                .1
                .starts_with("fractional literal in integer context"),
            "{reference}: {reference_errors:?}"
        );
    }
}

/// §368 rules 1 and 2: a value that is not finite in the scalar of `T` is
/// S100 at the declared name. A value with no exact `f32` value, an
/// integer spelling, and a hexadecimal spelling are accepted.
#[test]
fn a_value_that_is_not_finite_is_rejected_at_the_name() {
    for (declaration, value, ty) in [
        ("declare const N: f32 & 1e40;", "1e40", "f32"),
        ("declare const N: f32 & -1e39;", "-1e39", "f32"),
        ("declare const N: f64 & 1e400;", "1e400", "f64"),
        // The message names the scalar of an alias.
        ("declare const N: Real & 1e40;", "1e40", "f32"),
    ] {
        let errors = check(
            &format!("type Real = f32;\ndeclare const N0: f32 & 1;\n{declaration}\n"),
            "export function main(): void { const n: f64 = N; print(`${n}`); }",
        )
        .expect_err(declaration);
        assert_eq!(
            triples(&errors),
            vec![(
                RuleCode::S100,
                format!(
                    "mirror constant `N` has the value {value}, which is not a finite value of \
                     `{ty}`; the form is `declare const X: T & V;` with a value `V` of `T`"
                ),
                Pos::new("mirror.d.ts", 3, 15)
            )],
            "{declaration}"
        );
    }
    for declaration in [
        "declare const N: f32 & 0.1;",
        "declare const N: f32 & 3.4e38;",
        "declare const N: f64 & 1e300;",
        "declare const N: f64 & 0x10;",
        "declare const N: f32 & 1_000.5;",
    ] {
        check(
            declaration,
            "export function main(): void { const n: f64 = N; print(`${n}`); }",
        )
        .unwrap_or_else(|errors| panic!("{declaration}: {:?}", triples(&errors)));
    }
}

/// §368 rule 3: an integer `T` keeps §364 rule 1, so a `V` with a fraction
/// or an exponent is S100. A float `T` with a `V` that is not a numeric
/// literal is S100. The control is the same value with a float `T`.
#[test]
fn an_integer_type_with_a_float_value_is_rejected_at_the_name() {
    for (declaration, message) in [
        (
            "declare const N: u32 & 0.5;",
            "the value of mirror constant `N` is not an integer literal; the form is \
             `declare const X: T & V;` with an integer literal `V` for an integer type `T`",
        ),
        (
            "declare const N: i64 & 1e3;",
            "the value of mirror constant `N` is not an integer literal; the form is \
             `declare const X: T & V;` with an integer literal `V` for an integer type `T`",
        ),
        (
            "declare const N: f32 & \"a\";",
            "the value of mirror constant `N` is not a numeric literal; the form is \
             `declare const X: T & V;` with a numeric literal `V`",
        ),
    ] {
        let errors = check(
            &format!("declare const N0: f32 & 1;\n{declaration}\n"),
            "export function main(): void { print(`${N}`); }",
        )
        .expect_err(declaration);
        assert_eq!(
            triples(&errors),
            vec![(
                RuleCode::S100,
                message.to_string(),
                Pos::new("mirror.d.ts", 2, 15)
            )],
            "{declaration}"
        );
    }
    for declaration in ["declare const N: f32 & 0.5;", "declare const N: f64 & 1e3;"] {
        check(
            declaration,
            "export function main(): void { print(`${N}`); }",
        )
        .unwrap_or_else(|errors| panic!("{declaration}: {:?}", triples(&errors)));
    }
}

/// §368 rule 6: a float constant does not compare with a constant or a
/// literal of a different value. The value is the value that `tsc` gives
/// the literal type. The control is the same shape with an equal value.
#[test]
fn a_comparison_of_a_float_constant_with_a_different_value_is_rejected() {
    let mirror = "declare const SCALE: f32 & 0.5;\ndeclare const HALF: f32 & 0.50;\n\
                  declare const TENTH: f32 & 0.1;\ndeclare const NEG: f64 & -2.5;\n";
    for (operands, message) in [
        (
            "SCALE === 0.1",
            "comparison of mirror constant `SCALE` and a numeric literal with different \
             values 0.5 and 0.1",
        ),
        (
            "SCALE !== TENTH",
            "comparison of mirror constant `SCALE` and mirror constant `TENTH` with \
             different values 0.5 and 0.1",
        ),
        (
            "1 == SCALE",
            "comparison of an integer literal and mirror constant `SCALE` with different \
             values 1 and 0.5",
        ),
        (
            "NEG != -2.25",
            "comparison of mirror constant `NEG` and a numeric literal with different \
             values -2.5 and -2.25",
        ),
    ] {
        let errors = check(
            mirror,
            &format!("export function main(): void {{ print(`${{{operands}}}`); }}"),
        )
        .expect_err(operands);
        assert_eq!(
            triples(&errors),
            vec![(
                RuleCode::S100,
                message.to_string(),
                Pos::new("main.ts", 1, 41)
            )],
            "{operands}"
        );
    }
    // Control: an equal value compares. `TENTH` is the `f32` value nearest
    // 0.1, and `tsc` gives it the literal type `0.1`.
    check(
        mirror,
        "export function main(): void { print(`${SCALE === 0.5} ${SCALE === HALF} \
         ${0.50 !== SCALE} ${TENTH === 0.1} ${NEG == -2.5} ${(SCALE) != (HALF)}`); }",
    )
    .unwrap_or_else(|errors| panic!("{:?}", triples(&errors)));
}

/// §368 rule 1: an alias of the mirror whose scalar is `f32` is `T`, and a
/// reference has the alias type where the place gives no type.
#[test]
fn an_alias_type_is_the_type_of_the_constant() {
    let module = accepted("const r = QUARTER; const s: Real = QUARTER * 2; print(`${r} ${s}`);");
    assert_eq!(local_type(&module, "r"), Type::F32);
    assert_eq!(local_type(&module, "s"), Type::F32);
    // Control: the literal form in the alias place.
    let module = accepted("const s: Real = 0.25 * 2; print(`${s}`);");
    assert_eq!(local_type(&module, "s"), Type::F32);
}
