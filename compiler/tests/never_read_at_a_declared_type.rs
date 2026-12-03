//! compiler.md §395 rules 1 and 2.
//! Cost (debug): 74 checker calls, measured 0.08 s; no native build.
use subscript_compiler::{check_program, SourceFile};
const PREFIX: &str = "class A { x: i32 = 7; } class H { a: A | null = null; } function fill(h: H): void { h.a = new A(); } function take(a: A): i32 { return a.x; } function id<T>(a: T): T { return a; } function pair<T>(a: A, x: T): i32 { return a.x; }";
#[test]
fn declared_uses_and_other_reads() {
    let rows = [
        ("return h.a === o;", "boolean", true),         // tsc: accepts
        ("return o !== h.a;", "boolean", true),         // tsc: accepts
        ("return h.a == o;", "boolean", true),          // tsc: accepts
        ("return o != h.a;", "boolean", true),          // tsc: accepts
        ("return take(h.a);", "i32", true),             // tsc: accepts
        ("return id<A>(h.a).x;", "i32", true),          // tsc: accepts
        ("return pair(h.a, 1);", "i32", true),          // tsc: accepts
        ("const v: A = h.a; return v.x;", "i32", true), // tsc: accepts
        (
            "const xs: (A | null)[] = []; xs.push(h.a); return 1;",
            "i32",
            true, // tsc: accepts
        ),
        ("k.a = h.a; return 1;", "i32", true), // tsc: accepts
        (
            "const xs: (A | null)[] = [null]; xs[0] = h.a; const y = xs[0]; if (y !== null) { return y.x; } return 1;",
            "i32",
            false,
        ), // tsc: rejects TS2339
        ("v = h.a; return 1;", "i32", true),   // tsc: accepts
        ("return h.a;", "A | null", true),     // tsc: accepts
        ("return h.a.x;", "i32", false),       // tsc: rejects
        ("const v = h.a; return v.x;", "i32", false), // tsc: rejects
        ("return id(h.a).x;", "i32", false),   // tsc: rejects
        ("return true ? h.a : null;", "A | null", false), // tsc: accepts
    ];
    for (body, result, accepted) in rows {
        for control in [false, true] {
            let null = if control { "null as A | null" } else { "null" };
            let fallback = match result {
                "boolean" => "false",
                "i32" => "0",
                _ => "null",
            };
            let source = format!("{PREFIX} function f(h: H, k: H, o: A, xs: (A | null)[]): {result} {{ let v: A = o; h.a = {null}; fill(h); if (h.a !== null) {{ {body} }} return {fallback}; }}");
            let files = [SourceFile::new("main.ts", source)];
            let actual = check_program(&files);
            assert_eq!(
                actual.is_ok(),
                control || accepted,
                "{body}, control={control}: {actual:?}"
            );
        }
    }
}

// Cost: 40 checker calls; no native build. Each control removes the null fact.
#[test]
fn never_equality_gives_no_fact_to_the_other_operand() {
    let bodies = [
        "if (h.a === o) { return o.x; }",
        "if (o === h.a) { return o.x; }",
        "if (h.a !== o) { return 0; } return o.x;",
        "if (o !== h.a) { return 0; } return o.x;",
        "if (h.a == o) { return o.x; }",
        "if (o == h.a) { return o.x; }",
        "if (h.a != o) { return 0; } return o.x;",
        "if (o != h.a) { return 0; } return o.x;",
        "if (h.a === k.a) { return k.a.x; }",
        "let p: A | null = o; if (p == h.a) { return p.x; }",
    ]; // tsc rejects each fact case with TS18047; tsc accepts each control.
    for body in bodies {
        for method in [false, true] {
            for control in [false, true] {
                let null = if control { "null as A | null" } else { "null" };
                let body =
                    format!("h.a = {null}; fill(h); if (h.a !== null) {{ {body} }} return 0;");
                let source = if method {
                    format!("{PREFIX} class M {{ a: A | null = null; f(k: H, o: A | null): i32 {{ {} }} }}", body.replace("h.a", "this.a").replace("fill(h)", "this.fill()")).replace("class M {", "class M { fill(): void { this.a = new A(); }")
                } else {
                    format!("{PREFIX} function f(h: H, k: H, o: A | null): i32 {{ {body} }}")
                };
                let actual = check_program(&[SourceFile::new("main.ts", source)]);
                assert_eq!(
                    actual.is_ok(),
                    control,
                    "{body}, method={method}, control={control}: {actual:?}"
                );
                if !control {
                    assert!(
                        format!("{actual:?}").contains("may be null here"),
                        "{actual:?}"
                    );
                }
            }
        }
    }
}
