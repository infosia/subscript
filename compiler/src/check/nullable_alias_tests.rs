//! compiler.md §407 rules 1 to 8 and 10: a string-literal alias has a
//! nullable form.
//! Test module cost (debug): 202 in-process checker calls, no compiler,
//! engine, or `tsc` subprocess. Measured: 0.07 s (19 tests).

use crate::types::Type;
use crate::{check_program, hir, Diagnostic, SourceFile};

const ALIASES: &str = "type A = \"a\" | \"b\";\n\
                       type B = \"a\" | \"b\";\n\
                       type W = CEnum<{ low: 3; high: 0; }>;\n";

fn checks(source: &str) -> Result<hir::Module, Vec<Diagnostic>> {
    check_program(&[SourceFile::entry(
        "alias.ts",
        format!("{ALIASES}{source}\nexport function main(): void {{}}\n"),
    )])
}

fn accepts(source: &str) -> hir::Module {
    checks(source).unwrap_or_else(|errors| panic!("{source}: {errors:?}"))
}

/// Asserts that the first diagnostic has `code` and contains `message`.
fn rejects(source: &str, code: &str, message: &str) {
    let errors = checks(source).expect_err(source);
    assert!(
        errors
            .first()
            .is_some_and(|error| error.code.as_str() == code && error.message.contains(message)),
        "{source}: {errors:?}"
    );
}

/// Whether any type of the module holds a nullable string-literal alias
/// outside a function-type parameter or result.
fn holds_nullable_alias(module: &mut hir::Module) -> bool {
    let mut found = false;
    hir::spelling::for_each_type(module, &mut |ty, _, _| {
        found |= hir::nullable_alias::nested_position(ty, Some(hir::nullable_alias::TYPE_ARGUMENT))
            .is_some();
    });
    found
}

/// Rule 1: each position. The control is the same position with `i32`,
/// which has no nullable form.
#[test]
fn rule_1_each_value_position_accepts_the_nullable_form() {
    for (source, control) in [
        (
            "class C { f: A | null = null; }",
            "class C { f: i32 | null = null; }",
        ),
        (
            "class C { static f: A | null = null; }",
            "class C { static f: i32 | null = null; }",
        ),
        (
            "class C { constructor(readonly f: A | null) {} }",
            "class C { constructor(readonly f: i32 | null) {} }",
        ),
        ("let g: A | null = null;", "let g: i32 | null = null;"),
        (
            "function f(): void { const l: A | null = null; }",
            "function f(): void { const l: i32 | null = null; }",
        ),
        (
            "function f(p: A | null): A | null { return p; }",
            "function f(p: i32 | null): i32 | null { return p; }",
        ),
        (
            "class C { m(p: W | null): W | null { return p; } }",
            "class C { m(p: i32 | null): i32 | null { return p; } }",
        ),
        (
            "const f = (p: A | null): A | null => p;",
            "const f = (p: i32 | null): i32 | null => p;",
        ),
        (
            "type F = (p: A | null) => A | null;",
            "type F = (p: i32 | null) => i32 | null;",
        ),
    ] {
        accepts(source);
        rejects(control, "S011", "is none of these");
    }
    // An inline union of literals with `null` stays rejected.
    let errors = checks("let g: \"a\" | \"b\" | null = null;").expect_err("inline union");
    assert!(!errors.is_empty());
    // The nullable form is `A | null` only: a result `A | undefined` stays S011.
    rejects(
        "function f(): A | undefined { return undefined; }",
        "S011",
        "`A | undefined` is not a reference type union",
    );
}

/// Rule 2: `null`, an `A`, and a member literal convert to `A | null`; an
/// `A | null` does not convert to `A`, to `string`, or to another alias.
#[test]
fn rule_2_conversions_go_into_the_nullable_form_only() {
    accepts(
        "function f(a: A): void {\n\
         let x: A | null = null;\n\
         x = a;\n\
         x = \"b\";\n\
         }",
    );
    for target in ["A", "string", "B | null"] {
        rejects(
            &format!("function f(x: A | null): {target} {{ return x; }}"),
            "S100",
            "type mismatch",
        );
    }
    // Control: the narrowed value converts to `A`.
    accepts("function f(x: A | null): A { return x === null ? \"a\" : x; }");
}

/// Rule 3: each null test with `null` on each side narrows to `A`. The
/// control uses the value with no test.
#[test]
fn rule_3_each_null_test_narrows_to_the_alias() {
    for test in ["x !== null", "null !== x", "x != null", "null != x"] {
        accepts(&format!(
            "function g(a: A): void {{}}\n\
             function f(x: A | null): void {{ if ({test}) {{ g(x); }} }}"
        ));
    }
    for test in ["x === null", "null === x", "x == null", "null == x"] {
        accepts(&format!(
            "function g(a: A): void {{}}\n\
             function f(x: A | null): void {{ if ({test}) {{ return; }} g(x); }}"
        ));
    }
    // A non-null assignment narrows.
    accepts(
        "function g(a: A): void {}\n\
         function f(): void { let x: A | null = null; x = \"a\"; g(x); }",
    );
    rejects(
        "function g(a: A): void {}\n\
         function f(x: A | null): void { g(x); }",
        "S100",
        "type mismatch",
    );
}

/// Rule 4: equality with `A | null`, `A`, and a member literal. The
/// control compares with `string` and with another alias.
#[test]
fn rule_4_equality_admits_the_alias_and_its_members() {
    for right in ["y", "a", "\"b\""] {
        for op in ["===", "!==", "==", "!="] {
            accepts(&format!(
                "function f(x: A | null, y: A | null, a: A): boolean {{ return x {op} {right}; }}"
            ));
        }
    }
    rejects(
        "function f(x: A | null, s: string): boolean { return x === s; }",
        "S100",
        "not defined",
    );
    rejects(
        "function f(x: A | null, y: B | null): boolean { return x === y; }",
        "S100",
        "not defined",
    );
}

/// Rule 5: `??` gives `A` for an `A` fallback and `A | null` for a
/// nullable fallback; `??=` narrows.
#[test]
fn rule_5_nullish_operators_give_the_rule_types() {
    accepts("function f(x: A | null): A { return x ?? \"a\"; }");
    accepts("function f(x: A | null, y: A | null): A | null { return x ?? y; }");
    accepts("function f(x: A | null): A | null { return x ?? null; }");
    accepts(
        "function g(a: A): void {}\n\
         function f(x: A | null): void { x ??= \"b\"; g(x); }",
    );
    // Control: a nullable fallback gives `A | null`, which is not an `A`.
    rejects(
        "function f(x: A | null, y: A | null): A { return x ?? y; }",
        "S100",
        "type mismatch",
    );
}

/// Rule 10: the HIR that lowering reads holds no nullable alias type, and
/// a `null` of the alias is its reserved discriminant.
#[test]
fn rule_10_the_module_holds_no_nullable_alias_type() {
    let mut module = accepts(
        "function f(x: W | null): boolean { return x === null; }\n\
         let g: A | null = null;",
    );
    assert!(!holds_nullable_alias(&mut module));
    let global = module
        .globals
        .iter()
        .find(|global| global.name.ends_with('g'))
        .expect("global g");
    assert_eq!(global.init.kind, hir::ExprKind::Int(-1));
    // Control: a nullable class keeps its nullable type and its `null`.
    let module = accepts("class C {}\nlet g: C | null = null;");
    let global = module
        .globals
        .iter()
        .find(|global| global.name.ends_with('g'))
        .expect("global g");
    assert_eq!(global.init.kind, hir::ExprKind::Null);
    assert!(format!("{:?}", global.ty).starts_with("Nullable("));
}

/// Rule 7 in the present form: a nested position keeps S011.
#[test]
fn nested_positions_stay_rejected() {
    for source in [
        "const xs: (A | null)[] = [];",
        "function f(x: A | null): void { const xs = [x]; }",
        "class Box<T> { constructor(readonly v: T) {} }\nconst b = new Box<A | null>(null);",
        "async function f(): Promise<A | null> { return null; }",
    ] {
        rejects(source, "S011", "string-literal alias `A | null`");
    }
}

/// Rule 6: each place that formats a value states the null test. The
/// control is the same place after a null test, which checks.
#[test]
fn rule_6_each_formatted_place_states_the_null_test() {
    const FIX: &str = "a null test first gives the alias `A`";
    for (code, body, control) in [
        (
            "S100",
            "return `${x}`;",
            "return x !== null ? `${x}` : \"\";",
        ),
        (
            "S100",
            "return \"v\" + x;",
            "return x !== null ? \"v\" + x : \"\";",
        ),
        (
            "S100",
            "let s = \"v\"; s += x; return s;",
            "let s = \"v\"; if (x !== null) { s += x; } return s;",
        ),
        (
            "S100",
            "const s: string = x; return s;",
            "if (x === null) { return \"\"; } const s: string = x; return s;",
        ),
        (
            "S100",
            "print(x); return \"\";",
            "if (x !== null) { print(x); } return \"\";",
        ),
        (
            "S100",
            "return x as string;",
            "return x !== null ? `${x}` : \"\";",
        ),
    ] {
        rejects(
            &format!("function f(x: A | null): string {{ {body} }}"),
            code,
            FIX,
        );
        accepts(&format!("function f(x: A | null): string {{ {control} }}"));
    }
    // `string | null as string` states the null test of a `string`, and
    // carries a "TypeScript accepts" block.
    let errors = checks("function f(s: string | null): string { return s as string; }")
        .expect_err("nullable string assertion");
    assert!(
        errors[0]
            .message
            .contains("a null test first gives a `string`")
            && errors[0].divergence.is_some(),
        "{errors:?}"
    );
    // An `A | null` argument for an `A` parameter states the same fix.
    rejects(
        "function g(a: A): void {}\nfunction f(x: A | null): void { g(x); }",
        "S100",
        FIX,
    );
}

/// The diagnostics of rule 6 carry a "TypeScript accepts" block where
/// `tsc` accepts the form, and none where `tsc` rejects it.
#[test]
fn rule_6_divergence_blocks_follow_the_tsc_class() {
    for (body, diverges) in [
        ("return `${x}`;", true),
        ("return \"v\" + x;", true),
        ("let s = \"v\"; s += x; return s;", true),
        ("return x as string;", true),
        ("const y: A = x as A; return `${y}`;", true),
        ("print(x); return \"\";", false),
        ("const s: string = x; return s;", false),
    ] {
        let source = format!("function f(x: A | null): string {{ {body} }}");
        let errors = checks(&source).expect_err(&source);
        assert_eq!(
            errors[0].divergence.is_some(),
            diverges,
            "{source}: {errors:?}"
        );
    }
}

/// Rule 7: each nested position gives S011 that names the position. The
/// control is the same position with the alias itself.
#[test]
fn rule_7_each_nested_position_names_the_position() {
    for (source, control, position) in [
        (
            "const xs: (A | null)[] = [];",
            "const xs: A[] = [];",
            "an array element",
        ),
        (
            "function f(x: A | null): void { const xs = [x]; }",
            "function f(x: A): void { const xs = [x]; }",
            "an array element",
        ),
        (
            "class Box<T> { constructor(readonly v: T) {} }\nconst b = new Box<A | null>(null);",
            "class Box<T> { constructor(readonly v: T) {} }\nconst b = new Box<A>(\"a\");",
            "a type argument",
        ),
        (
            "class Box<T> { constructor(readonly v: T) {} }\nfunction f(x: A | null): void { const b = new Box(x); }",
            "class Box<T> { constructor(readonly v: T) {} }\nfunction f(x: A): void { const b = new Box(x); }",
            "a type argument",
        ),
        (
            "function id<T>(v: T): T { return v; }\nfunction f(x: A | null): void { const b = id(x); }",
            "function id<T>(v: T): T { return v; }\nfunction f(x: A): void { const b = id(x); }",
            "a type argument",
        ),
        (
            "const m = new Map<i32, A | null>();",
            "const m = new Map<i32, A>();",
            "a `Map` value",
        ),
        (
            "function f(xs: FixedArray<A | null, 2>): void {}",
            "function f(xs: FixedArray<A, 2>): void {}",
            "a `FixedArray` element",
        ),
        (
            "async function f(): Promise<A | null> { return null; }",
            "async function f(): Promise<A> { return \"a\"; }",
            "the result of an async function",
        ),
        (
            "function* f(): Generator<A | null> { yield null; }",
            "function* f(): Generator<A> { yield \"a\"; }",
            "the result of a generator",
        ),
    ] {
        rejects(source, "S011", &format!("not as {position}"));
        accepts(control);
    }
    // A `Map` key and a `Set` element keep S014, which names the type.
    for source in [
        "const m = new Map<A | null, i32>();",
        "const s = new Set<A | null>();",
    ] {
        rejects(
            source,
            "S014",
            "`A | null` is not a permitted Map/Set key kind",
        );
    }
    accepts("const s = new Set<i32>();");
    // One declaration gives one diagnostic: a later read of the binding,
    // of a field, and of a call result gives none.
    let errors = checks(
        "class H { xs: (A | null)[] = []; }\n\
         function g(): (A | null)[] { return []; }\n\
         function f(h: H): i32 {\n\
         const xs: (A | null)[] = [null, \"a\"];\n\
         return xs.length + h.xs.length + g().length;\n\
         }",
    )
    .expect_err("nested reads");
    assert_eq!(
        errors
            .iter()
            .map(|error| error.pos.line)
            .collect::<Vec<_>>(),
        vec![4, 5, 7],
        "{errors:?}"
    );
}

/// Rule 8: each boundary position gives a diagnostic that names the
/// declaration. The control is the same declaration with the alias.
#[test]
fn rule_8_each_boundary_position_names_the_declaration() {
    for (source, control, code, declaration) in [
        (
            "@Descriptor\nclass D { m?: A | null = null; }",
            "@Descriptor\nclass D { m?: A = \"a\"; }",
            "S011",
            "the field `m` of `D`",
        ),
        (
            "class M { v: i32 = 0; }\nfunction w(i: Inbox<M>, o: Outbox<M>, n: A | null = null): void {}\nfunction s(): void { const a = Worker.spawn<M, M>(w); a.close(); a.join(); }",
            "class M { v: i32 = 0; }\nfunction w(i: Inbox<M>, o: Outbox<M>, n: A = \"a\"): void {}\nfunction s(): void { const a = Worker.spawn<M, M>(w); a.close(); a.join(); }",
            "S011",
            "the parameter `n` of the `Worker.spawn` entry `w`",
        ),
        (
            "class M { v: A | null = null; }\nfunction w(i: Inbox<M>, o: Outbox<M>): void {}\nfunction s(): void { const a = Worker.spawn<M, M>(w); a.close(); a.join(); }",
            "class M { v: A = \"a\"; }\nfunction w(i: Inbox<M>, o: Outbox<M>): void {}\nfunction s(): void { const a = Worker.spawn<M, M>(w); a.close(); a.join(); }",
            "S100",
            "`M.v`",
        ),
        (
            "@ValueType\nclass V { m: W | null = null; }",
            "@ValueType\nclass V { m: W = \"low\"; }",
            "S011",
            "the field `m` of the value class `V` cannot have the type `W | null`: a value class has the layout of its C struct, and has no nullable alias field",
        ),
        (
            "@ValueType\nclass V { m = null as A | null; }",
            "@ValueType\nclass V { m: A = \"a\"; }",
            "S011",
            "the field `m` of the value class `V`",
        ),
    ] {
        rejects(source, code, declaration);
        accepts(control);
    }
    // A host entry names the entry.
    let errors = check_program(&[SourceFile::entry(
        "alias.ts",
        format!("{ALIASES}export function tick(x: A | null): void {{}}\nexport function main(): void {{}}\n"),
    )])
    .expect_err("host entry");
    assert!(
        errors[0].message.contains("entry export `tick`"),
        "{errors:?}"
    );
}

/// Rule 8: a mirror declaration names the foreign function, the
/// parameter, or the member. The control is the direct wire alias.
#[test]
fn rule_8_each_mirror_position_names_the_declaration() {
    let mirror = |declaration: &str| {
        check_program(&[
            SourceFile::ambient(
                "mirror.d.ts",
                format!(
                    "// @subscript-c-header include=\"probe.h\"\ntype W = CEnum<{{ low: 0; high: 1; }}>;\n{declaration}\n"
                ),
            ),
            SourceFile::entry("main.ts", "export function main(): void {}\n"),
        ])
    };
    for (declaration, named) in [
        ("declare function give(): W | null;", "the result of `give`"),
        ("declare function take(x: W | null): void;", "`x` nests"),
        (
            "declare class Rec { m: W | null; constructor(m: W | null); }",
            "member `m`",
        ),
    ] {
        let errors = mirror(declaration).expect_err(declaration);
        assert!(
            errors[0].code.as_str() == "S100" && errors[0].message.contains(named),
            "{declaration}: {errors:?}"
        );
    }
    mirror("declare function give(): W;\ndeclare function take(x: W): void;")
        .expect("a direct wire alias crosses the boundary");
}

/// Rule 8: `x?: A | null` stays S012, and its text names a form that
/// checks. `m?: A | null` of a descriptor stays rejected.
#[test]
fn rule_8_optional_forms_stay_rejected_and_name_a_form_that_checks() {
    rejects(
        "function f(x?: A | null): void {}",
        "S012",
        "write `x: A | null = null`",
    );
    accepts("function f(x: A | null = null): A { return x ?? \"a\"; }");
    rejects(
        "@Descriptor\nclass D { m?: A | null; }",
        "S012",
        "optional descriptor members require a default initializer",
    );
}

/// The suggested form of each new diagnostic checks: a null test before
/// the formatted read (rule 6), the whole type of a value for a nested
/// position (rule 7), and the alias at the boundary (rule 8).
#[test]
fn each_suggested_form_checks() {
    accepts(
        "function f(x: A | null): string {\n\
         if (x === null) { return \"none\"; }\n\
         print(x);\n\
         let s = \"v\" + x;\n\
         s += x;\n\
         const t: string = x;\n\
         switch (x) { case \"a\": return `${x}${s}${t}`; default: return s; }\n\
         }",
    );
    accepts("class Slot { value: A | null = null; }\nconst slots: Slot[] = [];");
    accepts(
        "class Box<T> { constructor(readonly v: T) {} }\n\
         class Slot { value: A | null = null; }\n\
         const b = new Box<Slot>(new Slot());",
    );
    accepts("@Descriptor\nclass D { m?: A = \"a\"; }");
}

/// A `null` in a place that the mapping of rule 10 does not list. A form
/// that checks holds no nullable alias type after the mapping; a form
/// that fails, fails in the checker. The runs are in the LIR test
/// `a_null_in_each_unlisted_place_runs_with_its_value`.
#[test]
fn a_null_in_each_unlisted_place_is_mapped_or_rejected() {
    for source in [
        "function k(x: A | null): boolean { return x === null; }\n\
         function f(): void { const g = (x: A | null): boolean => k(x); g(null); }",
        "function k(x: A | null): boolean { return x === null; }\n\
         function f(): void { const h = (x: A | null = null): boolean => k(x); h(); }",
        "function k(x: A | null): boolean { return x === null; }\n\
         function f(flag: boolean): boolean { return k(flag ? (flag ? null : \"b\") : \"a\"); }",
        "class H { get d(): A | null { return null; } }",
        "class H { constructor(readonly d: A | null = null) {} }\nfunction f(): H { return new H(); }",
        "function k(n: i32): void {\n\
         const walk = (m: i32, x: A | null = null): boolean => m <= 0 ? x === null : walk(m - 1, null);\n\
         walk(n);\n\
         }",
    ] {
        let mut module = accepts(source);
        assert!(!holds_nullable_alias(&mut module), "{source}");
    }
    // `null` in an array literal for an `A[]` context fails in the checker.
    rejects(
        "const xs: A[] = [null];",
        "S100",
        "the array element expects `A`, got `null`",
    );
    accepts("const xs: A[] = [\"a\"];");
    // `super(...)` has no class to call: inheritance is outside the surface.
    let errors = checks(
        "class Base { constructor(readonly d: A | null) {} }\n\
         class C extends Base { constructor() { super(null); } }",
    )
    .expect_err("inheritance");
    assert!(
        errors.iter().all(|error| error.code.as_str() == "S100"),
        "{errors:?}"
    );
}

/// Replaces each reserved discriminant of `A` in `value` by `violation`
/// and counts the replacements.
fn replace_discriminants(
    value: &mut hir::Expr,
    violation: &dyn Fn(&hir::Expr) -> hir::Expr,
    count: &mut usize,
) {
    // The source has no other `-1`: each one is a reserved discriminant.
    if matches!(value.kind, hir::ExprKind::Int(-1)) {
        *value = violation(value);
        *count += 1;
        return;
    }
    for child in value.children_mut() {
        match child {
            hir::HirChildMut::Expr(child) => replace_discriminants(child, violation, count),
            hir::HirChildMut::Stmt(child) => replace_in_statement(child, violation, count),
        }
    }
}

fn replace_in_statement(
    value: &mut hir::Stmt,
    violation: &dyn Fn(&hir::Expr) -> hir::Expr,
    count: &mut usize,
) {
    for child in value.children_mut() {
        match child {
            hir::HirChildMut::Expr(child) => replace_discriminants(child, violation, count),
            hir::HirChildMut::Stmt(child) => replace_in_statement(child, violation, count),
        }
    }
}

fn replace_in_module(
    module: &mut hir::Module,
    violation: &dyn Fn(&hir::Expr) -> hir::Expr,
) -> usize {
    let mut count = 0;
    for class in &mut module.classes {
        for init in class
            .fields
            .iter_mut()
            .filter_map(|field| field.init.as_mut())
        {
            replace_discriminants(init, violation, &mut count);
        }
        for declared in class.ctor.iter_mut().chain(&mut class.methods) {
            for statement in &mut declared.body {
                replace_in_statement(statement, violation, &mut count);
            }
        }
    }
    for global in &mut module.globals {
        replace_discriminants(&mut global.init, violation, &mut count);
    }
    for declared in &mut module.functions {
        for statement in &mut declared.body {
            replace_in_statement(statement, violation, &mut count);
        }
    }
    count
}

/// Rule 10: the total check reports each `null` that reaches an alias
/// place with no reserved discriminant. The violating forms replace each
/// reserved discriminant of the mapped module by a `null` of the type
/// `null`, by `null as A`, and by a `null` literal of the type `A`. The
/// control is the mapped module, which has no hit.
#[test]
fn rule_10_the_total_check_reports_each_null_in_an_alias_place() {
    let source = "class H { v: A | null = null; }\n\
                  let g: A | null = null as A | null;\n\
                  function k(x: A | null): boolean { return x === null; }\n\
                  function r(flag: boolean): A | null { return flag ? \"a\" : null; }\n\
                  function f(): boolean {\n\
                  let x: A | null = null;\n\
                  x = null;\n\
                  return k(null as A | null) && k(null) && k(x) && k(r(false)) && k(g);\n\
                  }";
    let control = accepts(source);
    assert_eq!(
        hir::nullable_alias_flow::null_flows(&control),
        Vec::<crate::diag::Pos>::new()
    );
    let violations: [&dyn Fn(&hir::Expr) -> hir::Expr; 3] = [
        &|value| hir::Expr {
            kind: hir::ExprKind::Null,
            ty: Type::Null,
            ..value.clone()
        },
        &|value| hir::Expr {
            kind: hir::ExprKind::Cast(Box::new(hir::Expr {
                kind: hir::ExprKind::Null,
                ty: Type::Null,
                ..value.clone()
            })),
            ..value.clone()
        },
        &|value| hir::Expr {
            kind: hir::ExprKind::Null,
            ..value.clone()
        },
    ];
    for violation in violations {
        let mut invalid = control.clone();
        let count = replace_in_module(&mut invalid, violation);
        assert_eq!(count, 8, "{source}");
        assert_eq!(
            hir::nullable_alias_flow::null_flows(&invalid).len(),
            count,
            "{source}"
        );
    }
}

/// The loop forms of rule 3, each with a store of a nullable value after a
/// narrowing before the loop. `{T}` is the type.
const LOOP_FORMS: [&str; 7] = [
    "function f(v: {T}): void { let z: {T} | null = v; for (let j = 0; j < 2; j++) { const n = z === null; z = null; } }",
    "function f(v: {T}): void { let z: {T} | null = v; while (z !== null) { take(z); z = null; } }",
    "function f(v: {T}, xs: i32[]): void { let z: {T} | null = v; for (const x of xs) { if (z !== null) { take(z); } z = null; } }",
    "function f(z0: {T}): void { let z: {T} | null = z0; for (let j = 0; j < 2; j++) { const n = z === null; z = null; } }",
    "function f(v: {T}): void { let z: {T} | null = null; z = v; for (let j = 0; j < 2; j++) { const n = z === null; z = null; } }",
    "function f(v: {T}, w: {T}): void { let z: {T} | null = v; for (let j = 0; j < 2; j++) { const n = z === null; z = j > 1 ? null : w; } }",
    "function f(v: {T}, q: {T} | null): void { let z: {T} | null = v; for (let j = 0; j < 2; j++) { const n = z === null; z = q; } }",
];

/// The same loops with a read that needs the narrowing at the loop head.
const NARROWED_LOOP_READS: [&str; 4] = [
    "function f(v: {T}): void { let z: {T} | null = v; for (let j = 0; j < 2; j++) { take(z); z = null; } }",
    "function f(v: {T}, xs: i32[]): void { let z: {T} | null = v; for (const x of xs) { take(z); z = null; } }",
    "function f(v: {T}, w: {T}): void { let z: {T} | null = v; for (let j = 0; j < 2; j++) { take(z); z = j > 1 ? null : w; } }",
    "function f(v: {T}, q: {T} | null): void { let z: {T} | null = v; while (true) { take(z); z = q; } }",
];

/// The line of each diagnostic of `source` with the type `ty`, and
/// whether it states that the read has the type `ty | null`. No entry if
/// it checks. The code of an argument mismatch depends on the kind of
/// `ty`, so the result does not hold it.
fn loop_result(source: &str, ty: &str) -> Vec<(u32, bool)> {
    let source = format!(
        "class C {{}}\nfunction take(x: {ty}): void {{}}\n{}",
        source.replace("{T}", ty)
    );
    checks(&source).map_or_else(
        |errors| {
            errors
                .iter()
                .map(|error| {
                    (
                        error.pos.line,
                        error.message.contains(&format!("got `{ty} | null`")),
                    )
                })
                .collect()
        },
        |_| Vec::new(),
    )
}

/// Rule 3: a loop narrows `A | null` by the rules of `C | null`. Each loop
/// form gives the same result for `C | null`, `string | null`, and
/// `A | null`: each store form checks, and each read that needs the
/// narrowing at the loop head is rejected at the same line.
#[test]
fn rule_3_each_loop_form_agrees_with_a_class_and_a_string() {
    for form in LOOP_FORMS {
        for ty in ["C", "string", "A"] {
            assert_eq!(loop_result(form, ty), Vec::new(), "{ty}: {form}");
        }
    }
    for form in NARROWED_LOOP_READS {
        let class = loop_result(form, "C");
        assert!(
            !class.is_empty() && class.iter().all(|(_, nullable)| *nullable),
            "{form}: {class:?}"
        );
        assert_eq!(loop_result(form, "string"), class, "{form}");
        assert_eq!(loop_result(form, "A"), class, "{form}");
    }
}

/// Rule 7: the accumulator of `reduce` and `reduceRight` is a parameter
/// and a result of the callback, so `A | null` is legal there with a type
/// argument that is explicit or inferred, on an array and on a
/// `FixedArray`. Each other built-in generic call with an `A | null` type
/// argument, explicit or inferred, stays rejected.
#[test]
fn rule_7_the_reduce_accumulator_admits_the_nullable_form() {
    for receiver in ["A[]", "FixedArray<A, 2>"] {
        for method in ["reduce", "reduceRight"] {
            accepts(&format!(
                "function f(xs: {receiver}): A | null {{ return xs.{method}((acc: A | null, d: A): A | null => acc ?? d, null); }}"
            ));
            accepts(&format!(
                "function f(xs: {receiver}): A | null {{ return xs.{method}<A | null>((acc, d) => acc ?? d, null); }}"
            ));
            // A nested position in the accumulator stays rejected.
            rejects(
                &format!(
                    "function f(xs: {receiver}): void {{ const r = xs.{method}<(A | null)[]>((acc, d) => acc, []); }}"
                ),
                "S011",
                "not as an array element",
            );
        }
    }
    for (body, code, message) in [
        (
            "const r = xs.map<A | null>((d) => d);",
            "S011",
            "not as a type argument",
        ),
        (
            "const r = xs.map((d: A): A | null => d);",
            "S011",
            "not as an array element",
        ),
        (
            "const r = Array.from<A | null>(xs);",
            "S011",
            "not as an array element",
        ),
        (
            "const r = Array.from([n]);",
            "S011",
            "not as an array element",
        ),
        (
            "const r = new Map<i32, A | null>();",
            "S011",
            "not as a `Map` value",
        ),
        (
            "const r = new Map<A | null, i32>();",
            "S014",
            "not a permitted Map/Set key kind",
        ),
        (
            "const r = new Set<A | null>();",
            "S014",
            "not a permitted Map/Set key kind",
        ),
        (
            "const r = new Set([n]);",
            "S014",
            "not a permitted Map/Set key kind",
        ),
        (
            "const r = xs.flatMap<A | null>((d) => [d]);",
            "S011",
            "not as a type argument",
        ),
        (
            "const r = xs.flatMap((d: A): (A | null)[] => [d]);",
            "S011",
            "not as an array element",
        ),
        (
            "const r = xs.filter<A | null>((d) => true);",
            "S100",
            "`filter` takes no type arguments",
        ),
    ] {
        rejects(
            &format!("function f(xs: A[], n: A | null): void {{ {body} }}"),
            code,
            message,
        );
    }
    for body in [
        "const r = await Promise.resolve<A | null>(null);",
        "const r = await Promise.resolve(n);",
    ] {
        rejects(
            &format!("async function f(n: A | null): Promise<void> {{ {body} }}"),
            "S011",
            "not as the result of an async function",
        );
    }
}

/// Rule 7: the report keys a nested position by its declaration. Two
/// declarations on one line give two diagnostics, the annotation and the
/// initializer of one declaration give one, and a `for…of` over a
/// rejected field gives none: it reads the field.
#[test]
fn rule_7_one_diagnostic_for_each_declaration() {
    let errors =
        checks("function f(): void { let a: (A | null)[] = []; let b: (A | null)[] = []; }")
            .expect_err("two declarations");
    assert_eq!(
        errors.iter().map(|error| error.pos.col).collect::<Vec<_>>(),
        vec![26, 52],
        "{errors:?}"
    );
    let errors = checks(
        "class P { ds: (A | null)[] = []; }\n\
         function f(p: P): void { for (const d of p.ds) { const n = d === null; } }",
    )
    .expect_err("for-of over a rejected field");
    assert_eq!(
        errors
            .iter()
            .map(|error| error.pos.line)
            .collect::<Vec<_>>(),
        vec![4],
        "{errors:?}"
    );
}

/// §428: clause facts use the null-test store.
#[test]
fn nullable_switch_clause_facts_and_flow() {
    for body in [
        "case null: return; case \"a\": g(x); break; default: g(x);",
        "case \"a\": g(x); break; case null: return; default: g(x);",
    ] {
        accepts(&format!("function g(a: A): void {{}} function f(x: A | null): void {{ switch(x) {{ {body} }} }}"));
    }
    for body in [
        "case \"a\": break; default: g(x);",
        "case null: case \"a\": g(x); break; default: break;",
        "case null: default: g(x); break;",
        "case null: break; default: x = null; g(x);",
    ] {
        assert!(checks(&format!("function g(a: A): void {{}} function f(x: A | null): void {{ switch(x) {{ {body} }} }}")).is_err(), "{body}");
    }
    assert!(checks("function g(a: A): void {} function f(x: A | null): void { switch(x) { case null: return; default: break; } g(x); }").is_err());
    accepts("function f(x: A | null): string { switch(x) { case null: return \"n\"; case \"a\": return x; case \"b\": return x; } }");
    assert!(checks("function f(x: A | null): string { switch(x) { case \"a\": return x; case \"b\": return x; } }").is_err());
    for null_case in ["", "case null: return;"] {
        rejects(&format!("function f(x: A | null): void {{ switch(x) {{ {null_case} case \"a\": return; }} }}"), "S100", "missing case labels: \"b\"");
    }
    let field = "class H { value: A | null = null; } function g(a: A): void {} function write(h: H): void { h.value = null; }";
    accepts(&format!("{field} function f(h: H): void {{ switch(h.value) {{ case \"a\": g(h.value); break; default: break; }} }}"));
    assert!(checks(&format!("{field} function f(h: H): void {{ switch(h.value) {{ case \"a\": write(h); g(h.value); break; default: break; }} }}")).is_err());
}

/// §428 rule 9: construct a violating HIR and check the internal diagnostic.
#[test]
fn nullable_switch_exit_form_control() {
    let mut module = accepts(
        "function f(x: A | null): void { switch(x) { case \"a\": break; case \"b\": break; } }",
    );
    assert!(hir::nullable_alias_flow::switch_exits(&module).is_empty());
    let hir::Stmt::Switch { disc, cases, .. } = &mut module.functions[0].body[0] else {
        panic!("switch")
    };
    disc.ty = Type::nullable(Type::StringAlias(crate::types::StringAliasId(0)));
    cases.retain(|case| case.test.is_some());
    let errors = super::nullable_alias::represent(&mut module);
    assert!(
        errors.iter().any(|error| error
            .message
            .contains("internal error: a nullable alias switch has no null exit")),
        "{errors:?}"
    );
}

/// §428 rule 8: the alias corpus module erases the nullable alias type.
#[test]
fn nullable_switch_hir_representation() {
    for source in [include_str!(
        "../../../corpus/accept/a570-switch-nullable-alias.ts"
    )] {
        let mut module = check_program(&[SourceFile::entry("switch.ts", source)]).expect("checks");
        assert!(!holds_nullable_alias(&mut module));
        module.functions[0].ret = Type::nullable(Type::StringAlias(crate::types::StringAliasId(0)));
        assert!(holds_nullable_alias(&mut module));
    }
}

#[test]
fn nullable_switch_local_assignment() {
    for (label, accepted) in [("case null: r = \"N\"; break;", true), ("", false)] {
        let source = format!(
            r#"type A = "x" | "y"; function f(a: A | null): string {{ let r: string; switch(a) {{ case "x": r = "X"; break; {label} case "y": r = "Y"; break; }} return r; }}"#
        );
        assert_eq!(
            check_program(&[SourceFile::new("assignment.ts", source)]).is_ok(),
            accepted
        );
    }
}

#[test]
fn generic_nullable_switch_null_label_names_parameter() {
    let source = r#"function f<T>(v: T | null): void { switch(v) { case null: break; default: break; } } export function main(): void { f<string>(null); }"#;
    let errors =
        check_program(&[SourceFile::entry("generic.ts", source)]).expect_err("opaque label");
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("type parameter in `T | null`")),
        "{errors:?}"
    );
}

#[test]
fn rejected_nullable_discriminant_has_one_diagnostic() {
    let source = r#"class C {} function f(v: C | null): void { switch(v) { case null: break; } }"#;
    let errors = check_program(&[SourceFile::new("class.ts", source)]).expect_err("class switch");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.contains("switch discriminants"));
}

/// §429 rule 3: reject a nullable alias zero before type erasure.
#[test]
fn nullable_alias_zero_form_control() {
    for absence in [
        crate::types::Absence::Null,
        crate::types::Absence::Undefined,
    ] {
        let mut module = accepts("function f(): void {} ");
        let pos = module.functions[0].pos.clone();
        module.functions[0].body.push(hir::Stmt::Return {
            value: Some(hir::Expr {
                pending_work: None,
                kind: hir::ExprKind::Zero,
                ty: Type::Nullable(
                    Box::new(Type::StringAlias(crate::types::StringAliasId(0))),
                    absence,
                ),
                pos: pos.clone(),
            }),
            pos: pos.clone(),
        });
        let errors = super::nullable_alias::represent(&mut module);
        assert!(
            errors.iter().any(|error| error
                .message
                .contains("internal error: a nullable string-literal alias has a Zero expression")),
            "{errors:?}"
        );
    }
}

/// §431 rule 3: an unsupported value kind must retain the total-check hit.
#[test]
fn assignment_null_unsupported_kind_keeps_total_check() {
    let mut module = accepts("let v: A | null = null;");
    let violation = |value: &hir::Expr| hir::Expr {
        kind: hir::ExprKind::Unary {
            op: hir::UnOp::Not,
            operand: Box::new(hir::Expr {
                kind: hir::ExprKind::Null,
                ty: Type::Null,
                ..value.clone()
            }),
        },
        ty: Type::Null,
        ..value.clone()
    };
    assert!(replace_in_module(&mut module, &violation) > 0);
    let _ = hir::nullable_alias::represent(&mut module);
    assert!(!hir::nullable_alias_flow::null_flows(&module).is_empty());
}

/// §431 rule 2: the mapping emits each alias's null discriminant.
#[test]
fn assignment_null_value_has_its_reader_discriminant() {
    fn expression(value: &hir::Expr, module: &hir::Module, count: &mut usize) {
        if let (hir::ExprKind::Int(actual), Type::StringAlias(id)) = (&value.kind, &value.ty) {
            assert_eq!(*actual, module.string_aliases[id.0].absence_discriminant());
            *count += 1;
        }
        for child in value.children() {
            if let hir::HirChild::Expr(child) = child {
                expression(child, module, count);
            }
        }
    }
    let module = accepts("function f(): void { let p: A | null = null; let q: W | null = null; q = p = null; p = q = null; }");
    let mut count = 0;
    for function in &module.functions {
        for statement in &function.body {
            for child in statement.children() {
                if let hir::HirChild::Expr(child) = child {
                    expression(child, &module, &mut count);
                }
            }
        }
    }
    assert!(count >= 6);
}

/// §431 rule 4: an alias value cannot initialize a class reader.
#[test]
fn alias_value_to_class_is_a_total_check_hit() {
    let mut module = accepts("class C {} let p: A | null = null; let c: C | null = null;");
    let alias = module
        .globals
        .iter()
        .find(|g| matches!(g.ty, Type::StringAlias(_)))
        .expect("alias")
        .init
        .clone();
    let class = module
        .globals
        .iter_mut()
        .find(|g| matches!(g.ty, Type::Nullable(_, _)))
        .expect("class");
    class.init = alias;
    let errors = super::nullable_alias::represent(&mut module);
    assert!(errors
        .iter()
        .any(|error| error.message.contains("internal error")));
}

/// §431 rule 2: a chain supplies the null of each alias.
#[test]
fn assignment_null_chain_accepts_another_alias() {
    accepts("function f(c: boolean): void { let p: A | null = c ? \"a\" : null; let q: B | null = c ? \"b\" : null; q = p = null; p = q = null; }");
}

/// §432 rule 1: JSON rejects nested nullable aliases from expression types.
#[test]
fn json_expression_types_reject_nested_nullable_aliases() {
    accepts("type Bad = (A | null)[];");
    for body in [
        "for (const a of JSON.parse<(A | null)[]>('[]')) {}",
        "JSON.parse<(A | null)[]>('[]')[0];",
        "JSON.parse<(A | null)[]>('[]').length;",
        "JSON.parse<(A | null)[]>('[]');",
        "JSON.parse<FixedArray<A | null, 2>>('[]');",
        "JSON.parse<(A | null)[] | null>('[]');",
    ] {
        rejects(
            &format!("function f(): void {{ {body} }}"),
            "S014",
            "cannot deserialize",
        );
    }
    rejects(
        "function f(p: A | null, nn: A | null): void { const q = [p, nn]; print(JSON.stringify(q)); }",
        "S014",
        "cannot serialize",
    );
    rejects(
        "function f(): void { const q = JSON.parse<(A | null)[]>('[]'); }",
        "S014",
        "cannot deserialize",
    );
}
