use super::*;

fn helpers(module: &hir::Module, direction: &str) -> usize {
    module
        .functions
        .iter()
        .filter(|f| f.name.starts_with(&format!("[[json.{direction}#")))
        .count()
}

fn chain(calls: usize, parse: bool) -> hir::Module {
    let mut source = String::new();
    for i in 0..10 {
        let child = if i < 9 {
            format!("child: C{} = new C{}();", i + 1, i + 1)
        } else {
            String::new()
        };
        source.push_str(&format!("class C{i} {{ n: f64 = 0; {child} }}\n"));
    }
    for i in 0..calls {
        source.push_str(&if parse {
            format!("function run{i}(): C0 {{ return JSON.parse<C0>(\"{{}}\"); }}\n")
        } else {
            format!("function run{i}(x: C0): string {{ return JSON.stringify(x); }}\n")
        });
    }
    check_one(&source).unwrap()
}

#[test]
fn json_chain_one_and_one_hundred_calls() {
    for (parse, direction, expected) in [(true, "parse", 23), (false, "stringify", 12)] {
        let one = helpers(&chain(1, parse), direction);
        assert_eq!(one, expected);
        assert_eq!(helpers(&chain(100, parse), direction), one);
    }
}

#[test]
fn json_alias_spelling_has_its_own_root() {
    let module = check_one("class P { n: f64 = 0; } type Q = P; function p(): P { return JSON.parse<P>(\"{}\"); } function q(): Q { return JSON.parse<Q>(\"{}\"); }").unwrap();
    let roots: Vec<_> = module
        .functions
        .iter()
        .filter(|f| f.name.starts_with("[[json.parse#") && f.name.ends_with(".root]]"))
        .collect();
    assert_eq!(roots.len(), 2);
    for spelling in ["P", "Q"] {
        assert!(roots
            .iter()
            .any(|f| format!("{:?}", f.body).contains(&format!("Str(\"{spelling}\")"))));
    }
}

#[test]
fn json_two_functions_call_the_same_symbol() {
    let module = chain(2, true);
    let bodies: Vec<_> = module
        .functions
        .iter()
        .filter(|f| f.name == "run0" || f.name == "run1")
        .map(|f| format!("{:?}", f.body))
        .collect();
    let root = module
        .functions
        .iter()
        .find(|f| f.name.starts_with("[[json.parse#") && f.name.ends_with(".root]]"))
        .unwrap();
    assert_eq!(bodies.len(), 2);
    for body in bodies {
        assert!(body.contains(&root.name));
    }
}

#[test]
fn json_opaque_snapshot_restores_shared_helpers() {
    let module = check_one("class P { n: f64 = 0; } function f<T>(x: T): string { const p = JSON.parse<P>(\"{}\"); return JSON.stringify(p); } export function main(): void { print(f<i32>(1)); }").unwrap();
    assert_eq!(helpers(&module, "parse"), 5);
    assert_eq!(helpers(&module, "stringify"), 3);
}

#[test]
fn json_undefined_calls_report_each_source_position() {
    {
        let errors = check_one(
            r#"class P { n: i32 = 1; }
function find(b: boolean): P | undefined { if (b) { return new P(); } return undefined; }
export function main(): void {
  const m = new Map<string, P>();
  print(JSON.stringify(find(true)));
  print(JSON.stringify(m.get("a")));
}
"#,
        )
        .unwrap_err();
        assert_eq!(
            errors
                .iter()
                .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
                .collect::<Vec<_>>(),
            vec![("S012", 5, 9), ("S012", 6, 9)]
        );
    }
    {
        let errors = check_one(
            r#"class P { n: i32 = 1; }
function find(b: boolean): P | undefined { if (b) { return new P(); } return undefined; }
export function main(): void {
  const a: P[] = [];
  print(JSON.stringify(a.pop()));
  print(JSON.stringify(a.find((p: P): boolean => p.n === 1)));
}
"#,
        )
        .unwrap_err();
        assert_eq!(
            errors
                .iter()
                .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
                .collect::<Vec<_>>(),
            vec![("S012", 5, 9), ("S012", 6, 9)]
        );
    }
    {
        let errors = check_one(
            r#"class P { n: i32 = 1; }
function find(b: boolean): P | undefined { if (b) { return new P(); } return undefined; }
export function main(): void {
  const g = find(true);
  const h = find(true);
  print(JSON.stringify(g));
  print(JSON.stringify(h));
}
"#,
        )
        .unwrap_err();
        assert_eq!(
            errors
                .iter()
                .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
                .collect::<Vec<_>>(),
            vec![("S012", 6, 9), ("S012", 7, 9)]
        );
    }
    {
        let errors = check_one(
            r#"class P { n: i32 = 1; }
function find(b: boolean): P | undefined { if (b) { return new P(); } return undefined; }
export function main(): void {
  const g = find(true);
  print(JSON.stringify([g]));
}
"#,
        )
        .unwrap_err();
        assert_eq!(
            errors
                .iter()
                .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
                .collect::<Vec<_>>(),
            vec![("S012", 5, 9), ("S012", 5, 24)]
        );
    }
    {
        let errors = check_one(
            r#"class P { n: i32 = 1; }
function find(b: boolean): P | undefined { if (b) { return new P(); } return undefined; }
function j<T>(x: T): string { return JSON.stringify(x); }
export function main(): void { print(j(find(true))); }
"#,
        )
        .unwrap_err();
        assert_eq!(
            errors
                .iter()
                .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
                .collect::<Vec<_>>(),
            vec![("S012", 3, 38), ("S012", 3, 15)]
        );
    }
}

#[test]
fn json_parse_optional_slots_accept() {
    for source in [
        "class P { n: i32 = 1; } function load<T>(s: string): T | undefined { return JSON.parse(s); } export function main(): void { const p = load<P>(\"{\\\"n\\\":7}\"); if (p !== undefined) { print(`${p.n}`); } }",
        "class P { n: i32 = 1; } function load(s: string): P | undefined { try { return JSON.parse(s); } catch (e) { return undefined; } } export function main(): void { const p = load(\"{\\\"n\\\":7}\"); if (p !== undefined) { print(`${p.n}`); } }",
        "class P { n: i32 = 1; } function show(p?: P): void { if (p !== undefined) { print(`${p.n}`); } } export function main(): void { show(JSON.parse(\"{\\\"n\\\":7}\")); }",
        "class P { n: i32 = 1; } function show(p?: P): void { p = JSON.parse(\"{\\\"n\\\":7}\"); if (p !== undefined) { print(`${p.n}`); } } export function main(): void { show(); }",
    ] { check_one(source).unwrap(); }
}

#[test]
fn json_error_rejection_precedes_helper_spelling() {
    let errors = check_one(
        "export function main(): void { const errs: Error[] = []; JSON.stringify(errs.pop()); }",
    )
    .unwrap_err();
    assert_eq!(
        errors
            .iter()
            .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
            .collect::<Vec<_>>(),
        vec![("S014", 1, 63)]
    );
}

#[test]
fn json_rejected_key_reports_each_function() {
    let errors = check_one("class P { n: i32 = 1; }\nfunction a(p?: P): void { JSON.stringify(p); }\nfunction b(p?: P): void { JSON.stringify(p); }").unwrap_err();
    assert_eq!(
        errors
            .iter()
            .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
            .collect::<Vec<_>>(),
        vec![("S012", 2, 27), ("S012", 3, 27)]
    );
}

#[test]
fn empty_filename_diagnostic_has_no_json_note() {
    let diagnostic = Diagnostic::new(crate::diag::RuleCode::S100, "empty", Pos::new("", 0, 0));
    let rendered = crate::diag_render::render_diagnostics(&[], &[diagnostic]);
    assert!(!rendered.contains("helper that the compiler made"));
}

#[test]
fn json_whole_module_diagnostics_preserve_gates() {
    {
        let result = check_one(
            r###"class P { n: i32 = 1; }
function find(b: boolean): P | undefined { if (b) { return new P(); } return undefined; }
function g<T>(x: T): string { return JSON.stringify(find(true)); }
export function main(): void { print("ok"); }
"###,
        );
        result.unwrap();
    }
    {
        let result = check_one(
            r###"class P { n: i32 = 1; }
export function find(b: boolean): P | undefined { if (b) { return new P(); } return undefined; }
export function main(): void { print(JSON.stringify(find(true))); }
"###,
        );
        assert_eq!(
            result
                .unwrap_err()
                .iter()
                .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
                .collect::<Vec<_>>(),
            vec![("S012", 2, 17)]
        );
    }
    {
        let result = check_one(
            r###"class P { n: i32 = 1; }
function find(b: boolean): P | undefined { if (b) { return new P(); } return undefined; }
export function main(): void {
  print(JSON.stringify(find(true)));
  const x: i32 = "s";
}
"###,
        );
        assert_eq!(
            result
                .unwrap_err()
                .iter()
                .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
                .collect::<Vec<_>>(),
            vec![("S100", 5, 18)]
        );
    }
    {
        let result = check_one(
            r###"class P { n: i32 = 1; }
function find(b: boolean): P | undefined { if (b) { return new P(); } return undefined; }
class Q { o?: i32; }
export function main(): void { const a = [find(true)]; print("x"); }
"###,
        );
        assert_eq!(
            result
                .unwrap_err()
                .iter()
                .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
                .collect::<Vec<_>>(),
            vec![("S012", 3, 11)]
        );
    }
    {
        let result = check_one(
            r###"function a(s: string): void { JSON.parse<FixedArray<f64, 200000000>>(s); }
function b(s: string): void { JSON.parse<FixedArray<f64, 200000000>>(s); }
"###,
        );
        assert_eq!(
            result
                .unwrap_err()
                .iter()
                .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
                .collect::<Vec<_>>(),
            vec![("S100", 1, 31), ("S100", 2, 31)]
        );
    }
    {
        let result = check_one(
            r###"class P { n: i32 = 1; }
class G<T> { m: Map<string, P> = new Map<string, P>(); show(): string { return JSON.stringify(this.m.get("a")); } }
export function main(): void { print("ok"); }
"###,
        );
        result.unwrap();
    }
    {
        let result = check_one(
            r###"class Q { o?: i32; }
function f(): Q | undefined { return; }
export function main(): void { print("ok"); }
"###,
        );
        assert_eq!(
            result
                .unwrap_err()
                .iter()
                .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
                .collect::<Vec<_>>(),
            vec![("S012", 1, 11), ("S012", 2, 31)]
        );
    }
}

#[test]
fn unused_imported_generic_json_method_is_accepted() {
    check_program(&[
        SourceFile::entry("main.ts", r###"import { G, other } from "./lib";
export function main(): void { print(`${other()}`); }
"###),
        SourceFile::new("lib.ts", r###"class P { n: i32 = 1; }
export class G<T> { m: Map<string, P> = new Map<string, P>(); show(): string { return JSON.stringify(this.m.get("a")); } }
export function other(): i32 { return 1; }
"###),
    ]).unwrap();
}

#[test]
fn alternating_json_keys_report_in_call_order() {
    let errors = check_one(
        r###"class P { n: i32 = 1; }
class Q { n: i32 = 1; }
function f(p?: P, q?: Q): void {
  JSON.stringify(p);
  JSON.stringify(q);
  JSON.stringify(p);
}
"###,
    )
    .unwrap_err();
    assert!(errors.iter().all(|d| d.note.is_none()));
    assert_eq!(
        errors
            .iter()
            .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
            .collect::<Vec<_>>(),
        vec![("S012", 4, 3), ("S012", 5, 3), ("S012", 6, 3)]
    );
}

#[test]
fn json_class_errors_follow_declaration_walk_order() {
    let errors = check_one(
        r#"class P { n: i32 = 1; }
class Store {
  items: Map<string, P> = new Map<string, P>();
  dump(k: string): string {
    const pair = [this.items.get(k)];
    return JSON.stringify(pair);
  }
}
export function main(): void { print(new Store().dump("a")); }
"#,
    )
    .unwrap_err();
    assert_eq!(
        errors
            .iter()
            .map(|d| (d.code.as_str(), d.pos.line, d.pos.col))
            .collect::<Vec<_>>(),
        vec![
            ("S012", 5, 11),
            ("S012", 5, 18),
            ("S012", 6, 27),
            ("S012", 6, 12)
        ]
    );
}

#[test]
fn json_nullable_value_helpers_are_shared() {
    for (parse, direction) in [(false, "stringify"), (true, "parse")] {
        let make = |calls| {
            let mut source = String::from(
                "@ValueType class V { x: f32 = 2; y: i32 = 3; } class D { v: V | null = null; }",
            );
            for i in 0..calls {
                source.push_str(&if parse {
                    format!("function f{i}(s: string): D {{ return JSON.parse<D>(s); }}")
                } else {
                    format!("function f{i}(d: D): string {{ return JSON.stringify(d); }}")
                });
            }
            check_one(&source).unwrap()
        };
        let one = helpers(&make(1), direction);
        println!("{direction}: {one}, {}", helpers(&make(20), direction));
        assert!(one > 0);
        assert_eq!(one, helpers(&make(20), direction));
    }
    for source in [
        include_str!("../../../corpus/accept/a568-json-nullable-value-class-stringify.ts"),
        include_str!("../../../corpus/accept/a569-json-nullable-value-class-parse.ts"),
    ] {
        check_one(source).unwrap();
    }
}

#[test]
fn json_nullable_boundary_value_stays_rejected() {
    let errors = check_program(&[
        SourceFile::ambient("mirror.d.ts", "declare class B { x: f32; }"),
        SourceFile::entry("main.ts", "class D { v: B | null = null; } function f(d: D): string { return JSON.stringify(d); }"),
    ]).unwrap_err();
    assert!(
        errors.iter().any(|d| d.code.as_str() == "S014"),
        "{errors:?}"
    );
}
