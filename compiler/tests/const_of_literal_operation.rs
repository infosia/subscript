//! A `const` of an operation on literals is the literal of its value
//! (compiler.md §370). Each test has the operation in the place as its
//! control where a control exists. The comparison of the value function
//! with the interpreter is in `codegen/tests/constant_operation_value.rs`.
//! Cost: warm debug test execution under 0.3 s, checker only.

use subscript_compiler::{check_program, hir, Diagnostic, Pos, RuleCode, SourceFile, Type};

/// The module constants of the tests.
const PRELUDE: &str = "const K = 4;\nconst H = 0.5;\nconst M = K * 2;\nconst S = 1 << K;\n";

/// A mirror with an unsigned alias and a float constant.
const MIRROR: &str = "type Flags = u32;\n\
                      declare const FA: Flags & 1;\n\
                      declare const FB: Flags & 2;\n\
                      declare const SCALE: f32 & 0.1;\n";

fn check(program: &str) -> Result<hir::Module, Vec<Diagnostic>> {
    check_program(&[
        SourceFile::ambient("mirror.d.ts", MIRROR),
        SourceFile::entry("main.ts", program),
    ])
}

fn triples(errors: &[Diagnostic]) -> Vec<(RuleCode, String, Pos)> {
    errors
        .iter()
        .map(|error| (error.code, error.message.clone(), error.pos.clone()))
        .collect()
}

/// The program with the prelude and `body` in `main`.
fn program(body: &str) -> String {
    format!(
        "{PRELUDE}function pair<T>(a: T, b: T): T {{ return b; }}\n\
         function take8(v: u8): u8 {{ return v; }}\n\
         function give(): u16 {{ return M; }}\n\
         function byDefault(v: u8 = M): u8 {{ return v; }}\n\
         class Box {{ n: u16 = M; h: f32 = H; }}\n\
         export function main(): void {{ {body} }}"
    )
}

fn accepted(body: &str) -> hir::Module {
    check(&program(body)).unwrap_or_else(|errors| panic!("{body}: {:?}", triples(&errors)))
}

/// The codes of `body`, or an empty list if the checker accepts it.
fn codes(body: &str) -> Vec<RuleCode> {
    match check(&program(body)) {
        Ok(_) => Vec::new(),
        Err(errors) => errors.iter().map(|error| error.code).collect(),
    }
}

/// The local `name` of `main`: its type and its initializer.
fn local(module: &hir::Module, name: &str) -> (Type, hir::ExprKind) {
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
            } if n == name => Some((ty.clone(), init.kind.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("local `{name}`"))
}

/// The integer constant that the local `name` of `main` is.
fn integer(module: &hir::Module, name: &str) -> i64 {
    match local(module, name).1 {
        hir::ExprKind::Int(value) => value,
        other => panic!("`{name}` is not an integer constant: {other:?}"),
    }
}

/// The float constant that the local `name` of `main` is.
fn float(module: &hir::Module, name: &str) -> f64 {
    match local(module, name).1 {
        hir::ExprKind::Float(value) => value,
        other => panic!("`{name}` is not a float constant: {other:?}"),
    }
}

/// §370 rule 1: each operand kind and a nested operation. The control is
/// the operation in the place (§367 rule 6).
#[test]
fn each_operand_kind_gives_a_literal_const() {
    for (declaration, operation, value) in [
        ("const C = 2 * 3;", "2 * 3", 6),
        ("const C = K * 3;", "K * 3", 12),
        ("const C = FA | FB;", "FA | FB", 3),
        ("const C = (K + 1) << 2;", "(K + 1) << 2", 20),
        ("const C = M + S;", "M + S", 24),
        ("const C = -K;", "-K", -4),
        ("const C = ~(K | 1);", "~(K | 1)", -6),
    ] {
        let place = if value < 0 { "i64" } else { "u8" };
        let module = accepted(&format!(
            "{declaration} const a: {place} = C; print(`${{a}}`);"
        ));
        assert_eq!(integer(&module, "a"), value, "{declaration}");
        let control = accepted(&format!("const a: {place} = {operation}; print(`${{a}}`);"));
        // §367 rule 2b folds a `-` before a name. The checker evaluates no
        // other operation in a place (§367 rule 7).
        assert_eq!(
            matches!(local(&control, "a").1, hir::ExprKind::Int(_)),
            operation == "-K",
            "{operation}"
        );
    }
    // A module `const` of mirror constants, and one of a float constant.
    let source = "const ALL = FA | FB;\nconst TWICE = SCALE * 2;\n\
                  export function main(): void { const a: u64 = ALL; const b: f64 = TWICE; \
                  print(`${a} ${b}`); }";
    let module = check(source).unwrap_or_else(|errors| panic!("{:?}", triples(&errors)));
    assert_eq!(integer(&module, "a"), 3);
    assert_eq!(float(&module, "b"), f64::from(0.1_f32 * 2.0));
}

/// §370 rule 4: a reference takes the literal place of each consumer of
/// §367 rule 10. Each body also holds the operation itself as its control.
#[test]
fn each_place_gives_a_reference_the_literal_of_its_value() {
    for (body, control) in [
        (
            "const a: u8 = M; const b: u32 = S; const c: i64 = M; const d: f32 = M;",
            "const a: u8 = K * 2; const b: u32 = 1 << K; const c: i64 = K * 2; \
             const d: f32 = K * 2;",
        ),
        (
            "let q: u8 = 1; q = M; print(`${q}`);",
            "let q: u8 = 1; q = K * 2; print(`${q}`);",
        ),
        (
            "let q: u16 = 1; q += M; q -= S; print(`${q}`);",
            "let q: u16 = 1; q += K * 2; q -= 1 << K; print(`${q}`);",
        ),
        (
            "print(`${take8(M)} ${give()} ${byDefault()}`);",
            "print(`${take8(K * 2)}`);",
        ),
        (
            "print(`${new Box().n} ${new Box().h}`);",
            "const n: u16 = K * 2; print(`${n}`);",
        ),
        (
            "const xs: u8[] = [M, S, K]; print(`${xs.length}`);",
            "const xs: u8[] = [K * 2, 1 << K, K]; print(`${xs.length}`);",
        ),
        (
            "const t = K > 2; const v: u8 = t ? M : S; print(`${v}`);",
            "const t = K > 2; const v: u8 = t ? K * 2 : 1 << K; print(`${v}`);",
        ),
        (
            "const x: u8 = 1; const t = K > 2; const v = t ? x : M; print(`${v}`);",
            "const x: u8 = 1; const t = K > 2; const v = t ? x : K * 2; print(`${v}`);",
        ),
        (
            "const x: u8 = 1; const p = pair(x, M); const y = x + S; print(`${p} ${y}`);",
            "const x: u8 = 1; const p = pair(x, K * 2); const y = x + (1 << K); \
             print(`${p} ${y}`);",
        ),
        ("print(`${M} ${S}`);", "print(`${K * 2} ${1 << K}`);"),
    ] {
        assert_eq!(codes(body), Vec::new(), "{body}");
        assert_eq!(codes(control), Vec::new(), "{control}");
    }
    let module = accepted("const x: u8 = 1; const y = x + S; print(`${y}`);");
    assert_eq!(local(&module, "y").0, Type::U8);
    // §370 rule 4: the range rule of the literal of the value applies.
    let errors = check(&program("const C = K * 100; const a: u8 = C;")).expect_err("range");
    assert_eq!(errors.len(), 1, "{:?}", triples(&errors));
    assert_eq!(errors[0].code, RuleCode::S008);
    assert_eq!(
        errors[0].message,
        "integer literal 400 out of range for `u8`"
    );
}

/// §370 problem 4 and rule 3: the value of the declaration in its type,
/// read as a reference in an `i64` place. The control is the operation in
/// the place, which has the operation of `i64` (§367 rule 7).
#[test]
fn a_reference_has_the_value_of_the_declaration() {
    let body = "const MIN = -2147483648; const F = 1 << 40; const O = 2147483647 + 1; \
                const Q = MIN / -1; const R = -7 % 3; const D = -7 / 2; const P = 0.5 * 4; \
                const f: i64 = F; const o: i64 = O; const q: i64 = Q; const r: i64 = R; \
                const d: i64 = D; const p: f32 = P; \
                print(`${f} ${o} ${q} ${r} ${d} ${p} ${F} ${O}`);";
    let module = accepted(body);
    assert_eq!(integer(&module, "f"), 256);
    assert_eq!(integer(&module, "o"), -2147483648);
    assert_eq!(integer(&module, "q"), -2147483648);
    assert_eq!(integer(&module, "r"), -1);
    assert_eq!(integer(&module, "d"), -3);
    assert_eq!(float(&module, "p"), 2.0);
    // §370 rule 2: the declaration has the type that it has today.
    assert_eq!(local(&module, "F").0, Type::I32);
    assert_eq!(local(&module, "P").0, Type::F64);
    // Control: in an `i64` place the operation is the operation of `i64`.
    let control = accepted("const u: i64 = 1 << 40; print(`${u}`);");
    assert!(!matches!(local(&control, "u").1, hir::ExprKind::Int(256)));
}

/// §370 rule 5: a value of a float type is a float literal. The control
/// is a `const` of a float literal.
#[test]
fn a_float_value_is_a_float_literal() {
    let found = codes("const P = 0.5 * 4; const a: u32 = P;");
    assert_eq!(found, codes("const P = 2.0; const a: u32 = P;"));
    assert_eq!(found, vec![RuleCode::S008]);
    let module = accepted("const P = 0.5 * 4; const a: f32 = P; print(`${a}`);");
    assert_eq!(local(&module, "a").0, Type::F32);
}

/// §370 rule 6: a `const` with no value keeps its type in each place, so
/// a `u32` place gives S007. The control is a `const` with a value.
#[test]
fn a_const_with_no_value_keeps_its_type() {
    for declaration in [
        "const Z = 7 / 0;",
        "const Z = 7 % (K - 4);",
        "const Z = 1.0 / 0;",
        "const Z = 0.0 / 0;",
        "const Z = H * 1e308 * 10;",
    ] {
        assert_eq!(
            codes(&format!("{declaration} const a: u32 = Z;")),
            vec![RuleCode::S007],
            "{declaration}"
        );
    }
    assert_eq!(codes("const Z = 7 / 1; const a: u32 = Z;"), Vec::new());
    assert_eq!(
        codes("const Z = 7 % (K - 3); const a: u32 = Z;"),
        Vec::new()
    );
    // An initializer with a diagnostic: the declaration has the error type,
    // so the place adds no diagnostic, and the reference is not a literal.
    // The control in the same shape has no diagnostic, so the reference is
    // the literal of its value, out of range for `u8`.
    for (declaration, control) in [
        ("const Z = 300 + 0.5;", "const Z = 300 + 5;"),
        ("const Z = K * H;", "const Z = K * 100;"),
        ("const Z = 300.5 | 1;", "const Z = 300 | 1;"),
    ] {
        let alone = codes(declaration);
        assert!(!alone.is_empty(), "{declaration}");
        assert_eq!(
            codes(&format!("{declaration} const a: u8 = Z;")),
            alone,
            "{declaration}"
        );
        assert_eq!(codes(control), Vec::new(), "{control}");
        assert_eq!(
            codes(&format!("{control} const a: u8 = Z;")),
            vec![RuleCode::S008],
            "{control}"
        );
    }
}

/// §370 rule 3: each module `const` is evaluated one time. Each `const`
/// of the chain names the previous one two times, so an evaluation with
/// no memo visits 2^40 operands and does not finish. That is the reason
/// for 40 levels. Cost: one check of a 42-line program.
#[test]
fn a_chain_that_names_each_const_two_times_is_evaluated_one_time() {
    let mut source = String::from("const C0 = 5;\n");
    let mut value: i64 = 5;
    for level in 1..=40 {
        let previous = level - 1;
        source.push_str(&format!(
            "const C{level} = (C{previous} + C{previous} + 1) % 1009;\n"
        ));
        value = (value + value + 1) % 1009;
    }
    source.push_str("export function main(): void { const a: i64 = C40; print(`${a}`); }");
    let module = check(&source).unwrap_or_else(|errors| panic!("{:?}", triples(&errors)));
    assert_eq!(integer(&module, "a"), value);
}

/// §370 rule 7: each other initializer is not in the rule, so the `const`
/// keeps its type in a `u32` place. The control is an operation of the
/// rule in the same shape.
#[test]
fn each_other_initializer_keeps_its_type() {
    for (declaration, control) in [
        ("const C = give() + 1;", "const C = M + 1;"),
        ("const C = [1, 2].length + 1;", "const C = 2 + 1;"),
        ("const C = (4 as u8) + 1;", "const C = 4 + 1;"),
        (
            "let z = 4; const C = z * 2;",
            "const z = 4; const C = z * 2;",
        ),
        (
            "const A: i32 = 4; const C = A * 2;",
            "const A = 4; const C = A * 2;",
        ),
    ] {
        assert_eq!(
            codes(&format!("{declaration} const a: u32 = C;")),
            vec![RuleCode::S007],
            "{declaration}"
        );
        assert_eq!(
            codes(&format!("{control} const a: u32 = C;")),
            Vec::new(),
            "{control}"
        );
    }
    // A comparison and a logical operation are not numeric operations.
    for declaration in ["const C = K < 5;", "const C = K > 1 && K < 9;"] {
        let found = codes(&format!("{declaration} const a: u32 = C;"));
        assert!(!found.is_empty(), "{declaration}");
    }
    // `**` is not in the language.
    assert!(!codes("const C = K ** 2;").is_empty());
}

/// §370 rule 1: an import and a re-export reach the value.
#[test]
fn an_import_and_a_re_export_reach_the_value() {
    let main = "import { M, F } from \"./lib\";\nimport { M as R, T } from \"./again\";\n\
                export function main(): void { const a: u8 = M; const b: f32 = F; \
                const c: u16 = R; const d: u64 = T; print(`${a} ${b} ${c} ${d}`); }";
    let lib = "export const K = 4;\nexport const M = K * 2;\nexport const F = 0.5 * 3;\n\
               export const T = M << 3;\nexport let V = 4;\nexport const W = V * 2;\n";
    let again = "export { M, T } from \"./lib\";\n";
    let files = |main: &str| {
        check_program(&[
            SourceFile::entry("main.ts", main),
            SourceFile::new("lib.ts", lib),
            SourceFile::new("again.ts", again),
        ])
    };
    let module = files(main).unwrap_or_else(|errors| panic!("{:?}", triples(&errors)));
    assert_eq!(integer(&module, "a"), 8);
    assert_eq!(integer(&module, "c"), 8);
    assert_eq!(integer(&module, "d"), 64);
    // Control: an operation on an exported `let` keeps its type.
    let errors = files(
        "import { W } from \"./lib\";\nexport function main(): void { const a: u8 = W; print(`${a}`); }",
    )
    .expect_err("W");
    assert_eq!(errors[0].code, RuleCode::S007);
}

/// A local of the same name hides a module `const`, also as an operand.
#[test]
fn a_local_hides_a_module_const_of_the_same_name() {
    // The module `M` is 8. The local `M` is 300, out of range for `u8`.
    let errors = check(&program("const M = K * 75; const a: u8 = M;")).expect_err("local");
    assert_eq!(errors[0].code, RuleCode::S008);
    assert_eq!(
        errors[0].message,
        "integer literal 300 out of range for `u8`"
    );
    let errors =
        check(&program("const K = 100; const C = K * 3; const a: u8 = C;")).expect_err("operand");
    assert_eq!(
        errors[0].message,
        "integer literal 300 out of range for `u8`"
    );
    // A local `let` hides the module `const`, and it is not a literal.
    let errors = check(&program("let M = 8; const a: u8 = M;")).expect_err("let");
    assert_eq!(errors[0].code, RuleCode::S007);
    // Control: the module `M` is 8.
    let module = accepted("const a: u8 = M; print(`${a}`);");
    assert_eq!(integer(&module, "a"), 8);
}
