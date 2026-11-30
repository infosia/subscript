//! A numeric literal `const` is its literal in a literal place, and an
//! operation on literals has the type of its place (compiler.md §367).
//! Each test has the literal form as its control.
//! Cost: warm debug test execution about 1.7 s, checker only; the
//! derived rule 11 comparison takes nearly all of it.

use subscript_compiler::{check_program, hir, Diagnostic, Pos, RuleCode, SourceFile, Type};

/// The module constants of the tests.
const PRELUDE: &str = "const K = 64;\nconst H = 0.5;\nconst NEG = -3;\nconst KK = K;\n";

fn check(program: &str) -> Result<hir::Module, Vec<Diagnostic>> {
    check_program(&[SourceFile::entry("main.ts", program)])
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
             export function main(): void {{ {body} }}"
    )
}

fn accepted(body: &str) -> hir::Module {
    let source = program(body);
    check(&source).unwrap_or_else(|errors| panic!("{body}: {:?}", triples(&errors)))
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

/// The value of an atom of the rule 11 comparison.
fn atom_value(atom: &str) -> f64 {
    match atom {
        "K" => 3.0,
        "H" => 0.5,
        "N" => -2.0,
        literal => literal.parse().expect("numeric literal"),
    }
}

/// True for an equality of two atoms with different values. An
/// unannotated `const` has a literal type, so `tsc` rejects such a test
/// with TS2367, and the checker gives S100 (§330 rule 3a). A `const` with
/// a type annotation has no literal type. This is a wanted difference.
fn disjoint_literal_equality(form: &str) -> bool {
    let parts: Vec<&str> = form.split(' ').collect();
    match parts.as_slice() {
        [a, operator, b] if ["==", "!=", "===", "!=="].contains(operator) => {
            atom_value(a) != atom_value(b)
        }
        _ => false,
    }
}

/// The forms of the rule 11 comparison: plain literals and names, with
/// no place from outside and no typed expression.
fn rule_eleven_forms() -> Vec<String> {
    let atoms = ["1", "0.5", "K", "H", "N"];
    let operators = [
        "+", "-", "*", "/", "%", "|", "&", "^", "<<", ">>", ">>>", "<", "<=", ">", ">=", "==",
        "!=", "===", "!==",
    ];
    let mut forms = Vec::new();
    for a in atoms {
        for b in atoms {
            for operator in operators {
                forms.push(format!("{a} {operator} {b}"));
            }
            forms.push(format!("t ? {a} : {b}"));
            forms.push(format!("pair({a}, {b})"));
            forms.push(format!("[{a}, {b}]"));
        }
    }
    // One nested form of each kind, over a small set.
    let small = ["1", "0.5", "K", "H"];
    for a in small {
        for b in small {
            for c in small {
                for operator in ["+", "/", "|", "<"] {
                    forms.push(format!("{a} {operator} ({b} * {c})"));
                }
                forms.push(format!("t ? {a} : ({b} * {c})"));
                forms.push(format!("pair({a}, {b} * {c})"));
                forms.push(format!("[{a}, {b} * {c}]"));
            }
        }
    }
    forms
}

/// The type of the local `a` of `f`, or the code of the first diagnostic.
fn rule_eleven_result(declarations: &str, form: &str) -> Result<Type, RuleCode> {
    let source = format!(
        "{declarations}function pair<T>(a: T, b: T): T {{ return b; }}\n\
         function f(t: boolean): void {{ const a = {form}; print(`${{a}}`); }}\n\
         export function main(): void {{ f(true); }}"
    );
    let module = check(&source).map_err(|errors| errors[0].code)?;
    let f = module
        .functions
        .iter()
        .find(|function| function.name == "f")
        .expect("f");
    Ok(f.body
        .iter()
        .find_map(|statement| match statement {
            hir::Stmt::Let { name, ty, .. } if name == "a" => Some(ty.clone()),
            _ => None,
        })
        .expect("local `a`"))
}

/// §367 rules 2a and 11: with no place from outside, a numeric literal
/// `const` gives each form the result that a `const` with a type
/// annotation gives. The forms are derived, not listed. A form whose
/// result changes by rule 2a (a name takes the type of a typed operand)
/// cannot occur here, because no form holds a typed expression. In the
/// one excluded class, [`disjoint_literal_equality`], the result is the
/// annotated result or S100.
/// Cost: warm debug test execution about 1.7 s, checker only, two checks
/// of each of 998 forms.
#[test]
fn a_literal_const_gives_the_result_of_an_annotated_const() {
    let literal = "const K = 3;\nconst H = 0.5;\nconst N = -2;\n";
    let annotated = "const K: i32 = 3;\nconst H: f64 = 0.5;\nconst N: i32 = -2;\n";
    let mismatches: Vec<String> = rule_eleven_forms()
        .iter()
        .filter_map(|form| {
            let found = rule_eleven_result(literal, form);
            let expected = rule_eleven_result(annotated, form);
            let wanted = disjoint_literal_equality(form) && found == Err(RuleCode::S100);
            (found != expected && !wanted)
                .then(|| format!("{form}: {found:?}, annotated {expected:?}"))
        })
        .collect();
    assert!(
        mismatches.is_empty(),
        "{} mismatches:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

/// §367 rules 2a and 11: an integer literal before a float literal
/// `const` takes the type of the `const`, as at the contract pin. A typed
/// expression gives its type to a name.
#[test]
fn a_literal_takes_its_place_from_a_name() {
    for declaration in ["", "const HALF = 0.5;"] {
        let half = if declaration.is_empty() { "H" } else { "HALF" };
        let module = accepted(&format!(
            "{declaration} const t = K > 1; \
             const a = 1 / {half}; const b = 2 * {half}; const c = 1 - {half}; \
             const d = 1 / (2 * {half}); const e = 0 < {half}; const f = t ? 1 : {half}; \
             const g = pair({half}, 3); const h = pair(3, {half}); \
             print(`${{a}} ${{b}} ${{c}} ${{d}} ${{e}} ${{f}} ${{g}} ${{h}}`);"
        ));
        for (name, ty) in [
            ("a", Type::F64),
            ("b", Type::F64),
            ("c", Type::F64),
            ("d", Type::F64),
            ("e", Type::Bool),
            ("f", Type::F64),
            ("g", Type::F64),
            ("h", Type::F64),
        ] {
            assert_eq!(local_type(&module, name), ty, "{half}: {name}");
        }
    }
    // Two names with different declared types give each other no place.
    assert_eq!(codes("const a = K / H;"), vec![RuleCode::S007]);
    // A typed expression gives its type to a name.
    let module = accepted(
        "const L = 7; const x: u8 = 1; const t = x > 0; let q: u8 = 2; q += K; \
         const a = x + K; const b = [x, K]; const c = pair(x, K); const d = t ? x : K; \
         const f: u32 = K | 1; const g: u8 = K; \
         print(`${a} ${b.length} ${c} ${d} ${f} ${g} ${q} ${L}`);",
    );
    for (name, ty) in [
        ("a", Type::U8),
        ("b", Type::array(Type::U8)),
        ("c", Type::U8),
        ("d", Type::U8),
        ("f", Type::U32),
        ("g", Type::U8),
    ] {
        assert_eq!(local_type(&module, name), ty, "{name}");
    }
}

/// §367 rule 3: a `-` before a name that stands for a literal has the
/// range rule of the negative literal. The literal form is the control.
#[test]
fn a_negated_name_has_the_range_of_the_negative_literal() {
    for (body, message) in [
        (
            "const a: u32 = -K;",
            "integer literal -64 out of range for `u32`",
        ),
        (
            "const a: u8 = -(K);",
            "integer literal -64 out of range for `u8`",
        ),
    ] {
        let errors = check(&program(body)).expect_err(body);
        assert_eq!(errors.len(), 1, "{body}: {:?}", triples(&errors));
        assert_eq!(errors[0].message, message, "{body}");
        assert_eq!(codes(body), vec![RuleCode::S008], "{body}");
        assert_eq!(codes(&literal_form(body)), vec![RuleCode::S008], "{body}");
    }
    // A negative `const` negated is positive: the control is the literal
    // of the value. `~K` keeps the result of `~64`.
    for place in ["u32", "i64", "u8"] {
        let body = format!("const a: {place} = -NEG; print(`${{a}}`);");
        assert_eq!(codes(&body), Vec::new(), "{body}");
        assert_eq!(codes(&body.replace("-NEG", "3")), Vec::new(), "{body}");
        let body = format!("const b: {place} = ~K; print(`${{b}}`);");
        assert_eq!(codes(&body), codes(&literal_form(&body)), "{body}");
    }
    let module = accepted(
        "const a: u32 = -NEG; const b: i64 = -NEG; const c = -K; print(`${a} ${b} ${c}`);",
    );
    assert_eq!(local_type(&module, "a"), Type::U32);
    assert_eq!(local_type(&module, "b"), Type::I64);
    assert_eq!(local_type(&module, "c"), Type::I32);
    // A float `const` negated in an integer place is the fractional literal.
    assert_eq!(codes("const a: i32 = -H;"), codes("const a: i32 = -0.5;"));
    assert_eq!(codes("const a: i32 = -H;"), vec![RuleCode::S008]);
}

/// The codes of `body`, or an empty list if the checker accepts it.
fn codes(body: &str) -> Vec<RuleCode> {
    match check(&program(body)) {
        Ok(_) => Vec::new(),
        Err(errors) => errors.iter().map(|error| error.code).collect(),
    }
}

/// `body` with each name of the prelude replaced by its literal.
fn literal_form(body: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if out.ends_with("const ") {
            out.push_str(word);
            word.clear();
            return;
        }
        out.push_str(match word.as_str() {
            "K" | "KK" => "64",
            "H" => "0.5",
            "NEG" => "(-3)",
            "L" => "7",
            other => other,
        });
        word.clear();
    };
    for c in body.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// §367 rules 2 and 10: each place gives a reference the type that it
/// gives the literal. The literal form is the control.
#[test]
fn each_place_gives_a_reference_the_type_of_the_literal() {
    for body in [
        "const L = 7; const a: u8 = K; const b: u32 = L; const c: i64 = NEG; const d: f32 = H; \
         const e: f32 = KK; print(`${a} ${b} ${c} ${d} ${e}`);",
        "const L = 7; let q: u8 = 1; q = K; q = L; print(`${q}`);",
        "const L = 7; let q: u16 = 1; q += K; q -= L; q *= KK; print(`${q}`);",
        "const L = 7; print(`${take8(K)} ${take8(L)} ${takeF(H)}`);",
        "print(`${give()}`);",
        "print(`${new Box().n} ${new Box().h}`);",
        "print(`${byDefault()}`);",
        "const L = 7; const xs: u8[] = [K, L, KK]; print(`${xs.length}`);",
        "const L = 7; const t = L > 2; const v: u8 = t ? K : L; print(`${v}`);",
        "const L = 7; const x: u8 = 1; const t = L > 2; const v = t ? x : K; print(`${v}`);",
        "const L = 7; const x: u8 = 1; const xs = [x, K, L]; print(`${xs.length}`);",
        "const L = 7; print(`${K} ${L} ${H} ${NEG}`);",
        "const L = 7; const x: u8 = 1; const p = pair(x, K); const r = pair(L, x); \
         print(`${p} ${r}`);",
    ] {
        let source = format!(
            "{PRELUDE}function take8(v: u8): u8 {{ return v; }}\n\
             function takeF(v: f32): f32 {{ return v; }}\n\
             function give(): u16 {{ return K; }}\n\
             function byDefault(v: u8 = K): u8 {{ return v; }}\n\
             function pair<T>(a: T, b: T): T {{ return b; }}\n\
             class Box {{ n: u16 = K; h: f32 = H; }}\n\
             export function main(): void {{ {} }}",
            "{}"
        );
        for form in [body.to_string(), literal_form(body)] {
            let source = source.replace("{}", &form);
            if let Err(errors) = check(&source) {
                panic!("{form}: {:?}", triples(&errors));
            }
        }
    }
}

/// §367 rule 3: the range rule and the fraction rule of a literal apply.
#[test]
fn a_reference_has_the_diagnostics_of_the_literal() {
    for body in [
        "const a: u8 = NEG;",
        "const a: i32 = H;",
        "const a: u8 = NEG + 5;",
    ] {
        let expected = codes(&literal_form(body));
        assert!(!expected.is_empty(), "{body}");
        assert_eq!(codes(body), expected, "{body}");
    }
    // The value 300 is out of range for `u8`.
    let source = "const K = 300;\nexport function main(): void { const a: u8 = K; }";
    let errors = check(source).expect_err("out of range");
    assert_eq!(errors.len(), 1, "{:?}", triples(&errors));
    assert_eq!(errors[0].code, RuleCode::S008);
    assert_eq!(
        errors[0].message,
        "integer literal 300 out of range for `u8`"
    );
    // The negative value names its sign.
    let source = "const M = -300;\nexport function main(): void { const a: i8 = M; }";
    let errors = check(source).expect_err("out of range");
    assert_eq!(
        errors[0].message,
        "integer literal -300 out of range for `i8`"
    );
}

/// §367 rules 4 and 5: an annotated `const` and a `let` are not literals.
#[test]
fn an_annotated_const_and_a_let_keep_their_type() {
    for (body, control) in [
        (
            "const A: i32 = 64; const a: u8 = A;",
            "const A = 64; const a: u8 = A;",
        ),
        (
            "let z = K; const y: u32 = z;",
            "const z = K; const y: u32 = z;",
        ),
        (
            "let z = 64; const y: u32 = z;",
            "const z = 64; const y: u32 = z;",
        ),
    ] {
        assert_eq!(codes(body), vec![RuleCode::S007], "{body}");
        assert_eq!(codes(control), Vec::new(), "{control}");
    }
    // §367 rule 4: the declaration does not change.
    let errors = check("const BIG = 5000000000;\nexport function main(): void {}")
        .expect_err("out of range for `i32`");
    assert_eq!(errors[0].code, RuleCode::S008);
}

/// §367 rule 6: each operator of the rule in an integer place and in a
/// float place, with the literal form as the control.
#[test]
fn each_operator_gives_its_place_to_its_operands() {
    let operators = ["+", "-", "*", "/", "%", "|", "&", "^", "<<", ">>", ">>>"];
    for place in ["u32", "u8", "i64", "f32", "f64"] {
        let float = place.starts_with('f');
        for operator in operators {
            let body = format!("const L = 3; const v: {place} = K {operator} L;");
            let found = codes(&body);
            assert_eq!(found, codes(&literal_form(&body)), "{body}");
            // §367 rule 7: a bitwise operation and a shift are not in the
            // language for a float type; each other operation is.
            let float_rejected = float && !["+", "-", "*", "/", "%"].contains(&operator);
            assert_eq!(found.is_empty(), !float_rejected, "{body}: {found:?}");
        }
        for unary in ["-", "~"] {
            let body = format!("const v: {place} = {unary}(K | 0);");
            let found = codes(&body);
            assert_eq!(found, codes(&literal_form(&body)), "{body}");
        }
        let body = format!("const L = 3; const v: {place} = (L + 1) * (K - L);");
        assert_eq!(codes(&body), codes(&literal_form(&body)), "{body}");
    }
    // The recursive form of the rule: three `u32` operands.
    let module = accepted(
        "const L = 3; const v: u32 = (1 | 2) << K; const w: u32 = ~L; print(`${v} ${w}`);",
    );
    assert_eq!(local_type(&module, "v"), Type::U32);
    assert_eq!(local_type(&module, "w"), Type::U32);
    // A non-literal operand gives the operation no place.
    let found = codes("const x: i32 = 1; const v: u32 = x | 2;");
    assert_eq!(found, vec![RuleCode::S007]);
}

/// §367 rule 7: `%` and a shift in a float place have the diagnostic of
/// the operation of the float type, as the literal form has.
#[test]
fn a_float_place_keeps_the_diagnostic_of_its_operation() {
    for body in [
        "const v: f32 = K << 1;",
        "const v: f64 = K >> 1;",
        "const v: f32 = K | H;",
    ] {
        let found = codes(body);
        assert!(!found.is_empty(), "{body}");
        assert_eq!(found, codes(&literal_form(body)), "{body}");
    }
    let module = accepted("const v: f32 = K % 5; const w: f64 = K / 128; print(`${v} ${w}`);");
    assert_eq!(local_type(&module, "v"), Type::F32);
    assert_eq!(local_type(&module, "w"), Type::F64);
}

/// A local of the same name hides a module `const`.
#[test]
fn a_local_hides_a_module_const_of_the_same_name() {
    let module = |body: &str| format!("const K = 300;\nexport function main(): void {{ {body} }}");
    // The local `const` is the literal.
    assert!(check(&module("const K = 5; const a: u8 = K; print(`${a}`);")).is_ok());
    // A local `let` is not a literal, and it hides the module `const`.
    let errors = check(&module("let K = 5; const a: u8 = K; print(`${a}`);")).expect_err("let");
    assert_eq!(errors[0].code, RuleCode::S007);
    // A parameter hides it.
    let errors = check(
        "const K = 5;\nfunction f(K: i32): u8 { return K; }\nexport function main(): void { print(`${f(1)}`); }",
    )
    .expect_err("parameter");
    assert_eq!(errors[0].code, RuleCode::S007);
    // Control: the module `const` 300 is out of range in a `u8` place.
    let errors = check(&module("const a: u8 = K; print(`${a}`);")).expect_err("range");
    assert_eq!(errors[0].code, RuleCode::S008);
}

/// A `const` in a lambda that names a `const` of the enclosing function.
#[test]
fn a_lambda_const_names_a_const_of_its_function() {
    for body in [
        "const L = 7; const f = (): u8 => { const M = L; return M; }; print(`${f()}`);",
        "const L = 7; const f = (): u8 => { const M = 7; return M; }; print(`${f()}`);",
        "const L = 7; const f = (): u8 => L; print(`${f()} ${L}`);",
    ] {
        accepted(body);
    }
}

/// §367 rule 1: an import and a re-export reach the literal.
#[test]
fn an_import_and_a_re_export_reach_the_literal() {
    let main = "import { K, NEG } from \"./lib\";\nimport { K as R, H } from \"./again\";\n\
                export function main(): void { const a: u8 = K; const b: i8 = NEG; \
                const c: u16 = R; const d: f32 = H; print(`${a} ${b} ${c} ${d}`); }";
    let lib = "export const K = 64;\nexport const NEG = -3;\nexport const H = 0.5;\n\
               export let V = 64;\nexport const A: i32 = 64;\n";
    let again = "export { K, H } from \"./lib\";\n";
    let files = |main: &str| {
        check_program(&[
            SourceFile::entry("main.ts", main),
            SourceFile::new("lib.ts", lib),
            SourceFile::new("again.ts", again),
        ])
    };
    if let Err(errors) = files(main) {
        panic!("{:?}", triples(&errors));
    }
    // Control: an exported `let` and an annotated `const` keep their type.
    for name in ["V", "A"] {
        let main = format!(
            "import {{ {name} }} from \"./lib\";\nexport function main(): void {{ const a: u8 = {name}; print(`${{a}}`); }}"
        );
        let errors = files(&main).expect_err(name);
        assert_eq!(errors[0].code, RuleCode::S007, "{name}");
    }
}

/// §367 rule 2: a parameter property reads a module `const` default with
/// the type of its declaration, as it reads the literal.
#[test]
fn a_parameter_property_default_has_the_type_of_the_declaration() {
    for default in ["K", "64"] {
        let source = format!(
            "{PRELUDE}class P {{ constructor(public n = {default}) {{}} }}\n\
             export function main(): void {{ const p = new P(); const v: i32 = p.n; print(`${{v}}`); }}"
        );
        if let Err(errors) = check(&source) {
            panic!("{default}: {:?}", triples(&errors));
        }
    }
}
