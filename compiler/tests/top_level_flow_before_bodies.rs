//! compiler.md §418 rules 1 to 7: declaration facts precede function bodies.
//! Cost: 71 single-module programs, four module programs, and two type programs; no native build.
use subscript_compiler::{check_program, SourceFile, Type};
const PRELUDE: &str = r#"class A { x: i32 = 1; }
function mk(): A | null { return new A(); }
function note(): void {}
"#;
// Each row stores the measured tsc 5.9.2 result. Each row has a control.
const ROWS: &[(&str, &str, Option<&str>, Option<&str>)] = &[
    (
        "ordinary-generic",
        r#"class G<T> { n = 1; v: T; constructor(v: T) { this.v = v; } } const g = new G<i32>(5); const v = g.v; export function main(): void { print(`${v}`); }"#,
        None,
        None,
    ),
    (
        "later-layout",
        r#"class Hud { w = layout.width; } class Layout { margin = 4; width = 320; } const layout = new Layout(); export function main(): void { print(`${new Hud().w}`); }"#,
        None,
        None,
    ),
    (
        "nested-layout",
        r#"class Hud { layout = new Layout(); w = this.layout.width; } class Layout { margin = 4; width = 320; } export function main(): void { print(`${new Hud().w}`); }"#,
        None,
        None,
    ),
    (
        "layout-default",
        r#"function grow(by = layout.width): i32 { return by; } class Layout { margin = 4; width = 320; } const layout = new Layout(); export function main(): void { print(`${grow()}`); }"#,
        None,
        None,
    ),
    (
        "generic-lambda",
        r#"class G<T> { n = 1; v: T; constructor(v: T) { this.v = v; } } const f = (): i32 => { const g = new G<i32>(5); return g.v; }; export function main(): void { print(`${f()}`); }"#,
        None,
        None,
    ),
    (
        "unneeded-cycle",
        r#"class A2 { first = other(this2); second: i32 = 2; } const this2 = 3; function other(n: i32, m = new A2().second): i32 { return n + m; } export function main(): void { print(`${new A2().first}`); }"#,
        None,
        None,
    ),
    (
        "ordinary-generic-control",
        r#"class G<T> { n = 1; v: T; constructor(v: T) { this.v = v; } } const g = new G<i32>(5); const v: string = g.v; export function main(): void { print(`${v}`); }"#,
        Some("TS2322"),
        Some("S100"),
    ),
    (
        "descriptor-owner",
        r#"@Descriptor class Opts { owner?: Engine | null = null; size!: i32; } class Body { size: i32; constructor(o: Opts) { this.size = o.size; } } class Engine { body = new Body({ size: 4 }); } export function main(): void { print(`${new Engine().body.size}`); }"#,
        None,
        None,
    ),
    (
        "descriptor-owner-control",
        r#"@Descriptor class Opts { owner?: Engine | null = null; size!: i32; } class Body { size: i32; constructor(o: Opts) { this.size = o.size; } } class Engine { body = new Body({ size: "bad" }); } export function main(): void { print(`${new Engine().body.size}`); }"#,
        Some("TS2322"),
        Some("S100"),
    ),
    (
        "descriptor-callback",
        r#"@Descriptor class Opts { onHit!: (e: Engine) => void; } class Body { constructor(o: Opts) {} } class Engine { body = new Body({ onHit: (e: Engine): void => {} }); } export function main(): void {}"#,
        None,
        None,
    ),
    (
        "descriptor-callback-control",
        r#"@Descriptor class Opts { onHit!: (e: Engine) => void; } class Body { constructor(o: Opts) {} } class Engine { body = new Body({ onHit: (e: i32): void => {} }); } export function main(): void {}"#,
        Some("TS2322"),
        Some("S100"),
    ),
    (
        "method-defaults",
        r#"class Cfg { name: string = 'x'; reset(t = DEF): i32 { return t.length; } load(t = DEF): i32 { return t.length; } } const DEF = JSON.stringify(new Cfg()); export function main(): void { print(`${new Cfg().reset()} ${DEF}`); }"#,
        None,
        None,
    ),
    (
        "method-defaults-control",
        r#"class Cfg { name: string = 'x'; reset(t = DEF): i32 { return t.length; } load(t = DEF): i32 { return t.length; } } const DEF = JSON.stringify(new Cfg()); export function main(): void { print(`${new Cfg().reset(1)} ${DEF}`); }"#,
        Some("TS2345"),
        Some("S100"),
    ),
    (
        "instance-arguments",
        r#"class Id<T> { v: i32; constructor(v: i32) { this.v = v; } } class Engine { key = JSON.stringify(new Id<Engine>(1)); } export function main(): void { print(new Engine().key); }"#,
        None,
        None,
    ),
    (
        "instance-arguments-control",
        r#"class Id<T> { v: i32; constructor(v: i32) { this.v = v; } } class Engine { key = JSON.stringify(new Id<Engine>("bad")); } export function main(): void { print(new Engine().key); }"#,
        Some("TS2345"),
        Some("S100"),
    ),
    (
        "pool-demand",
        r#"class Pool<T> { cap: i32 = 4; grow(by = pool.cap): i32 { return this.cap + by; } } const pool = new Pool<i32>(); export function main(): void { print(`${pool.grow()}`); }"#,
        None,
        None,
    ),
    (
        "pool-demand-control",
        r#"class Pool<T> { cap: i32 = 4; grow(by = pool.cap): i32 { return this.cap + by; } } const pool = new Pool<i32>(); export function main(): void { pool.grow("bad"); }"#,
        Some("TS2345"),
        Some("S100"),
    ),
    (
        "nested-demand",
        r#"class Editor { history = new History<string>("start"); } class History<T> { first: T; saved = JSON.stringify(new Meta()); constructor(first: T) { this.first = first; } } class Meta { version = 1; } export function main(): void { print(new Editor().history.saved); }"#,
        None,
        None,
    ),
    (
        "nested-demand-control",
        r#"class Editor { history = new History<string>(1); } class History<T> { first: T; saved = JSON.stringify(new Meta()); constructor(first: T) { this.first = first; } } class Meta { version = 1; } export function main(): void { print(new Editor().history.saved); }"#,
        Some("TS2345"),
        Some("S100"),
    ),
    (
        "field-reader-demand",
        r#"class A2 { x = 1; s = JSON.stringify(new B()); } class B { t = 2; } export function main(): void { print(new A2().s); }"#,
        None,
        None,
    ),
    (
        "field-reader-demand-control",
        r#"class A2 { x = 1; s = JSON.stringify(new B()); } class B { t = (): void => {}; } export function main(): void { print(new A2().s); }"#,
        None,
        Some("S014"),
    ),
    (
        "default-reader-demand",
        r#"class B { t = 2; } function f(s = JSON.stringify(new B())): string { return s; } export function main(): void { print(f()); }"#,
        None,
        None,
    ),
    (
        "default-reader-demand-control",
        r#"class B { t = (): void => {}; } function f(s = JSON.stringify(new B())): string { return s; } export function main(): void { print(f()); }"#,
        None,
        Some("S014"),
    ),
    (
        "generic-json",
        r#"class G<T> { v: T; n = 7; constructor(v: T) { this.v = v; } } print(JSON.stringify(new G<i32>(1)));"#,
        None,
        None,
    ),
    (
        "generic-json-control",
        r#"class G<T> { v: T; n = (): void => {}; constructor(v: T) { this.v = v; } } print(JSON.stringify(new G<i32>(1)));"#,
        None,
        Some("S014"),
    ),
    (
        "generic-generator-json",
        r#"class G<T> { v: T; n = 7; constructor(v: T) { this.v = v; } } function* rows() { yield JSON.stringify(new G<i32>(1)); } export function main(): void { for (const r of rows()) { print(r); } }"#,
        None,
        None,
    ),
    (
        "generic-generator-json-control",
        r#"class G<T> { v: T; n = (): void => {}; constructor(v: T) { this.v = v; } } function* rows() { yield JSON.stringify(new G<i32>(1)); } export function main(): void { for (const r of rows()) { print(r); } }"#,
        None,
        Some("S014"),
    ),
    (
        "generic-lambda-json",
        r#"class Page<T> { items: T[]; total = 0; constructor(items: T[]) { this.items = items; } } const save = (): string => { const page = new Page<string>(["a"]); return JSON.stringify(page); }; export function main(): void { print(save()); }"#,
        None,
        None,
    ),
    (
        "generic-lambda-json-control",
        r#"class Page<T> { items: T[]; total = (): void => {}; constructor(items: T[]) { this.items = items; } } const save = (): string => { const page = new Page<string>(["a"]); return JSON.stringify(page); }; export function main(): void { print(save()); }"#,
        None,
        Some("S014"),
    ),
    (
        "generator-context",
        r#"for (const v of g()) { print(`${v}`); } function* g() { let o: object | null = null; yield 1; }"#,
        None,
        Some("S011"),
    ),
    (
        "generator-context-control",
        r#"for (const v of g()) { print(`${v}`); } function* g(): Generator<i32> { let o: object | null = null; yield 1; }"#,
        None,
        Some("S011"),
    ),
    (
        "loop-top-level",
        r#"class Node2 { v: i32 = 1; next: Node2 | null = null; } { let cur: Node2 | null = new Node2(); while (cur !== null) { for (const v of values(cur)) { print(`${v}`); } cur = cur.next; } } function* values(n: Node2) { yield n.v; } "#,
        None,
        None,
    ),
    (
        "json-statement",
        r#"class C { v = 3; w = "a"; } const c = new C(); print(JSON.stringify(c));"#,
        None,
        None,
    ),
    (
        "json-global",
        r#"class C { v = 3; w = "a"; } const s: string = JSON.stringify(new C());"#,
        None,
        None,
    ),
    (
        "json-static",
        r#"class C { v = 3; } class S { static s: string = JSON.stringify(new C()); }"#,
        None,
        None,
    ),
    (
        "json-generator",
        r#"class C { v = 3; } function* rows(cs: C[]): Generator<string> { for (const c of cs) { yield JSON.stringify(c); } }"#,
        None,
        None,
    ),
    (
        "field-demand",
        r#"class K { q = p; } let gt: A | null = mk(); gt = new A(); const p = gt; const z = p.x;"#,
        None,
        Some("S011"),
    ),
    (
        "annotated-generator",
        r#"function* gen(): Generator<i32> { yield p.x; } let gt: A | null = mk(); gt = new A(); const p = gt;"#,
        None,
        None,
    ),
    (
        "unannotated-generator",
        r#"function* gen() { yield p.x; } let gt: A | null = mk(); gt = new A(); const p = gt;"#,
        None,
        Some("S011"),
    ),
    (
        "annotated-generator-control",
        r#"function* gen(): Generator<i32> { yield p.x; } let gt: A | null = mk(); const p = gt;"#,
        Some("TS18047"),
        Some("S011"),
    ),
    (
        "forward-one-error",
        r#"const f = (): i32 => later; const later = missing;"#,
        Some("TS2304"),
        Some("S016"),
    ),
    (
        "loop-generator",
        r#"class Node2 { v: i32 = 1; next: Node2 | null = null; } function* walk(root: Node2) { let cur: Node2 | null = root; while (cur !== null) { for (const v of values(cur)) { yield v; } cur = cur.next; } } function* values(n: Node2) { yield n.v; }"#,
        None,
        None,
    ),
    (
        "loop-generator-control",
        r#"while (true) { gen(); break; } function* gen() { gen(); yield 1; }"#,
        None,
        Some("S100"),
    ),
    (
        "json-statement-control",
        r#"class C { v = (): void => {}; w = "a"; } const c = new C(); print(JSON.stringify(c));"#,
        None,
        Some("S014"),
    ),
    (
        "json-global-control",
        r#"class C { v = (): void => {}; w = "a"; } const s: string = JSON.stringify(new C());"#,
        None,
        Some("S014"),
    ),
    (
        "json-static-control",
        r#"class C { v = (): void => {}; } class S { static s: string = JSON.stringify(new C()); }"#,
        None,
        Some("S014"),
    ),
    (
        "json-generator-control",
        r#"class C { v = (): void => {}; } function* rows(cs: C[]): Generator<string> { for (const c of cs) { yield JSON.stringify(c); } }"#,
        None,
        Some("S014"),
    ),
    (
        "store",
        r#"let gt: A | null = mk(); gt = new A(); const v = gt.x;"#,
        None,
        None,
    ),
    (
        "default",
        r#"let gt: A | null = mk(); if (gt === null) { gt = new A(); } const v = gt.x + 1;"#,
        None,
        None,
    ),
    (
        "copy",
        r#"let gt: A | null = mk(); gt = new A(); const p = gt; const q = p.x;"#,
        None,
        None,
    ),
    (
        "static",
        r#"class S { static a: A | null = mk(); } S.a = new A(); const v = S.a.x;"#,
        None,
        None,
    ),
    (
        "null",
        r#"let gt: A | null = null; const v = gt !== null ? gt.x : 0;"#,
        Some("TS2339"),
        Some("S011"),
    ),
    (
        "generator",
        r#"function first(): i32 { let n: i32 = 0; for (const v of gen()) { n += v; } return n; } function* gen() { yield 1; }"#,
        None,
        None,
    ),
    (
        "body",
        r#"function first(): i32 { return p.x; } let gt: A | null = mk(); gt = new A(); const p = gt;"#,
        None,
        None,
    ),
    (
        "static-store",
        r#"let gt: A | null = mk(); gt = new A(); class S { static v: i32 = gt.x; }"#,
        Some("TS18047"),
        Some("S011"),
    ),
    (
        "static-null",
        r#"let gt: A | null = null; class S { static v: i32 = gt !== null ? gt.x : 0; }"#,
        None,
        None,
    ),
    (
        "call",
        r#"let gt: A | null = mk(); gt = new A(); note(); const v = gt.x;"#,
        None,
        Some("S011"),
    ),
    (
        "forward",
        r#"let gt: A | null = mk(); const f = (): i32 => p.x; gt = new A(); const p = gt;"#,
        None,
        Some("S011"),
    ),
    (
        "forward-plain",
        r#"const f = (): i32 => later; const later = 1;"#,
        None,
        None,
    ),
    (
        "store-control",
        r#"let gt: A | null = mk(); gt = mk(); const v = gt.x;"#,
        Some("TS18047"),
        Some("S011"),
    ),
    (
        "default-control",
        r#"let gt: A | null = mk(); if (gt === null) { gt = mk(); } const v = gt.x + 1;"#,
        Some("TS18047"),
        Some("S011"),
    ),
    (
        "copy-control",
        r#"let gt: A | null = mk(); gt = mk(); const p = gt; const q = p.x;"#,
        Some("TS18047"),
        Some("S011"),
    ),
    (
        "static-control",
        r#"class S { static a: A | null = mk(); } S.a = mk(); const v = S.a.x;"#,
        Some("TS18047"),
        Some("S011"),
    ),
    (
        "null-control",
        r#"let gt: A | null = mk(); const v = gt !== null ? gt.x : 0;"#,
        None,
        None,
    ),
    (
        "generator-control",
        r#"function first(): i32 { let n: i32 = 0; for (const v of gen()) { n += v; } return n; } function* gen() { gen(); yield 1; }"#,
        None,
        Some("S100"),
    ),
    (
        "body-control",
        r#"function first(): i32 { return p.x; } let gt: A | null = mk(); gt = mk(); const p = gt;"#,
        Some("TS18047"),
        Some("S011"),
    ),
    (
        "static-store-control",
        r#"let gt: A | null = mk(); gt = new A(); class S { static v: i32 = gt !== null ? gt.x : 0; }"#,
        None,
        None,
    ),
    (
        "static-null-control",
        r#"let gt: A | null = null; class S { static v: i32 = gt.x; }"#,
        Some("TS18047"),
        Some("S011"),
    ),
    (
        "call-control",
        r#"let gt: A | null = mk(); gt = new A(); const v = gt.x;"#,
        None,
        None,
    ),
    (
        "forward-control",
        r#"let gt: A | null = mk(); gt = new A(); const p = gt; const f = (): i32 => p.x;"#,
        None,
        None,
    ),
    (
        "forward-plain-control",
        r#"const f = (): i32 => later.x; const later: A | null = mk();"#,
        Some("TS18047"),
        Some("S011"),
    ),
];
#[test]
fn declaration_facts_and_controls() {
    for (name, body, tsc, expected) in ROWS {
        let entry = if body.contains("export function main") {
            ""
        } else {
            "export function main(): void {}"
        };
        let source = format!("{PRELUDE}{body}\n{entry}");
        let result = check_program(&[SourceFile::entry("main.ts", source)]);
        match expected {
            None => {
                assert!(result.is_ok(), "{name}: {result:?}");
                assert!(tsc.is_none());
            }
            Some(code) => {
                let errors = result.expect_err(name);
                assert_eq!(errors.len(), 1, "{name}: {errors:?}");
                assert!(
                    errors.iter().all(|d| format!("{:?}", d.code) == *code),
                    "{name}: {errors:?}"
                );
            }
        }
    }
}
// compiler.md §418 rule 2: inspect the stored type, including the nullable control.
// Cost: two checker calls; no native build.
#[test]
fn the_decided_global_type_uses_the_declaration_fact() {
    for (store, nullable) in [("gt = new A();", false), ("", true)] {
        let source = format!("{PRELUDE}let gt: A | null = mk(); {store} const p = gt; export function main(): void {{}}");
        let module = check_program(&[SourceFile::entry("main.ts", source)]).expect("type probe");
        let class = module
            .classes
            .iter()
            .position(|c| c.name == "A")
            .expect("class A");
        let ty = &module
            .globals
            .iter()
            .find(|g| g.name == "p")
            .expect("global p")
            .ty;
        if nullable {
            assert!(
                matches!(ty, Type::Nullable(inner, _) if **inner == Type::Class(subscript_compiler::types::ClassId(class)))
            );
        } else {
            assert_eq!(*ty, Type::Class(subscript_compiler::types::ClassId(class)));
        }
    }
}
// compiler.md §418 rules 1 and 4: a dependency decides its globals first.
// Cost: two checker calls, two modules each; no native build.
#[test]
fn a_dependency_supplies_its_decided_type() {
    for (store, tsc) in [("gt = new A();", None), ("", Some("TS18047"))] {
        let lib = format!("export class A {{ x: i32 = 1; }} function mk(): A | null {{ return new A(); }} export let gt: A | null = mk(); {store} export const p = gt;");
        let result = check_program(&[
            SourceFile::entry(
                "main.ts",
                "import { p } from './lib'; export function main(): void { print(`${p.x}`); }",
            ),
            SourceFile::new("lib.ts", lib),
        ]);
        if tsc.is_none() {
            assert!(result.is_ok(), "{result:?}");
        } else {
            let errors = result.expect_err("nullable dependency");
            assert_eq!(errors.len(), 1);
            assert_eq!(format!("{:?}", errors[0].code), "S011");
        }
    }
}
// compiler.md §418 rule 4: both bodies in a cycle read decided globals.
// Cost: two checker calls, three modules each; no native build.
#[test]
fn a_body_in_an_import_cycle_reads_a_type_from_a_fact() {
    for (value, tsc) in [("gt = new A();", None), ("", Some("TS18047"))] {
        let left = format!("import {{ q }} from './right'; class A {{ x: i32 = 1; }} function mk(): A | null {{ return new A(); }} let gt: A | null = mk(); {value} export const p = gt; export function read(): i32 {{ return q; }}");
        let right = "import { p } from './left'; export const q = 2; export function read(): i32 { return p.x; }";
        let result = check_program(&[
            SourceFile::entry("main.ts", "import { read } from './left'; export function main(): void { print(`${read()}`); }"),
            SourceFile::new("left.ts", left), SourceFile::new("right.ts", right),
        ]);
        if tsc.is_none() {
            assert!(result.is_ok(), "{result:?}");
        } else {
            let errors = result.expect_err("nullable cycle");
            assert_eq!(errors.len(), 1);
            assert_eq!(format!("{:?}", errors[0].code), "S011");
        }
    }
}

// Cost: one checker call with a loop retry; inspect the stored instance fields.
#[test]
fn a_retried_loop_keeps_decided_instance_fields() {
    let source = r#"class G<T> { v: T; n = 7; constructor(v: T) { this.v = v; } }
class Node2 { next: Node2 | null = null; }
{ let cur: Node2 | null = new Node2();
  while (cur !== null) { print(JSON.stringify(new G<i32>(1))); cur = cur.next; } }
export function main(): void {}"#;
    let module = check_program(&[SourceFile::entry("main.ts", source)]).expect("loop retry");
    let instance = module
        .classes
        .iter()
        .find(|class| class.name == "G<i32>")
        .expect("generic instance");
    for name in ["v", "n"] {
        assert_eq!(
            instance
                .fields
                .iter()
                .find(|field| field.name == name)
                .expect("instance field")
                .ty,
            Type::I32
        );
    }
}
