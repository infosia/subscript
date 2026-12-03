//! compiler.md §394 rules 1 to 4: skipped operands contribute no new fact.
//! Cost (debug): 42 checker calls, measured 0.15 s; no native build. Each row has a same-form control.
use subscript_compiler::{check_program, SourceFile};

// Each tsc column is measured with the strict ES2022 corpus command.
const ROWS: &[(&str, &str, bool, &str)] = &[
    (
        "form-0",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { other ?? (h.a = new A()); return h.a; }"#,
        false,
        "TS2322",
    ),
    (
        "form-0-control",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { other ?? (h.a = new A()); h.a = new A(); return h.a; }"#,
        true,
        "accepts",
    ),
    (
        "form-1",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { const z = other ?? (h.a = new A()); return h.a; }"#,
        false,
        "TS2322",
    ),
    (
        "form-1-control",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { const z = other ?? (h.a = new A()); h.a = new A(); return h.a; }"#,
        true,
        "accepts",
    ),
    (
        "form-2",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { h.b &&= ((h.a = new A()) !== null); return h.a; }"#,
        false,
        "TS2322",
    ),
    (
        "form-2-control",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { h.b &&= ((h.a = new A()) !== null); h.a = new A(); return h.a; }"#,
        true,
        "accepts",
    ),
    (
        "form-3",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { h.b ||= ((h.a = new A()) !== null); return h.a; }"#,
        false,
        "TS2322",
    ),
    (
        "form-3-control",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { h.b ||= ((h.a = new A()) !== null); h.a = new A(); return h.a; }"#,
        true,
        "accepts",
    ),
    (
        "form-4",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { h.n ??= (h.a = new A()); return h.a; }"#,
        false,
        "TS2322",
    ),
    (
        "form-4-control",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { h.n ??= (h.a = new A()); h.a = new A(); return h.a; }"#,
        true,
        "accepts",
    ),
    (
        "form-5",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { r?.m(h.a = new A()); return h.a; }"#,
        false,
        "TS2322",
    ),
    (
        "form-5-control",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null, r: R | null): A { r?.m(h.a = new A()); h.a = new A(); return h.a; }"#,
        true,
        "accepts",
    ),
    (
        "both",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null): A { h.a = new A(); other ?? new A(); return h.a; }"#,
        true,
        "accepts",
    ),
    (
        "both-control",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null): A { h.a = new A(); other ?? new A(); h.a = null; return h.a; }"#,
        false,
        "TS2322",
    ),
    (
        // C17: a call invalidates the non-null fact; tsc accepts this form.
        "call",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null): A { h.a = new A(); other ?? touch(h); return h.a; }"#,
        false,
        "accepts",
    ),
    (
        "call-control",
        r#"class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function touch(h: H): A { h.a = null; return new A(); }
function f(h: H, other: A | null): A { h.a = new A(); other ?? touch(h); h.a = new A(); return h.a; }"#,
        true,
        "accepts",
    ),
    (
        "null-0",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); other ?? (h.a = null); return h.a !== null ? h.a.x : 0; }"#,
        true,
        "accepts",
    ),
    (
        "null-0-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); other ?? (h.a = null); h.a = null; return h.a !== null ? h.a.x : 0; }"#,
        false,
        "TS2339",
    ),
    (
        "null-1",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); const z = other ?? (h.a = null); return h.a !== null ? h.a.x : 0; }"#,
        true,
        "accepts",
    ),
    (
        "null-1-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); const z = other ?? (h.a = null); h.a = null; return h.a !== null ? h.a.x : 0; }"#,
        false,
        "TS2339",
    ),
    (
        "null-2",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); h.b &&= ((h.a = null) === null); return h.a !== null ? h.a.x : 0; }"#,
        true,
        "accepts",
    ),
    (
        "null-2-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); h.b &&= ((h.a = null) === null); h.a = null; return h.a !== null ? h.a.x : 0; }"#,
        false,
        "TS2339",
    ),
    (
        "null-3",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); h.b ||= ((h.a = null) === null); return h.a !== null ? h.a.x : 0; }"#,
        true,
        "accepts",
    ),
    (
        "null-3-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); h.b ||= ((h.a = null) === null); h.a = null; return h.a !== null ? h.a.x : 0; }"#,
        false,
        "TS2339",
    ),
    (
        "null-4",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); h.n ??= (h.a = null); return h.a !== null ? h.a.x : 0; }"#,
        true,
        "accepts",
    ),
    (
        "null-4-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); h.n ??= (h.a = null); h.a = null; return h.a !== null ? h.a.x : 0; }"#,
        false,
        "TS2339",
    ),
    (
        "null-5",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); r?.m(h.a = null); return h.a !== null ? h.a.x : 0; }"#,
        true,
        "accepts",
    ),
    (
        "null-5-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; b: boolean = false; n: A | null = null; } class R { m(a: A | null): void {} } function f(h: H, other: A | null, r: R | null): i32 { h.a = new A(); r?.m(h.a = null); h.a = null; return h.a !== null ? h.a.x : 0; }"#,
        false,
        "TS2339",
    ),
    (
        "non-null-local",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } function f(x: A | null, h: H): i32 { x ?? (x = new A()); return x.x; }"#,
        true,
        "accepts",
    ),
    (
        "non-null-local-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } function f(x: A | null, h: H): i32 { x ?? (h.a = new A()); return x.x; }"#,
        false,
        "TS18047",
    ),
    (
        "non-null-global",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } let g: A | null = null; function f(h: H): i32 { g ?? (g = new A()); return g.x; }"#,
        true,
        "accepts",
    ),
    (
        "non-null-global-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } let g: A | null = null; function f(h: H): i32 { g ?? (h.a = new A()); return g.x; }"#,
        false,
        "TS18047",
    ),
    (
        "non-null-field",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } function f(h: H): i32 { h.a ?? (h.a = new A()); return h.a.x; }"#,
        true,
        "accepts",
    ),
    (
        "non-null-field-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } function f(h: H): i32 { h.a ?? (h.n = new A()); return h.a.x; }"#,
        false,
        "TS18047",
    ),
    (
        "non-null-this",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } class C { c: A | null = null; d: A | null = null; f(): i32 { this.c ?? (this.c = new A()); return this.c.x; } }"#,
        true,
        "accepts",
    ),
    (
        "non-null-this-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } class C { c: A | null = null; d: A | null = null; f(): i32 { this.c ?? (this.d = new A()); return this.c.x; } }"#,
        false,
        "TS2531",
    ),
    (
        "non-null-initializer",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } function f(h: H): i32 { const y = h.a ?? (h.a = new A()); return h.a.x + y.x; }"#,
        true,
        "accepts",
    ),
    (
        "non-null-initializer-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } function f(h: H): i32 { const y = h.a ?? (h.n = new A()); return h.a.x + y.x; }"#,
        false,
        "TS18047",
    ),
    (
        "non-null-null-before",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } function f(h: H): i32 { h.a = null; h.a ?? (h.a = new A()); return h.a.x; }"#,
        true,
        "accepts",
    ),
    (
        "non-null-null-before-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } function f(h: H): i32 { h.a = null; h.a ?? (h.n = new A()); return h.a.x; }"#,
        false,
        "TS18047",
    ),
    (
        "non-null-assignment",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } function mk(): A | null { return null; } function f(h: H): i32 { (h.a = mk()) ?? (h.a = new A()); return h.a.x; }"#,
        true,
        "accepts",
    ),
    (
        "non-null-assignment-control",
        r#"class A { x: i32 = 7; } class H { a: A | null = null; n: A | null = null; } function mk(): A | null { return null; } function f(h: H): i32 { (h.a = mk()) ?? (h.n = new A()); return h.a.x; }"#,
        false,
        "TS18047",
    ),
];
#[test]
fn skipped_operand_facts() {
    for (name, source, accepted, tsc) in ROWS {
        let result = check_program(&[SourceFile::new("skipped.ts", *source)]);
        assert_eq!(result.is_ok(), *accepted, "{name}, tsc {tsc}: {result:?}");
    }
}
