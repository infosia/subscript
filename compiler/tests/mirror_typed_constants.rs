//! A mirror constant in the form `declare const X: T & V;` has the type
//! `T` and the value `V` (compiler.md §364 rules 1–7, with rule 4a). The run on every
//! engine is in `codegen/tests/module_global_names.rs`.
//! Cost: warm debug test execution under 0.2 s, checker only.

use subscript_compiler::divergence::Divergence;
use subscript_compiler::{check_program, hir, Diagnostic, Pos, RuleCode, SourceFile, Type};

/// A mirror with an unsigned alias, a signed constant, a plain constant,
/// and the all-bits `u64` value.
const MIRROR: &str = "type Flags = u32;\n\
                      declare const Flags_A: Flags & 1;\n\
                      declare const Flags_B: Flags & 2;\n\
                      declare const MINUS: i32 & -1;\n\
                      declare const LIMIT: u32 & 64;\n\
                      declare const ALL: u64 & 18446744073709551615;\n";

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

fn accepted(program: &str) -> hir::Module {
    check(MIRROR, program).unwrap_or_else(|errors| panic!("{program}: {:?}", triples(&errors)))
}

/// The type of the local `name` in `main`.
fn local_type(module: &hir::Module, name: &str) -> Type {
    let main = module
        .functions
        .iter()
        .find(|function| function.name == "main")
        .expect("main");
    main.body
        .iter()
        .find_map(|statement| match statement {
            hir::Stmt::Let { name: n, ty, .. } if n == name => Some(ty.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("local `{name}`"))
}

#[test]
fn a_typed_mirror_constant_is_read() {
    let module = check(
        "declare const A: u32 & 1;\n",
        "export function main(): void { print(`${A}`); }",
    )
    .unwrap_or_else(|errors| panic!("{:?}", triples(&errors)));
    assert!(module.globals.is_empty(), "{:?}", module.globals);
}

/// §364 rule 4: each place that gives an integer literal a type gives
/// the reference that type.
#[test]
fn a_reference_takes_the_type_that_its_place_gives_a_literal() {
    for body in [
        "host_set(Flags_A);",
        "host_set(Flags_A | Flags_B);",
        "const f: Flags = Flags_A | Flags_B; host_set(f);",
        "for (let i: i32 = 0; i < Flags_B; i++) {}",
        "const f: u32 = 3; print(`${(f & Flags_A) !== 0}`);",
        "const n: i8 = MINUS; print(`${n}`);",
        "const b: u64 = ALL; print(`${b}`);",
        "let acc = Flags_A; acc |= Flags_B; host_set(acc);",
        "const fl: f32 = LIMIT; print(`${fl}`);",
        "const n: u8 = LIMIT; const w: i64 = LIMIT; print(`${n} ${w}`);",
        "const pick: Flags = LIMIT > 1 ? Flags_A : Flags_B; host_set(pick);",
        "print(`${Flags_A === Flags_A} ${LIMIT === 64}`);",
    ] {
        accepted(&format!(
            "function host_set(f: u32): void {{}}\nexport function main(): void {{ {body} }}"
        ));
    }
    // The types: `T` where a literal takes `i32`.
    let module = accepted(
        "export function main(): void { const both = Flags_A | Flags_B; let acc = Flags_A; \
         const minus = MINUS; const all = ALL; print(`${both} ${acc} ${minus} ${all}`); }",
    );
    for (name, ty) in [
        ("both", Type::U32),
        ("acc", Type::U32),
        ("minus", Type::I32),
        ("all", Type::U64),
    ] {
        assert_eq!(local_type(&module, name), ty, "{name}");
    }
    // An `i32` counter: the bound takes the type of the counter.
    let module = accepted("export function main(): void { const i: i64 = 3; const less = i < LIMIT; const sum = i + LIMIT; print(`${less} ${sum}`); }");
    assert_eq!(local_type(&module, "sum"), Type::I64);
}

/// §367 rules 6 and 9: an operation on two constants takes the type of
/// its place, as an operation on two literals does. With no place it has
/// the type `T` (§364 rule 4).
#[test]
fn an_operation_on_two_constants_takes_the_type_of_its_place() {
    for (mirror_body, literal_body) in [
        ("const f: u64 = Flags_A | Flags_B;", "const f: u64 = 1 | 2;"),
        (
            "const f: u64 = Flags_A << Flags_B;",
            "const f: u64 = 1 << 2;",
        ),
    ] {
        for body in [mirror_body, literal_body] {
            let module = accepted(&format!(
                "export function main(): void {{ {body} print(`${{f}}`); }}"
            ));
            assert_eq!(local_type(&module, "f"), Type::U64, "{body}");
        }
    }
    let module =
        accepted("export function main(): void { const f = Flags_A << Flags_B; print(`${f}`); }");
    assert_eq!(local_type(&module, "f"), Type::U32);
}

/// §364 rule 5: a reference out of the range of its place is the
/// diagnostic of the literal of its value in that place.
#[test]
fn the_range_rule_of_a_literal_applies_to_a_reference() {
    let mirror = "declare const BIG: u32 & 300;\ndeclare const NEG: i32 & -1;\n";
    for (reference, literal) in [
        ("const n: u8 = BIG;", "const n: u8 = 300;"),
        ("const n: i8 = BIG;", "const n: i8 = 300;"),
    ] {
        let from_reference = check(
            mirror,
            &format!("export function main(): void {{ {reference} }}"),
        )
        .expect_err(reference);
        let from_literal = check(
            mirror,
            &format!("export function main(): void {{ {literal} }}"),
        )
        .expect_err(literal);
        let strip = |errors: &[Diagnostic]| {
            errors
                .iter()
                .map(|error| (error.code, error.message.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(strip(&from_reference), strip(&from_literal), "{reference}");
        assert_eq!(
            from_reference[0].pos,
            Pos::new("main.ts", 1, 46),
            "{reference}"
        );
    }
    // A negative value: the message names the value with its sign. The
    // message of the literal `-1` names its digits only.
    let errors = check(
        mirror,
        "export function main(): void { const n: u32 = NEG; }",
    )
    .expect_err("a negative value in an unsigned place");
    assert_eq!(
        triples(&errors),
        vec![(
            RuleCode::S008,
            "integer literal -1 out of range for `u32`".to_string(),
            Pos::new("main.ts", 1, 47)
        )]
    );
}

/// §364 rule 3: the value must be in the range of the scalar of `T`.
#[test]
fn a_value_out_of_the_range_of_its_type_is_rejected_at_the_name() {
    for (declaration, value, ty) in [
        ("declare const N: u8 & 256;", "256", "u8"),
        ("declare const N: u32 & -1;", "-1", "u32"),
        ("declare const N: i8 & -129;", "-129", "i8"),
        (
            "declare const N: i64 & 9223372036854775808;",
            "9223372036854775808",
            "i64",
        ),
        (
            "declare const N: u64 & 18446744073709551616;",
            "18446744073709551616",
            "u64",
        ),
    ] {
        let message = format!(
            "mirror constant `N` has the value {value}, which is out of range for `{ty}`; the \
             form is `declare const X: T & V;` with a value `V` of `T`"
        );
        let errors = check(
            &format!("{declaration}\n"),
            "export function main(): void { print(`${N}`); const m: u8 = N; }",
        )
        .expect_err(declaration);
        assert_eq!(
            triples(&errors),
            vec![(RuleCode::S100, message, Pos::new("mirror.d.ts", 1, 15))],
            "{declaration}"
        );
    }
    // Control: each bound of each type is accepted.
    check(
        "declare const A: u8 & 255;\ndeclare const B: i8 & -128;\n\
         declare const C: i64 & -9223372036854775808;\ndeclare const D: u64 & 0xFFFFFFFFFFFFFFFF;\n",
        "export function main(): void { print(`${A} ${B} ${C} ${D}`); }",
    )
    .unwrap_or_else(|errors| panic!("{:?}", triples(&errors)));
}

/// §364 rule 1 and §368 rules 1 and 3: `T` is a sized integer type, `f32`,
/// or `f64`, and `V` of an integer `T` is an integer literal. Each other
/// form is one S100 at the declared name.
#[test]
fn a_type_or_a_value_outside_the_form_is_rejected_at_the_name() {
    let not_integer = |name: &str| {
        format!(
            "the value of mirror constant `{name}` is not an integer literal; the form is \
             `declare const X: T & V;` with an integer literal `V` for an integer type `T`"
        )
    };
    let not_sized = |ty: &str| {
        format!(
            "mirror constant `N` has the type `{ty}`; the form is `declare const X: T & V;` \
             with a sized integer type, `f32`, or `f64` as `T`, or an alias of one"
        )
    };
    for (declaration, message) in [
        ("declare const N: f16 & 1;", not_sized("f16")),
        ("declare const N: boolean & 1;", not_sized("boolean")),
        ("declare const N: string & 1;", not_sized("string")),
        ("declare const N: u32 & 1.5;", not_integer("N")),
        ("declare const N: u32 & 1e3;", not_integer("N")),
        ("declare const N: u32 & \"a\";", not_integer("N")),
        ("declare const N: u32 & u32;", not_integer("N")),
        (
            "declare const N: u32 & 1 & 2;",
            "mirror constant `N` has 3 intersection members; the form is \
             `declare const X: T & V;`"
                .to_string(),
        ),
    ] {
        let errors = check(
            &format!("declare const X: u32 & 1;\n{declaration}\n"),
            "export function main(): void { print(`${X} ${N}`); const n: u32 = N; }",
        )
        .expect_err(declaration);
        assert_eq!(
            triples(&errors),
            vec![(RuleCode::S100, message, Pos::new("mirror.d.ts", 2, 15))],
            "{declaration}"
        );
    }
}

/// §136.1 rule 2: a second declaration of one name keeps S017.
#[test]
fn a_duplicate_name_keeps_s017() {
    let errors = check(
        "declare const A: u32 & 1;\ndeclare const A: u32 & 2;\n",
        "export function main(): void { print(`${A}`); }",
    )
    .expect_err("a duplicate mirror constant");
    let codes: Vec<RuleCode> = errors.iter().map(|error| error.code).collect();
    assert_eq!(codes, vec![RuleCode::S017], "{:?}", triples(&errors));
}

/// §364 rule 7: a constant does not compare with a different constant
/// value, for each of the four operators.
#[test]
fn a_comparison_of_two_constants_with_different_values_is_rejected() {
    let mirror =
        "declare const A: u32 & 1;\ndeclare const B: u32 & 2;\ndeclare const C: u32 & 1;\n";
    for operator in ["===", "!==", "==", "!="] {
        let errors = check(
            mirror,
            &format!("export function main(): void {{ print(`${{A {operator} B}}`); }}"),
        )
        .expect_err(operator);
        assert_eq!(
            triples(&errors),
            vec![(
                RuleCode::S100,
                "comparison of mirror constant `A` and mirror constant `B` with different \
                 values 1 and 2"
                    .to_string(),
                Pos::new("main.ts", 1, 41)
            )],
            "{operator}"
        );
    }
    // Control: two constants with the same value compare, in the same shape.
    check(
        mirror,
        "export function main(): void { print(`${A === C} ${A !== C} ${A == C} ${A != C} \
         ${(A) === C}`); }",
    )
    .unwrap_or_else(|errors| panic!("{:?}", triples(&errors)));
    // A local of the same name hides the constant.
    check(
        mirror,
        "export function main(): void { const B: u32 = 2; print(`${A === B}`); }",
    )
    .unwrap_or_else(|errors| panic!("{:?}", triples(&errors)));
}

/// §364 rule 7: a constant does not compare with an integer literal of a
/// different value, in each operand order and for each of the four
/// operators. `tsc` gives TS2367 for `Flags_A === 2`.
#[test]
fn a_comparison_of_a_constant_with_a_different_literal_is_rejected() {
    let mirror = "declare const A: u32 & 1;\ndeclare const M: i32 & -3;\n";
    for operator in ["===", "!==", "==", "!="] {
        for (operands, message) in [
            (
                format!("A {operator} 2"),
                "comparison of mirror constant `A` and an integer literal with different \
                 values 1 and 2",
            ),
            (
                format!("2 {operator} A"),
                "comparison of an integer literal and mirror constant `A` with different \
                 values 2 and 1",
            ),
            (
                format!("M {operator} -2"),
                "comparison of mirror constant `M` and an integer literal with different \
                 values -3 and -2",
            ),
            (
                format!("(3) {operator} (M)"),
                "comparison of an integer literal and mirror constant `M` with different \
                 values 3 and -3",
            ),
        ] {
            let errors = check(
                mirror,
                &format!("export function main(): void {{ print(`${{{operands}}}`); }}"),
            )
            .expect_err(&operands);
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
    }
    // Control: a literal with the same value compares, in each order.
    check(
        mirror,
        "export function main(): void { print(`${A === 1} ${1 !== A} ${A == 1} ${1 != A} \
         ${M === -3} ${(-3) == M}`); }",
    )
    .unwrap_or_else(|errors| panic!("{:?}", triples(&errors)));
}

/// §364 rule 8: the form `declare const X = 1;` is the S100 of §136 rule
/// 2 at the declared name, and its message names the form of rule 1. A
/// use of the name reports nothing more.
#[test]
fn the_form_with_a_value_and_no_type_is_rejected_at_the_name() {
    let errors = check(
        "declare const A: u32 & 1;\ndeclare const OLD = 1;\n",
        "export function main(): void { print(`${A} ${OLD}`); const n: u32 = OLD; }",
    )
    .expect_err("the old form");
    assert_eq!(
        triples(&errors),
        vec![(
            RuleCode::S100,
            "mirror variable `OLD` is outside the decided surface; the one accepted form is \
             `declare const X: T & V;`"
                .to_string(),
            Pos::new("mirror.d.ts", 2, 15)
        )]
    );
}

/// The mirror of the §364 rule 4a tests: an alias constant, a plain
/// unsigned and a plain signed constant, and a signed index constant.
const PLACE_MIRROR: &str = "type Flags = u32;\n\
                            declare const FC: Flags & 16;\n\
                            declare const LIMIT: u32 & 5;\n\
                            declare const NEG: i32 & -40;\n\
                            declare const SLOT: i32 & 0;\n";

/// The codes and messages of `body` in `main(t, u)`, with `top` before
/// it, or `Ok` for an accepted program.
fn place_outcome(top: &str, body: &str) -> Result<(), Vec<(RuleCode, String)>> {
    let program = format!(
        "{top}\nfunction pair<T>(a: T, b: T): T {{ return a; }}\n\
         export function main(t: boolean, u: boolean): void {{ {body} }}"
    );
    check(PLACE_MIRROR, &program).map(|_| ()).map_err(|errors| {
        errors
            .iter()
            .map(|error| (error.code, error.message.clone()))
            .collect()
    })
}

/// §364 rule 4a: a reference to a constant has the result of the same
/// form with the integer literal of its value. The literal form is the
/// control of each row.
#[test]
fn a_reference_takes_each_literal_place_that_a_literal_takes() {
    for (reference, literal) in [
        // A conditional branch reads the hint of the other branch.
        ("const c = t ? 1 : FC;", "const c = t ? 1 : 16;"),
        ("const c = t ? 1 : (FC);", "const c = t ? 1 : (16);"),
        (
            "const c = t ? 1 : (u ? FC : 2);",
            "const c = t ? 1 : (u ? 16 : 2);",
        ),
        (
            "const x: u8 = 3; const y = t ? x : LIMIT;",
            "const x: u8 = 3; const y = t ? x : 5;",
        ),
        (
            "const x: u8 = 3; const y = t ? LIMIT : x;",
            "const x: u8 = 3; const y = t ? 5 : x;",
        ),
        // An array literal element reads the hint of the earlier element.
        (
            "const x: u8 = 3; const arr = [x, LIMIT];",
            "const x: u8 = 3; const arr = [x, 5];",
        ),
        (
            "const x: u8 = 3; const arr = [x, (LIMIT)];",
            "const x: u8 = 3; const arr = [x, (5)];",
        ),
        (
            "const x: u8 = 3; const arr = [x, t ? LIMIT : 2];",
            "const x: u8 = 3; const arr = [x, t ? 5 : 2];",
        ),
        (
            "const x: u8 = 3; const arr = [[x], [LIMIT]];",
            "const x: u8 = 3; const arr = [[x], [5]];",
        ),
        // A type parameter takes no candidate from a literal place.
        (
            "const x: u8 = 3; const p = pair(x, LIMIT);",
            "const x: u8 = 3; const p = pair(x, 5);",
        ),
        (
            "const x: u8 = 3; const p = pair(LIMIT, x);",
            "const x: u8 = 3; const p = pair(5, x);",
        ),
        (
            "const x: u8 = 3; const p = pair(x, (LIMIT));",
            "const x: u8 = 3; const p = pair(x, (5));",
        ),
        (
            "const x: u8 = 3; const p = pair([x], [LIMIT]);",
            "const x: u8 = 3; const p = pair([x], [5]);",
        ),
        // The `Set` source of a contextual `Set` is an array of literals.
        (
            "const s: Set<u8> = new Set([LIMIT]);",
            "const s: Set<u8> = new Set([5]);",
        ),
    ] {
        assert_eq!(place_outcome("", literal), Ok(()), "{literal}");
        assert_eq!(place_outcome("", reference), Ok(()), "{reference}");
    }
    // A later element reads the hint `u32` of `LIMIT`. The message of the
    // literal `-40` names its digits only (rule 5).
    assert_eq!(
        place_outcome("", "const a = [LIMIT, -40];"),
        Err(vec![(
            RuleCode::S008,
            "integer literal 40 out of range for `u32`".to_string()
        )])
    );
    // Two constants with different types give each other no place
    // (§367 rule 2a): `NEG` keeps its type `i32`.
    assert_eq!(
        place_outcome("", "const a = [LIMIT, NEG];"),
        Err(vec![(
            RuleCode::S007,
            "implicit numeric conversion from `i32` to `u32`; spell it `as u32`".to_string()
        )])
    );
}

/// §364 rule 4a: where a literal place gives no type, the reference has
/// the type `T` and a literal has `i32` (rule 4).
#[test]
fn a_reference_with_no_type_from_its_place_has_its_type() {
    assert_eq!(
        place_outcome("", "const p = pair(LIMIT, LIMIT); const q: u32 = p;"),
        Ok(())
    );
    assert_eq!(
        place_outcome("", "const p = pair(5, 5); const q: i32 = p;"),
        Ok(())
    );
    for (top, body) in [
        (
            "class K { constructor(public n = LIMIT) {} }",
            "const w: u32 = new K().n;",
        ),
        (
            "class K { constructor(public n = (FC)) {} }",
            "const w: Flags = new K().n;",
        ),
        (
            "class K { constructor(public n = 5) {} }",
            "const w: i32 = new K().n;",
        ),
    ] {
        assert_eq!(place_outcome(top, body), Ok(()), "{top}");
    }
    // A constructor parameter of the same name hides the constant.
    assert_eq!(
        place_outcome(
            "class K { constructor(LIMIT: i32, public n = LIMIT) {} }",
            "const w: i32 = new K(1).n;"
        ),
        Err(vec![(
            RuleCode::S100,
            "a parameter property requires a type annotation".to_string()
        )])
    );
}

/// §367 rule 2a: a literal takes its place from a constant on each side,
/// and a `-` before a constant has the range rule of the negative literal
/// (§367 rule 3). The literal form is the control.
#[test]
fn a_literal_takes_its_place_from_a_constant() {
    let module = accepted(
        "export function main(): void { const l = 1 | Flags_A; const r = Flags_A | 1; \
         const n: i64 = -LIMIT; print(`${l} ${r} ${n}`); }",
    );
    assert_eq!(local_type(&module, "l"), Type::U32);
    assert_eq!(local_type(&module, "r"), Type::U32);
    assert_eq!(local_type(&module, "n"), Type::I64);
    for body in ["const x: u32 = -LIMIT;", "const x: u32 = -64;"] {
        let errors = check(
            MIRROR,
            &format!("export function main(): void {{ {body} }}"),
        )
        .expect_err(body);
        assert_eq!(errors.len(), 1, "{:?}", triples(&errors));
        assert_eq!(errors[0].code, RuleCode::S008, "{body}");
    }
}

/// §364 rule 4a: a `const` with a constant initializer has the element
/// identity of the literal of its value (§163).
#[test]
fn a_const_of_a_constant_shares_the_identity_of_its_literal() {
    let divergence = |body: &str| {
        let errors = check(
            PLACE_MIRROR,
            &format!(
                "class A {{ x: i32 = 1; }}\n\
                 export function f(xs: (A | null)[]): void {{ {body} }}"
            ),
        )
        .expect_err(body);
        assert_eq!(errors.len(), 1, "{body}: {:?}", triples(&errors));
        errors[0].divergence
    };
    for declaration in ["const i = SLOT;", "const i = 0;"] {
        assert_eq!(
            divergence(&format!(
                "{declaration} if (xs[0] !== null) {{ print(`${{xs[i].x}}`); }}"
            )),
            Some(Divergence::IndexedReadNullCheck),
            "{declaration}"
        );
        assert_eq!(
            divergence(&format!(
                "{declaration} if (xs[1] !== null) {{ print(`${{xs[i].x}}`); }}"
            )),
            None,
            "{declaration}"
        );
    }
}
