//! Tests of compiler.md §444.
use crate::{check_program, SourceFile};

fn source(body: &str, tail: &str) -> String {
    format!(
        "@ValueType class W {{ n: i32 = 0; inc(): void {{ this.n++; }} }}
class R {{ n: i32 = 0; }}
@ValueType class V {{ x: i32 = 0; w: W = new W(); a: FixedArray<i32, 2> = [0, 0]; static n: i32 = 0;
inc(): void {{ this.x++; }} via(): void {{ this.inc(); }} test(p: V): void {{ {body} }} }}
function take(v: V): void {{ const n = v.x; }}
export function main(): void {{ {tail} }}"
    )
}

#[test]
fn writes_this_matches_the_hand_written_list() {
    for (body, writes) in [
        ("this.x = 1;", true),
        ("this.x += 1;", true),
        ("this.x++;", true),
        ("this.w.n = 1;", true),
        ("this.a[0] = 1;", true),
        ("this.inc();", true),
        ("this.w.inc();", true),
        ("const f = (): void => { this.x++; };", true),
        ("this.via();", true),
        ("const t = this; t.x = 1;", false),
        ("take(this);", false),
        ("p.x = 1;", false),
        ("V.n = 1;", false),
    ] {
        let program = source(body, "new V().test(new V());");
        let errors = check_program(&[SourceFile::new("main.ts", program)])
            .err()
            .unwrap_or_default();
        let found = errors
            .iter()
            .any(|d| d.message.contains("writes `this` at"));
        assert_eq!(found, writes, "{body}: {errors:?}");
    }
}

#[test]
fn generic_value_instance_is_rejected_and_reference_instance_is_accepted() {
    let declarations = "interface Bump { bump(): void; }
@ValueType class V implements Bump { x: i32 = 0; bump(): void { this.x++; } }
class R implements Bump { x: i32 = 0; bump(): void { this.x++; } }
function f<T extends Bump>(make: () => T): void { make().bump(); }";
    for (ty, rejected) in [("V", true), ("R", false)] {
        let program = format!(
            "{declarations} export function main(): void {{ f<{ty}>(() : {ty} => new {ty}()); }}"
        );
        let errors = check_program(&[SourceFile::new("main.ts", program)])
            .err()
            .unwrap_or_default();
        if rejected {
            assert!(
                errors.iter().any(|d| d.message.contains("instance `f<V>`")),
                "{errors:?}"
            );
        }
        assert_eq!(
            errors
                .iter()
                .any(|d| d.message.contains("writes `this` at")),
            rejected,
            "{errors:?}"
        );
    }
}

#[test]
fn read_results_and_places_are_accepted() {
    let program = "@ValueType class V { x: i32 = 0; inc(): i32 { this.x++; return this.x; } show(): i32 { return this.x; } }
function mk(): V { return new V(); }
export function main(): void { const n = mk().inc(); mk().show(); const v = mk(); v.inc(); print(`${n} ${v.x}`); }";
    assert!(check_program(&[SourceFile::new("main.ts", program)]).is_ok());
}

#[test]
fn no_candidate_skips_write_analysis_with_a_firing_control() {
    super::element_receiver::WRITE_ANALYSES.with(|count| {
        count.set(0);
        let declarations = "@ValueType class V { x: i32 = 0; bump(): void { this.x++; } }";
        let program = format!(
            "{declarations} export function main(): void {{ const v = new V(); v.bump(); }}"
        );
        assert!(check_program(&[SourceFile::new("main.ts", program)]).is_ok());
        assert_eq!(count.get(), 0);
        let program = format!("{declarations} export function main(): void {{ new V().bump(); }}");
        assert!(check_program(&[SourceFile::new("main.ts", program)]).is_err());
        assert_eq!(count.get(), 1);
    });
}

#[test]
fn the_shared_walk_distinguishes_roots_and_stops_at_boxes() {
    let program =
        "@ValueType class V { x: i32 = 0; } class H { v: V = new V(); get(): V { return this.v; } }
export function main(): void { const h = new H(); const v = new V(); const q: V | null = v;
 const aa = h.get(); const ab = v; const ac = h.v; const ad = new V(); const ae = true ? v : h.v; const af = q ?? v; }";
    let module = check_program(&[SourceFile::new("main.ts", program)]).expect("checked roots");
    let function = module
        .functions
        .iter()
        .find(|f| f.name == "main")
        .expect("main");
    let mut found = Vec::new();
    for statement in &function.body {
        if let crate::hir::Stmt::Let {
            name,
            init: expression,
            ..
        } = statement
        {
            if !name.starts_with('a') {
                continue;
            }
            found.push(super::element_receiver::value_temporary(expression, |ty| matches!(ty, crate::types::Type::Class(id) if module.classes[id.0].is_value)).is_some());
        }
    }
    assert_eq!(found, [true, false, false, true, true, true]);
}

#[test]
fn a_void_arrow_discards_a_nonvoid_method_result() {
    let program = "@ValueType class V { x: i32 = 0; bump(): i32 { this.x++; return this.x; } }
export function main(): void { const f: () => void = () => new V().bump(); f(); }";
    let errors = check_program(&[SourceFile::new("main.ts", program)])
        .err()
        .unwrap_or_default();
    assert!(
        errors
            .iter()
            .any(|d| d.message.contains("writes `this` at")),
        "{errors:?}"
    );
}

#[test]
fn other_effects_match_the_hand_written_list() {
    for (body, effect) in [
        ("this.x = 1;", false),
        ("const v = new V(); v.x = 1;", false),
        ("const a: FixedArray<i32, 2> = [0, 0]; a[0] = 1;", false),
        ("const v = new V(); v.inc();", false),
        ("new V();", false),
        ("pure2();", false),
        ("rs[0].inc();", true),
        ("h.v.inc();", true),
        ("H.v.inc();", true),
        ("globalV.inc();", true),
        ("if (h.q !== null) { h.q.inc(); }", true),
        ("h.q?.inc();", true),
        ("const alias = h; alias.v.inc();", true),
        ("for (const r of hs) { r.v.inc(); }", true),
        ("(true ? h : hs[0]).v.inc();", true),
        ("shared2(h);", true),
        ("const q = h.q; if (q !== null) { q.x = this.x; }", true),
        ("if (box !== null) { box.x = this.x; }", true),
        ("h.n = this.x;", true),
        ("H.n = this.x;", true),
        ("globalN = this.x;", true),
        ("const f = (): void => { p.x = 2; }; f();", true),
        ("new Effect();", true),
        ("h.effect;", true),
        ("callback();", true),
        ("using d = new D();", true),
        ("for (const n of sequence()) { this.x = n; }", true),
        ("take(this);", true),
        ("let n = 0; n++; this.x = n + 1;", false),
        ("this.x = Math.sqrt(4) as i32;", false),
        ("pure();", false),
        ("p.inc();", false),
        ("this.a();", false),
        ("print(`${this.x}`);", true),
        ("out[0] = this.x;", true),
        ("p.x = this.x;", false),
        ("Math.random();", true),
        ("effect();", true),
        ("const f = (): void => {}; f();", false),
        ("const f = (): void => { print(`unused`); };", false),
        ("const f = (): void => { let n = 0; n++; };", false),
        ("throw new Error(\"effect\");", true),
    ] {
        let program = format!(
            "@ValueType class V {{ x: i32 = 0;
inc(): void {{ this.x++; }} a(): void {{ this.b(); }} b(): void {{ this.a(); }}
test(p: V, out: i32[], rs: V[], h: H, hs: H[], box: V | null, callback: () => void): void {{ this.x++; {body} }} }}
class H {{ v: V = new V(); q: V | null = new V(); n: i32 = 0; static v: V = new V(); static n: i32 = 0; get effect(): i32 {{ print(`effect`); return 0; }} }}
class D {{ [Symbol.dispose](): void {{ print(`dispose`); }} }}
function* sequence(): Generator<i32> {{ print(`sequence`); yield 1; }}
class Effect {{ constructor() {{ print(`effect`); }} }}
let globalV = new V(); let globalN: i32 = 0;
function shared(h: H): void {{ h.v.inc(); }} function shared2(h: H): void {{ shared(h); }}
function take(v: V): void {{ print(`${{v.x}}`); }}
function pure2(): i32 {{ return pure(); }}
function pure(): i32 {{ return 1; }} function effect(): void {{ print(`effect`); }}
export function main(): void {{ new V().test(new V(), [0], [new V()], new H(), [new H()], new V(), (): void => {{}}); }}"
        );
        let errors = check_program(&[SourceFile::new("main.ts", program)])
            .err()
            .unwrap_or_default();
        assert_eq!(
            errors
                .iter()
                .any(|d| d.message.contains("writes `this` at")),
            !effect,
            "{body}: {errors:?}"
        );
        assert!(
            errors
                .iter()
                .all(|d| d.message.contains("writes `this` at")),
            "{body}: {errors:?}"
        );
    }
}

#[test]
fn reject_corpus_has_the_hand_written_sites() {
    let errors = check_program(&[SourceFile::new(
        "r732.ts",
        include_str!("../../../corpus/reject/r732-method-writes-value-temporary.ts"),
    )])
    .expect_err("temporary calls");
    let sites: Vec<_> = errors
        .iter()
        .map(|d| (d.pos.line, d.message.split('`').nth(1).unwrap_or("")))
        .collect();
    assert_eq!(
        sites,
        [
            (25, "V.bump"),
            (26, "V.bump"),
            (27, "V.bumped"),
            (28, "V.bump"),
            (30, "V.deep"),
            (31, "V.via"),
            (32, "V.lam"),
            (33, "W.inc"),
            (34, "V.normalize")
        ]
    );
}

#[test]
fn generic_class_sites_name_the_first_instance_once() {
    let program = "interface Bump { bump(): void; }
@ValueType class V implements Bump { x: i32 = 0; bump(): void { this.x++; } }
class R implements Bump { x: i32 = 0; bump(): void { this.x++; } }
class Box<T extends Bump> { v: T; constructor(v: T) { this.v = v; } get(): T { return this.v; } go(): void { this.get().bump(); } }
export function main(): void { new Box<V>(new V()).go(); new Box<R>(new R()).go(); }";
    let errors = check_program(&[SourceFile::new("main.ts", program)]).expect_err("value instance");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].message.contains("instance `Box<V>`"),
        "{errors:?}"
    );
}

#[test]
fn a_foreign_call_is_another_effect() {
    let program = "@ValueType class V { x: i32 = 0; test(): void { this.x++; host(); } }
export function main(): void { new V().test(); }";
    check_program(&[
        SourceFile::ambient(
            "host.d.ts",
            "// @subscript-c-header include=\"host.h\"\ndeclare function host(): void;",
        ),
        SourceFile::new("main.ts", program),
    ])
    .expect("foreign effect");
}

#[test]
fn generic_method_sites_name_the_instance() {
    let program = "interface Bump { bump(): void; }
@ValueType class V implements Bump { x: i32 = 0; bump(): void { this.x++; } }
class U { run<T extends Bump>(f: () => T): void { f().bump(); } }
export function main(): void { new U().run<V>((): V => new V()); }";
    let errors = check_program(&[SourceFile::new("main.ts", program)]).expect_err("value instance");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.contains("run<V>"), "{errors:?}");
}

#[test]
fn two_class_instances_report_one_source_position() {
    let program = "interface Bump { bump(): void; }
@ValueType class V implements Bump { x: i32 = 0; bump(): void { this.x++; } }
@ValueType class W implements Bump { x: i32 = 0; bump(): void { this.x++; } }
class Box<T extends Bump> { v: T; constructor(v: T) { this.v = v; } get(): T { return this.v; } go(): void { this.get().bump(); } }
export function main(): void { new Box<V>(new V()).go(); new Box<W>(new W()).go(); }";
    let errors =
        check_program(&[SourceFile::new("main.ts", program)]).expect_err("value instances");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].message.contains("instance `Box<V>`"),
        "{errors:?}"
    );
}

#[test]
fn mirror_box_storage_is_not_a_write_of_this() {
    let program = "@ValueType class V { b: B = new B(); test(): void { if (this.b.q !== null) { this.b.q.n = 1; } } }
export function main(): void { new V().test(); }";
    check_program(&[
        SourceFile::ambient("host.d.ts", "// @subscript-c-header include=\"host.h\"\ndeclare class W { n: i32; }\ndeclare class B { q: W | null; }"),
        SourceFile::new("main.ts", program),
    ]).expect("mirror box storage");
}

#[test]
fn mirror_array_storage_is_not_a_write_of_this() {
    let program = "@ValueType class V { b: B = new B([0]); test(): void { this.b.a[0] = 1; } }
export function main(): void { new V().test(); }";
    check_program(&[
        SourceFile::ambient("host.d.ts", "// @subscript-c-header include=\"host.h\"\ndeclare class B { a: i32[]; constructor(a: i32[]); }"),
        SourceFile::new("main.ts", program),
    ]).expect("mirror array storage");
}

#[test]
fn a_reference_field_is_outside_the_source_value_whitelist() {
    let program = "class R { n: i32 = 0; } @ValueType class V { r: R = new R(); }
export function main(): void {}";
    let errors =
        check_program(&[SourceFile::new("main.ts", program)]).expect_err("reference field");
    assert!(
        errors
            .iter()
            .any(|d| d.message.contains("outside the value-class whitelist")),
        "{errors:?}"
    );
}

#[test]
fn repeated_local_names_require_each_declaration_to_be_own_storage() {
    for (first, second, rejected) in [
        ("V | null", "V", false),
        ("V", "V | null", false),
        ("V", "V", true),
    ] {
        for shape in [0, 1, 2, 3] {
            let a = format!(
                "const p: {first} = new V(); {}",
                if first.contains("null") {
                    "if (p !== null) { p.x = 1; }"
                } else {
                    "p.x = 1;"
                }
            );
            let b = format!(
                "const p: {second} = new V(); {}",
                if second.contains("null") {
                    "if (p !== null) { p.x = 2; }"
                } else {
                    "p.x = 2;"
                }
            );
            let body = match shape {
                0 => format!("for (const k of [1]) {{ {a} }} for (const k of [1]) {{ {b} }}"),
                1 => format!("if (flag) {{ {a} }} else {{ {b} }}"),
                2 => format!("{a} {{ {b} }}"),
                _ => format!("helper(flag);"),
            };
            let helper = if shape == 3 {
                format!(
                    "function helper(flag: boolean): void {{ if (flag) {{ {a} }} else {{ {b} }} }}"
                )
            } else {
                String::new()
            };
            let program = format!("@ValueType class V {{ x: i32 = 0; test(flag: boolean): void {{ this.x++; {body} }} }} {helper} export function main(): void {{ new V().test(true); }}");
            let errors = check_program(&[SourceFile::new("main.ts", program)])
                .err()
                .unwrap_or_default();
            assert_eq!(
                errors
                    .iter()
                    .any(|d| d.message.contains("writes `this` at")),
                rejected,
                "{first}, {second}, {shape}: {errors:?}"
            );
            assert!(
                errors
                    .iter()
                    .all(|d| d.message.contains("writes `this` at")),
                "{errors:?}"
            );
        }
    }
}

#[test]
fn parameter_effects_and_copies_have_explicit_expectations() {
    for (body, rejected) in [
        ("c.inc();", false),
        ("store(c);", false),
        ("array(a);", false),
        ("for (const p of vs) { p.x = 1; }", true),
        ("if (b !== null) { const p = b; p.x = 1; }", true),
        (
            "{ const f = (): void => {}; f(); } { const f = (): void => {}; f(); }",
            false,
        ),
        (
            "{ const f = (): void => {}; f(); } { const f = callback; f(); }",
            false,
        ),
    ] {
        let program = format!("class Counter {{ x: i32 = 0; inc(): void {{ this.x++; }} }}
function store(c: Counter): void {{ c.x = 1; }} function array(a: i32[]): void {{ a[0] = 1; }}
@ValueType class V {{ x: i32 = 0; tick(c: Counter, a: i32[], vs: V[], b: V | null, callback: () => void): void {{ this.x++; {body} }} }}
export function main(): void {{ new V().tick(new Counter(), [0], [new V()], new V(), (): void => {{}}); }}");
        let errors = check_program(&[SourceFile::new("main.ts", program)])
            .err()
            .unwrap_or_default();
        assert_eq!(
            errors
                .iter()
                .any(|d| d.message.contains("writes `this` at")),
            rejected,
            "{body}: {errors:?}"
        );
        assert!(
            errors
                .iter()
                .all(|d| d.message.contains("writes `this` at")),
            "{errors:?}"
        );
    }
}

#[test]
fn a_plain_unit_has_no_receiver_instance_label() {
    let program = "@ValueType class GV<T> { x: i32 = 0; set(n: i32): void { this.x = n; } } function mk(): GV<i32> { return new GV<i32>(); } export function main(): void { mk().set(3); }";
    let errors = check_program(&[SourceFile::new("main.ts", program)]).expect_err("temporary");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.contains("writes `this` at"), "{errors:?}");
    assert!(!errors[0].message.contains("(instance"), "{errors:?}");
}
