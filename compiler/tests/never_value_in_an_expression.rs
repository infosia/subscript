//! compiler.md §402 rules 1 to 5.
//! Cost: 58 checker calls; no native build.
use subscript_compiler::{check_program, SourceFile};
const PREFIX: &str = "class A { x: i32 = 7; } class B { y: i32 = 9; } class H { a: A | null = null; } function fill(h: H): void { h.a = new A(); } function choose<T>(a: T, b: T): T { return a; } function id<T>(v: T): T { return v; } function count<T>(v: T): i32 { return 1; } function wrap<T>(v: T): T[] { return [v]; }";
#[test]
fn expression_rows_and_controls() {
    let rows = [
        ("const v = h.a ?? o; return v.x;", "i32", false), // tsc: TS2339; control: accepts
        ("return (h.a ?? o).x;", "i32", false), // tsc: TS2339; control: accepts
        ("const n: A | null = null; const v = h.a ?? n; if (v !== null) { return v.x; } return 0;", "i32", false), // tsc: TS2339; control: accepts
        ("const g = new H(); g.a = h.a ?? o; if (g.a !== null) return g.a.x; return 0;", "i32", false), // tsc: TS2339; control: accepts
        ("const v = id(h.a ?? o); return v.x;", "i32", false), // tsc: TS2339; control: accepts
        ("const v = [h.a ?? o]; return v[0].x;", "i32", false), // tsc: TS2339; control: accepts
        ("(h.a ?? o) ?? o; return 0;", "i32", false), // tsc: accepts; control: accepts
        ("const v = c ? h.a : h.a; return v.x;", "i32", false), // tsc: TS2339; control: accepts
        ("const xs: (A | null)[] = [o]; xs[0] = h.a; const y = xs[0]; if (y !== null) { return y.x; } return 0;", "i32", false), // tsc: TS2339; control: accepts
        ("const v: A = h.a ?? h.a; return v;", "A", true), // tsc: accepts; control: accepts
        ("return (h.a ?? h.a).x;", "i32", false), // tsc: TS2339; control: accepts
        ("o.x = 8; const k: H = new H(); k.a = h.a; if (k.a !== null) { return k.a.x; } return 0;", "i32", false), // tsc: TS2339; control: accepts
        ("const k: A[] = [o]; k[0] = id(h.a); return k[0].x;", "i32", true), // tsc: accepts; control: accepts
        ("return c ? h.a : o;", "A", true), // tsc: accepts; control: accepts
        ("return h.a ?? null;", "A | null", true), // tsc: accepts; control: accepts
        ("return h.a ?? o;", "A", true),    // tsc: accepts; control: accepts
        ("const v: A = c ? h.a : h.a; return v;", "A", true), // tsc: accepts; control: accepts
        ("const v: A = id(h.a); return v;", "A", true), // tsc: accepts; control: accepts
        (
            "const v = choose(h.a, null); if (v !== null) { return v.x; } return 0;",
            "i32",
            false,
        ), // tsc: TS2339; control: accepts
        ("id(h.a); return 0;", "i32", false), // tsc: accepts; control: accepts
        ("return id(h.a).x;", "i32", false), // tsc: TS2339; control: accepts
        ("return count(h.a);", "i32", false), // tsc: accepts; control: accepts
        ("return wrap(h.a)[0].x;", "i32", false), // tsc: TS2339; control: accepts
        ("return (c ? h.a : new B()).y;", "i32", false), // tsc: accepts; control: TS2339
        ("return (c ? h.a : o).x;", "i32", true), // tsc: accepts; control: accepts
        (
            "const xs: A[] = [o]; xs[0] = h.a; return xs[0].x;",
            "i32",
            true,
        ), // tsc: accepts; control: accepts
        (
            "let v: A | null = o; v = id(h.a); if (v !== null) { return v.x; } return 0;",
            "i32",
            false,
        ), // tsc: TS2339; control: accepts
        (
            "const v = c ? h.a : null; if (v !== null) { return v.x; } return 0;",
            "i32",
            false,
        ), // tsc: TS2339; control: accepts
        (
            "const xs: (A | null)[] = [o]; xs[0] = h.a; return 0;",
            "i32",
            false,
        ), // tsc: accepts; control: accepts
    ];
    for (body, result, accepted) in rows {
        for control in [false, true] {
            let null = if control { "null as A | null" } else { "null" };
            let fallback = if result.starts_with("A") { "o" } else { "0" };
            let source = format!("{PREFIX}\nfunction f(h: H, c: boolean, o: A): {result} {{\nh.a = {null}; fill(h);\nif (h.a !== null) {{ {body} }}\nreturn {fallback};\n}}");
            let actual = check_program(&[SourceFile::new("main.ts", source)]);
            let control_rejected = body.contains("new B()");
            assert_eq!(
                actual.is_ok(),
                if control { !control_rejected } else { accepted },
                "{body}, control={control}: {actual:?}"
            );
            if !control && !accepted {
                let diagnostics = actual.err().unwrap();
                assert!(
                    diagnostics.iter().any(|d| d.code.as_str()
                        == if body.contains("new B()") {
                            "S100"
                        } else {
                            "S011"
                        }
                        && d.pos.line == 4),
                    "{diagnostics:?}"
                );
            }
        }
    }
}
