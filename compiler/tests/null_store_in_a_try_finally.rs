//! compiler.md §401 rules 1 to 3. Each shape has a control.
//! Cost: 18 checker calls; no native build. Each tsc result is measured.
use subscript_compiler::{check_program, RuleCode, SourceFile};

#[test]
fn normal_completions_and_controls() {
    let rows = [
        // tsc 5.9.2: accepts.
        (
            "normal-narrowing",
            false,
            0,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 {
print("start");
try { h.a = new A(); } finally { print("f"); }
return h.a.x;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: TS18047.
        (
            "normal-narrowing-control",
            true,
            5,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 {
print("start");
try { h.a = null as A | null; } finally { print("f"); }
return h.a.x;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: TS18047.
        (
            "exceptional-entry",
            true,
            4,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 {
print("start");
try { h.a = new A(); } finally { print(`${h.a.x}`); }
return 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: accepts.
        (
            "exceptional-entry-control",
            false,
            0,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); }
function f(h: H): i32 {
print("start");
try { h.a = new A(); } finally { if (h.a !== null) { print(`${h.a.x}`); } }
return 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: TS2339.
        (
            "field",
            true,
            5,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
try { h.a = null; } finally { print("f"); }
return h.a !== null ? h.a.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: accepts.
        (
            "field-control",
            false,
            5,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
try { h.a = null as A | null; } finally { print("f"); }
return h.a !== null ? h.a.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: TS2339.
        (
            "local",
            true,
            4,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
let v: A | null = new A(); try { v = null; } finally { print("f"); } return v !== null ? v.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: accepts.
        (
            "local-control",
            false,
            4,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
let v: A | null = new A(); try { v = null as A | null; } finally { print("f"); } return v !== null ? v.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: TS2339.
        (
            "global",
            true,
            4,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
try { g = null; } finally { print("f"); } return g !== null ? g.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: accepts.
        (
            "global-control",
            false,
            4,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
try { g = null as A | null; } finally { print("f"); } return g !== null ? g.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: TS2339.
        (
            "catch-store",
            true,
            5,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
try { h.a = null; } catch(e) { h.a = null; } finally { print("f"); }
return h.a !== null ? h.a.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: accepts.
        (
            "catch-control",
            false,
            5,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
try { h.a = null; } catch(e) { print("e"); } finally { print("f"); }
return h.a !== null ? h.a.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: accepts.
        (
            "restore-control",
            false,
            5,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
try { h.a = null; } finally { h.a = new A(); }
return h.a !== null ? h.a.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: TS2339.
        (
            "restore",
            true,
            5,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
try { h.a = null; } finally { h.a = null; }
return h.a !== null ? h.a.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: accepts.
        (
            "call",
            true,
            4,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
if (h.a === null) { return 0; } try { print("t"); } finally { fill(h); } return h.a.x;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: accepts.
        (
            "call-control",
            false,
            4,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
if (h.a === null) { return 0; } try { print("t"); } finally { print("f"); } return h.a.x;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: TS2339.
        (
            "return",
            true,
            5,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
try { return 1; } catch(e) { h.a = null; } finally { print("f"); }
return h.a !== null ? h.a.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
        // tsc 5.9.2: accepts.
        (
            "return-control",
            false,
            5,
            r#"class A { x: i32 = 7; } class H { a: A | null = new A(); } let g: A | null = new A();
function fill(h: H): void { h.a = null; }
function f(h: H): i32 {
try { return 1; } catch(e) { h.a = null as A | null; } finally { print("f"); }
return h.a !== null ? h.a.x : 0;
}
export function main(): void { print(`${f(new H())}`); }
"#,
        ),
    ];
    for (name, reject, line, source) in rows {
        let result = check_program(&[SourceFile::new("case.ts", source)]);
        if reject {
            let errors = result.err().unwrap_or_default();
            assert!(!errors.is_empty(), "{name}");
            assert_eq!(errors[0].code, RuleCode::S011, "{name}: {errors:?}");
            assert_eq!(errors[0].pos.line, line, "{name}: {errors:?}");
        } else {
            assert!(result.is_ok(), "{name}: {result:?}");
        }
    }
}

// compiler.md §401 acceptance 4a. Cost: two checker calls; no native build.
// tsc 5.9.2: accepts the program; TS18047 and TS2345 for the control.
#[test]
fn nested_loop_finalizer_and_control() {
    let source = r#"class A { x: i32 = 7; }
function pick(a: A): A { return a; }
function f(): i32 {
  let v: A | null = new A();
  let s = 0;
  let k = 0;
  while (k < 2) {
    k += 1;
    let u: A | null = new A();
    let w: A | null = null;
    try { w = new A(); } finally {
      let i = 0;
      while (i < 2) { s += u.x; u = pick(u); w = null; i += 1; }
    }
    if (v !== null) { s += v.x; }
  }
  return s;
}
export function main(): void { print(`${f()}`); }
"#;
    for (source, reject) in [
        (source.to_string(), false),
        (source.replace("s += u.x", "u = null; s += u.x"), true),
    ] {
        let result = check_program(&[SourceFile::new("loop.ts", source)]);
        if reject {
            let errors = result.err().unwrap_or_default();
            assert!(!errors.is_empty());
            assert_eq!(errors[0].code, RuleCode::S011);
            assert_eq!(errors[0].pos.line, 13);
        } else {
            assert!(result.is_ok(), "{result:?}");
        }
    }
}
