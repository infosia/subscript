//! The null fact holds for a field path and a global (compiler.md §378
//! rules 1 to 11). Each form has a control of the same shape that gives
//! the other result. A test reads the checker result only; the three
//! tiers are not in this file. Each row runs the checker one time, and
//! the same call checks the row against its `tsc` result (rule 11).
//!
//! Cost (debug): 232 checker calls in the test process; measured 0.19 s;
//! no native build.

use subscript_compiler::{check_program, divergence::Divergence, Diagnostic, RuleCode, SourceFile};

const PRELUDE: &str = r#"class A { x: i32 = 1; }
function mk(): A | null { return new A(); }
function use(a: A | null): boolean { return a === null; }
class H { a: A | null = mk(); b: A | null = mk(); f: (() => i32) | null = null; xs: i32[] | null = null; }
class P { h: H = new H(); }
function fill(h: H): void { h.a = mk(); }
let g: A | null = mk();
let gf: (() => i32) | null = null;
function fillG(): void { g = mk(); }
class S { static s: A | null = mk(); static fn: (() => i32) | null = null; }
function fillS(): void { S.s = mk(); }
async function tick(): Promise<void> {}
"#;

/// The result of a row here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Here {
    /// Accepted.
    Accepted,
    /// Rejected with the null fact message, and a site has the class of a
    /// form that `tsc` rejects.
    Member,
    /// Rejected with the null fact message, and each site has the class of
    /// a form that `tsc` accepts.
    Read,
    /// Rejected with this code and no null fact message.
    Other(RuleCode),
}

/// The programs of this section, each measured with `tsc` 5.9.2: (name,
/// the declarations after the prelude, the `tsc` result, the result
/// here). A row with a name that ends in `-control` is the control of
/// the row before it. A row with a name that starts with `res-` is a
/// form of §378.4 or §386.4.
const ROWS: &[(&str, &str, Option<&str>, Here)] = &[
    (
        "s386-field",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { h.a = null; })(); return h.a !== null ? h.a.x : 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-field-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { h.a = null as A | null; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-global",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { g = null; })(); return g !== null ? g.x : 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-global-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { g = null as A | null; })(); return g !== null ? g.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-local",
        r#"function f(h: H, c: boolean): i32 { let a: A | null = mk(); ((): void => { a = null; })(); return a !== null ? a.x : 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-local-control",
        r#"function f(h: H, c: boolean): i32 { let a: A | null = mk(); ((): void => { a = null as A | null; })(); return a !== null ? a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-return",
        r#"function f(h: H, c: boolean): i32 {  const r: i32 = ((): i32 => { h.a = null; return 1; })(); return h.a !== null ? h.a.x : 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-return-control",
        r#"function f(h: H, c: boolean): i32 {  const r: i32 = ((): i32 => { h.a = null as A | null; return 1; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-nested",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { ((): void => { h.a = null; })(); })(); return h.a !== null ? h.a.x : 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-nested-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { ((): void => { h.a = null as A | null; })(); })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-one-arm",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { if (c) { h.a = null; } })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-one-arm-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { if (c) { h.a = null as A | null; } })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-early",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { if (c) { return; } h.a = null; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-early-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { if (c) { return; } h.a = null as A | null; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-overwrite",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { h.a = null; h.a = mk(); })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-overwrite-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { h.a = null as A | null; h.a = mk(); })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-catch",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { try { h.a = null; } catch (e) {} })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-catch-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { try { h.a = null as A | null; } catch (e) {} })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-parameter",
        r#"function f(h: H, c: boolean): i32 {  ((p: H): void => { p.a = null; })(h); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-parameter-control",
        r#"function f(h: H, c: boolean): i32 {  ((p: H): void => { p.a = null as A | null; })(h); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-callback",
        r#"function f(h: H, c: boolean): i32 {  const xs: i32[] = [1]; xs.forEach((x: i32): void => { h.a = null; }); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-callback-control",
        r#"function f(h: H, c: boolean): i32 {  const xs: i32[] = [1]; xs.forEach((x: i32): void => { h.a = null as A | null; }); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-async",
        r#"async function f(h: H): Promise<i32> { await (async (): Promise<void> => { h.a = null; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-async-control",
        r#"async function f(h: H): Promise<i32> { await (async (): Promise<void> => { h.a = null as A | null; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-static",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { S.s = null; })(); return S.s !== null ? S.s.x : 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-static-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { S.s = null as A | null; })(); return S.s !== null ? S.s.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-own-local",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { const h = new H(); h.a = null; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-own-local-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { const h = new H(); h.a = null as A | null; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-two-returns-one",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { if (c) { return; } h.a = null; return; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-two-returns-one-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { if (c) { return; } h.a = null as A | null; return; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-two-returns-both",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { if (c) { h.a = null; return; } h.a = null; return; })(); return h.a !== null ? h.a.x : 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-two-returns-both-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { if (c) { h.a = null as A | null; return; } h.a = null as A | null; return; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-value-then-null",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { h.a = new A(); h.a = null; })(); return h.a !== null ? h.a.x : 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-value-then-null-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { h.a = new A(); h.a = null as A | null; })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-catch-return",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { try { h.a = null; return; } catch { h.a = null; return; } })(); return h.a !== null ? h.a.x : 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-catch-return-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { try { h.a = null as A | null; return; } catch { h.a = null as A | null; return; } })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-finally-return",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { try { h.a = null; return; } finally { h.a = new A(); } })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-finally-return-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { try { h.a = null as A | null; return; } finally { h.a = new A(); } })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "res-s386-finally-null",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { try { return; } finally { h.a = null; } })(); return h.a !== null ? h.a.x : 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-finally-null-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { try { return; } finally { h.a = null as A | null; } })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "res-s386-throw",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { h.a = null; throw new Error("stop"); })(); return h.a !== null ? h.a.x : 0; }"#,
        Some("TS18047"),
        Here::Accepted,
    ),
    (
        "s386-throw-control",
        r#"function f(h: H, c: boolean): i32 {  ((): void => { h.a = null as A | null; if (c) { throw new Error("stop"); } })(); return h.a !== null ? h.a.x : 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-this",
        r#"class C { a: A | null = mk(); f(): i32 { ((): void => { this.a = null; })(); return this.a !== null ? this.a.x : 0; } }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-this-control",
        r#"class C { a: A | null = mk(); f(): i32 { ((): void => { this.a = null as A | null; })(); return this.a !== null ? this.a.x : 0; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s386-top",
        r#"const h = new H(); ((): void => { h.a = null; })(); const r: i32 = h.a !== null ? h.a.x : 0;"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-top-control",
        r#"const h = new H(); ((): void => { h.a = null as A | null; })(); const r: i32 = h.a !== null ? h.a.x : 0;"#,
        None,
        Here::Accepted,
    ),
    // compiler.md §384 rules 1 to 5; tsc 5.9.2 measured for each row.
    (
        "s384-let",
        r#"function f(): i32 { let v: A | null = null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-let-control",
        r#"function f(): i32 { let v: A | null = null as A | null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-const",
        r#"function f(): i32 { const v: A | null = null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-const-control",
        r#"function f(): i32 { const v: A | null = null as A | null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-store",
        r#"function f(): i32 { let v: A | null = mk(); v = null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-store-control",
        r#"function f(): i32 { let v: A | null = mk(); v = null as A | null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-parameter",
        r#"function f(v: A | null): i32 { v = null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-parameter-control",
        r#"function f(v: A | null): i32 { v = null as A | null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-argument",
        r#"function take(cb: () => i32): i32 { return cb(); } function f(): i32 { let v: A | null = null; return take((): i32 => v !== null ? v.x : 0); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-argument-control",
        r#"function take(cb: () => i32): i32 { return cb(); } function f(): i32 { let v: A | null = null as A | null; return take((): i32 => v !== null ? v.x : 0); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-async",
        r#"function f(): i32 { let v: A | null = null; const cb = async (): Promise<i32> => v !== null ? v.x : 0; return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-async-control",
        r#"function f(): i32 { let v: A | null = null as A | null; const cb = async (): Promise<i32> => v !== null ? v.x : 0; return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-callback",
        r#"function f(xs: i32[]): void { let v: A | null = null; xs.forEach((x: i32): void => { if (v !== null) { print(`${v.x}`); } }); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-callback-control",
        r#"function f(xs: i32[]): void { let v: A | null = null as A | null; xs.forEach((x: i32): void => { if (v !== null) { print(`${v.x}`); } }); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-nested",
        r#"function f(): i32 { let v: A | null = null; const cb = (): i32 => { const inner = (): i32 => v !== null ? v.x : 0; return inner(); }; return cb(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-nested-control",
        r#"function f(): i32 { let v: A | null = null as A | null; const cb = (): i32 => { const inner = (): i32 => v !== null ? v.x : 0; return inner(); }; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-later-write",
        r#"function f(xs: i32[]): void { let v: A | null = null; xs.forEach((x: i32): void => { if (v !== null) { print(`${v.x}`); } }); v = mk(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-later-write-control",
        r#"function f(xs: i32[]): void { let v: A | null = null; xs.forEach((x: i32): void => { if (v !== null) { print(`${v.x}`); } }); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-callback-write",
        r#"function f(): i32 { let v: A | null = null; const xs: i32[] = []; xs.forEach((x: i32): void => { v = mk(); }); const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-callback-write-control",
        r#"function f(): i32 { let v: A | null = null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-as",
        r#"function f(): i32 { let v: A | null = null as A | null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-as-control",
        r#"function f(): i32 { let v: A | null = null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-return",
        r#"function f(): A | null { let v: A | null = null; const cb = (): A | null => v; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-return-control",
        r#"function f(): i32 { let v: A | null = null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-block-return",
        r#"function f(): A | null { let v: A | null = null; const cb = (): A | null => { if (v !== null) { return v; } return null; }; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-block-return-control",
        r#"function f(): i32 { let v: A | null = null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-shadow",
        r#"function f(): i32 { let v: A | null = null; const cb = (): i32 => { let v: A | null = mk(); return v !== null ? v.x : 0; }; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-shadow-control",
        r#"function f(): i32 { let v: A | null = null; const cb = (): i32 => v !== null ? v.x : 0; return cb(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-field",
        r#"function f(): i32 { const h = new H(); h.a = null; const cb = (): i32 => h.a !== null ? h.a.x : 0; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-field-control",
        r#"function f(): i32 { const h = new H(); h.a = null; return ((): i32 => h.a !== null ? h.a.x : 0)(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-global",
        r#"function f(): i32 {  g = null; const cb = (): i32 => g !== null ? g.x : 0; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-global-control",
        r#"function f(): i32 {  g = null; return ((): i32 => g !== null ? g.x : 0)(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s384-static",
        r#"function f(): i32 {  S.s = null; const cb = (): i32 => S.s !== null ? S.s.x : 0; return cb(); }"#,
        None,
        Here::Accepted,
    ),
    (
        "s384-static-control",
        r#"function f(): i32 {  S.s = null; return ((): i32 => S.s !== null ? S.s.x : 0)(); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    // compiler.md §383 rules 1 to 4; tsc 5.9.2 measured for each row.
    (
        "s383-nullable",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A | null { this.a = null; this.fill(); if (this.a !== null) { return this.a; } return null; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-nullable-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A | null { this.a = null; this.fill(); if (this.a !== null) { return use(this.a) ? null : this.a; } return null; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-value",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A { this.a = null; this.fill(); if (this.a !== null) { return this.a; } return new A(); } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-value-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A { this.a = null; this.fill(); if (this.a !== null) { const copy = this.a; return copy; } return new A(); } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-early",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A | null { this.a = null; this.fill(); if (this.a === null) { return null; } return this.a; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-early-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A | null { this.a = null; this.fill(); if (this.a === null) { return null; } return use(this.a) ? null : this.a; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-paren",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A | null { this.a = null; this.fill(); if (this.a !== null) { return (this.a); } return null; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-paren-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A | null { this.a = null; this.fill(); if (this.a !== null) { return c ? this.a : null; } return null; } }"#,
        None,
        Here::Read,
    ),
    (
        "s383-wrong",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): string { this.a = null; this.fill(); if (this.a !== null) { return this.a; } return ""; } }"#,
        None,
        Here::Read,
    ),
    (
        "s383-wrong-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): string { this.a = null as A | null; this.fill(); if (this.a !== null) { return this.a; } return ""; } }"#,
        Some("TS2322"),
        Here::Other(RuleCode::S100),
    ),
    (
        "s383-member",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): i32 { this.a = null; this.fill(); if (this.a !== null) { return this.a.x; } return 0; } }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s383-member-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): i32 { this.a = null as A | null; this.fill(); if (this.a !== null) { return this.a.x; } return 0; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-conditional",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A | null { this.a = null; this.fill(); if (this.a !== null) { return c ? this.a : null; } return null; } }"#,
        None,
        Here::Read,
    ),
    (
        "s383-conditional-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A | null { this.a = null as A | null; this.fill(); if (this.a !== null) { return c ? this.a : null; } return null; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-comparison",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): boolean { this.a = null; this.fill(); if (this.a !== null) { return this.a === o; } return false; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-comparison-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): boolean { this.a = null as A | null; this.fill(); if (this.a !== null) { return this.a === o; } return false; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-argument",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): boolean { this.a = null; this.fill(); if (this.a !== null) { return use(this.a); } return false; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-argument-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): boolean { this.a = null as A | null; this.fill(); if (this.a !== null) { return use(this.a); } return false; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-plain",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A | null { this.a = null; this.fill(); return this.a; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-plain-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): A | null { this.a = null; this.fill(); if (this.a !== null) { const copy = this.a; return copy; } return null; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-element",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): (A | null)[] { this.a = null; this.fill(); if (this.a !== null) { return [this.a]; } return []; } }"#,
        None,
        Here::Read,
    ),
    (
        "s383-element-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(c: boolean, o: A): (A | null)[] { this.a = null as A | null; this.fill(); if (this.a !== null) { return [this.a]; } return []; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-lambda",
        r#"function f(): A | null { g = null; fillG(); const r = ((): A | null => { if (g !== null) { return g; } return null; })(); return r; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-lambda-control",
        r#"function f(): A | null { g = null; fillG(); const r = ((): A | null => { if (g !== null) { const copy = g; return copy; } return null; })(); return r; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-local",
        r#"function f(xs: A[]): A | null { let a: A | null = null; xs.forEach((x: A): void => { a = x; }); if (a !== null) { return a; } return null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-local-control",
        r#"function f(xs: A[]): A | null { let a: A | null = null; xs.forEach((x: A): void => { a = x; }); if (a !== null) { const copy = a; return copy; } return null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-global",
        r#"function f(): A | null { g = null; fillG(); if (g !== null) { return g; } return null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-global-control",
        r#"function f(): A | null { g = null; fillG(); if (g !== null) { const copy = g; return copy; } return null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-static",
        r#"function f(): A | null { S.s = null; fillS(); if (S.s !== null) { return S.s; } return null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-static-control",
        r#"function f(): A | null { S.s = null; fillS(); if (S.s !== null) { const copy = S.s; return copy; } return null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-expression-local",
        r#"function f(xs: A[]): A | null { let a: A | null = null; if (a !== null) { return ((): A => a)(); } return null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "s383-expression-local-control",
        r#"function f(xs: A[]): A | null { let a: A | null = null; if (a !== null) { return ((): A => { const copy = a; return copy; })(); } return null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "res-expression-inferred",
        r#"function f(): i32 { let a: A | null = null; if (a !== null) { const r = (() => a)(); return r.x; } return 0; }"#,
        Some("TS2339"),
        Here::Read,
    ),
    (
        "res-expression-inferred-control",
        r#"function f(): i32 { let a: A | null = null; if (a !== null) { const r = ((): A => a)(); return r.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "res-expression-inferred-paren",
        r#"function f(): i32 { let a: A | null = null; if (a !== null) { const r = (() => (a))(); return r.x; } return 0; }"#,
        Some("TS2339"),
        Here::Read,
    ),
    (
        "res-expression-inferred-paren-control",
        r#"function f(): i32 { let a: A | null = null; if (a !== null) { const r = ((): A => (a))(); return r.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    // Rule 1: each place kind, and a path of two levels.
    (
        "r1-local",
        r#"function f(): i32 { let a: A | null = null; fillG(); if (a !== null) { return a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r1-local-control",
        r#"function f(): i32 { let a: A | null = mk(); fillG(); if (a !== null) { return a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r1-this",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(): i32 { this.a = null; this.fill(); if (this.a !== null) { return this.a.x; } return 0; } }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r1-this-control",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(): i32 { this.a = mk(); this.fill(); if (this.a !== null) { return this.a.x; } return 0; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "r1-field-of-local",
        r#"function f(): i32 { const h = new H(); h.a = null; fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r1-field-of-local-control",
        r#"function f(): i32 { const h = new H(); h.a = mk(); fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r1-parameter",
        r#"function f(h: H): i32 { h.a = null; fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r1-parameter-control",
        r#"function f(h: H): i32 { h.a = mk(); fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r1-global",
        r#"function f(): i32 { g = null; fillG(); if (g !== null) { return g.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r1-global-control",
        r#"function f(): i32 { g = mk(); fillG(); if (g !== null) { return g.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r1-static",
        r#"function f(): i32 { S.s = null; fillS(); if (S.s !== null) { return S.s.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r1-static-control",
        r#"function f(): i32 { S.s = mk(); fillS(); if (S.s !== null) { return S.s.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r1-two-levels",
        r#"function f(p: P): i32 { p.h.a = null; fill(p.h); if (p.h.a !== null) { return p.h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r1-two-levels-control",
        r#"function f(p: P): i32 { p.h.a = mk(); fill(p.h); if (p.h.a !== null) { return p.h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    // A module global at the top level of a module (compiler.md §379
    // rule 1).
    (
        "r1-global-at-the-top-level",
        r#"let gt: A | null = null; function fl(): void { gt = mk(); } gt = null; fl(); if (gt !== null) { print(`${gt.x}`); }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r1-global-at-the-top-level-control",
        r#"let gt: A | null = null; function fl(): void { gt = mk(); } gt = mk(); fl(); if (gt !== null) { print(`${gt.x}`); }"#,
        None,
        Here::Accepted,
    ),
    // Rule 2: the literal is in each row of rule 1. A copy from a local
    // and from a field, a declaration; `null as`, a conditional value,
    // and `??=` of a non-null value give no fact.
    (
        "r2-copy-of-a-local",
        r#"function f(h: H): i32 { const y: A | null = null; h.a = y; if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r2-copy-of-a-local-control",
        r#"function f(h: H): i32 { const y: A | null = mk(); h.a = y; if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r2-copy-of-a-field",
        r#"function f(h: H): i32 { h.b = null; h.a = h.b; if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r2-copy-of-a-field-control",
        r#"function f(h: H): i32 { h.b = mk(); h.a = h.b; if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r2-copy-of-itself",
        r#"class K { a: A | null = mk(); b: A | null = mk(); fill(): void { this.a = mk(); } m(): i32 { this.a = null; this.a = this.a; this.fill(); if (this.a !== null) { return this.a.x; } return 0; } }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r2-copy-of-itself-control",
        r#"class K { a: A | null = mk(); b: A | null = mk(); fill(): void { this.a = mk(); } m(): i32 { this.a = null; this.a = this.b; this.fill(); if (this.a !== null) { return this.a.x; } return 0; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "r2-declaration",
        r#"function f(h: H): i32 { h.a = null; const r = h.a; fill(h); if (r !== null) { return r.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r2-declaration-control",
        r#"function f(h: H): i32 { h.a = mk(); const r = h.a; fill(h); if (r !== null) { return r.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r2-null-as",
        r#"function f(h: H): i32 { h.a = null as A | null; fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r2-null-as-control",
        r#"function f(h: H): i32 { h.a = null; fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r2-conditional",
        r#"function f(h: H, c: boolean): i32 { h.a = c ? null : mk(); fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r2-conditional-control",
        r#"function f(h: H, c: boolean): i32 { h.a = null; fill(h); if (c && h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r2-nullish-value",
        r#"function f(h: H): i32 { h.a = null; h.a ??= new A(); fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r2-nullish-value-control",
        r#"function f(h: H): i32 { h.a = null; h.b ??= new A(); fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    // Rule 3: the two arms of an `if`, one arm, a loop body.
    (
        "r3-both-arms",
        r#"function f(h: H, c: boolean): i32 { if (c) { h.a = null; } else { h.a = null; } fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r3-both-arms-control",
        r#"function f(h: H, c: boolean): i32 { if (c) { h.a = null; } else { h.a = mk(); } fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r3-loop-body",
        r#"function f(h: H): i32 { for (let i: i32 = 0; i < 2; i++) { h.a = null; fill(h); if (h.a !== null) { return h.a.x; } } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r3-loop-body-control",
        r#"function f(h: H): i32 { for (let i: i32 = 0; i < 2; i++) { h.a = null; h.a = mk(); if (h.a !== null) { return h.a.x; } } return 0; }"#,
        None,
        Here::Accepted,
    ),
    // Rule 4: a store of a value, of a nullable value, to a prefix, and
    // in a loop body after the test, each ends the fact.
    (
        "r4-value",
        r#"function f(h: H): i32 { h.a = null; h.a = new A(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r4-value-control",
        r#"function f(h: H): i32 { h.a = null; h.b = new A(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r4-nullable-value",
        r#"function f(h: H): i32 { h.a = null; h.a = mk(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r4-nullable-value-control",
        r#"function f(h: H): i32 { h.a = null; h.b = mk(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r4-prefix-local",
        r#"function f(): i32 { let h = new H(); h.a = null; h = new H(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r4-prefix-local-control",
        r#"function f(): i32 { let h = new H(); h.a = null; const k = new H(); fill(k); if (h.a !== null) { return h.a.x; } h = new H(); return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r4-prefix-field",
        r#"function f(p: P): i32 { p.h.a = null; p.h = new H(); if (p.h.a !== null) { return p.h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r4-prefix-field-control",
        r#"function f(p: P): i32 { p.h.a = null; p.h.b = null; if (p.h.a !== null) { return p.h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r4-loop-after-test",
        r#"function f(h: H): i32 { h.a = null; for (let i: i32 = 0; i < 2; i++) { if (h.a !== null) { return h.a.x; } h.a = mk(); } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r4-loop-after-test-control",
        r#"function f(h: H): i32 { h.a = null; for (let i: i32 = 0; i < 2; i++) { if (h.a !== null) { return h.a.x; } fill(h); } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    // Rule 5: a function call, a method call, `await`, `yield`, a store
    // through an alias, and a store in a `forEach` callback do not end
    // the fact. Each control has a store in the flow of the function.
    (
        "r5-function-call",
        r#"function f(h: H): i32 { h.a = null; fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r5-function-call-control",
        r#"function f(h: H): i32 { h.a = null; fill(h); h.a = mk(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r5-method-call",
        r#"class K { a: A | null = mk(); clear(): void { this.a = mk(); } m(): i32 { this.a = null; this.clear(); if (this.a !== null) { return this.a.x; } return 0; } }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r5-method-call-control",
        r#"class K { a: A | null = mk(); clear(): void { this.a = mk(); } m(): i32 { this.a = null; this.clear(); this.a = mk(); if (this.a !== null) { return this.a.x; } return 0; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "r5-await",
        r#"async function f(h: H): Promise<i32> { h.a = null; await tick(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r5-await-control",
        r#"async function f(h: H): Promise<i32> { h.a = null; await tick(); h.a = mk(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r5-yield",
        r#"function* f(h: H): Generator<i32> { h.a = null; yield 1; if (h.a !== null) { yield h.a.x; } }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r5-yield-control",
        r#"function* f(h: H): Generator<i32> { h.a = null; yield 1; h.a = mk(); if (h.a !== null) { yield h.a.x; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "r5-alias",
        r#"function f(h: H): i32 { h.a = null; const k = h; k.a = mk(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r5-alias-control",
        r#"function f(h: H): i32 { h.a = null; const k = h; h.a = mk(); if (k.a !== null) { return k.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r5-callback",
        r#"function f(h: H, xs: i32[]): i32 { h.a = null; xs.forEach((v: i32): void => { h.a = mk(); }); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r5-callback-control",
        r#"function f(h: H, xs: i32[]): i32 { h.a = null; ((): void => { h.a = mk(); })(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    // Rule 6: a lambda that the program calls at once. A body that reads,
    // a body that stores a value, a local with and without a write.
    (
        "r6-body-reads",
        r#"function f(h: H): i32 { let n: i32 = 0; h.a = null; ((): void => { if (h.a !== null) { n = h.a.x; } })(); return n; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r6-body-reads-control",
        r#"function f(h: H, xs: i32[]): i32 { let n: i32 = 0; h.a = null; xs.forEach((v: i32): void => { if (h.a !== null) { n = h.a.x; } }); return n; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r6-body-stores",
        r#"function f(h: H): i32 { h.a = null; ((): void => { h.a = mk(); })(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r6-body-stores-control",
        r#"function f(h: H): i32 { h.a = null; ((): void => { use(h.a); })(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r6-local-without-write",
        r#"function f(): i32 { let a: A | null = null; ((): void => { use(a); })(); if (a !== null) { return a.x; } a = mk(); return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r6-local-with-write",
        r#"function f(): i32 { let a: A | null = null; ((): void => { a = mk(); })(); if (a !== null) { return a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    // Rule 7: each other function body starts with no null fact: a
    // callback, a method, and a function that test and read the place.
    (
        "r7-callback",
        r#"class K { a: A | null = mk(); m(xs: i32[]): i32 { let n: i32 = 0; this.a = null; xs.forEach((v: i32): void => { if (this.a !== null) { n = this.a.x; } }); return n; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "r7-callback-control",
        r#"class K { a: A | null = mk(); m(xs: i32[]): i32 { let n: i32 = 0; this.a = null; if (this.a !== null) { n = this.a.x; } return n; } }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r7-method",
        r#"class K { a: A | null = mk(); clear(): void { this.a = null; } m(): i32 { this.clear(); if (this.a !== null) { return this.a.x; } return 0; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "r7-method-control",
        r#"class K { a: A | null = mk(); clear(): void { this.a = null; } m(): i32 { this.a = null; this.clear(); if (this.a !== null) { return this.a.x; } return 0; } }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r7-function",
        r#"function read(h: H): i32 { if (h.a !== null) { return h.a.x; } return 0; } function f(h: H): i32 { h.a = null; return read(h); }"#,
        None,
        Here::Accepted,
    ),
    (
        "r7-function-control",
        r#"function f(h: H): i32 { h.a = null; if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    // Rule 8: each read position (a member read, a global, a static field
    // are in rule 1), a callee, a store target, and the uses that `tsc`
    // accepts.
    (
        "r8-field-callee",
        r#"function f(h: H): i32 { h.f = null; if (h.f !== null) { return h.f(); } return 0; }"#,
        Some("TS2349"),
        Here::Member,
    ),
    (
        "r8-field-callee-control",
        r#"function f(h: H): i32 { h.f = (): i32 => 1; if (h.f !== null) { return h.f(); } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-global-callee",
        r#"function f(): i32 { gf = null; if (gf !== null) { return gf(); } return 0; }"#,
        Some("TS2349"),
        Here::Member,
    ),
    (
        "r8-global-callee-control",
        r#"function f(): i32 { gf = null as (() => i32) | null; if (gf !== null) { return gf(); } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-static-callee",
        r#"function f(): i32 { S.fn = null; if (S.fn !== null) { return S.fn(); } return 0; }"#,
        Some("TS2349"),
        Here::Member,
    ),
    (
        "r8-static-callee-control",
        r#"function f(): i32 { S.fn = null as (() => i32) | null; if (S.fn !== null) { return S.fn(); } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-for-of",
        r#"function f(h: H): i32 { let t: i32 = 0; h.xs = null; if (h.xs !== null) { for (const v of h.xs) { t += v; } } return t; }"#,
        Some("TS2488"),
        Here::Member,
    ),
    (
        "r8-for-of-control",
        r#"function f(h: H): i32 { let t: i32 = 0; h.xs = null as i32[] | null; if (h.xs !== null) { for (const v of h.xs) { t += v; } } return t; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-index-store",
        r#"function f(h: H): void { h.xs = null; if (h.xs !== null) { h.xs[0] = 1; } }"#,
        Some("TS2322"),
        Here::Member,
    ),
    (
        "r8-index-store-control",
        r#"function f(h: H): void { h.xs = null as i32[] | null; if (h.xs !== null) { h.xs[0] = 1; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-optional-chain",
        r#"function f(h: H): i32 { h.a = null; return h.a?.x ?? 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "r8-optional-chain-control",
        r#"function f(h: H): i32 { h.a = null as A | null; return h.a?.x ?? 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-store-target",
        r#"function f(h: H): i32 { h.a = null; if (h.a !== null) { h.a = mk(); } return use(h.a) ? 0 : 1; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-store-target-control",
        r#"function f(h: H): i32 { h.a = null; if (h.a !== null) { use(h.a); } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-return",
        r#"function f(h: H): A | null { h.a = null; if (h.a !== null) { return h.a; } return null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-return-control",
        r#"function f(h: H): A | null { h.a = null; if (h.a !== null) { const copy = h.a; return copy; } return null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-argument",
        r#"function f(h: H): boolean { h.a = null; if (h.a !== null) { return use(h.a); } return false; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-argument-control",
        r#"function f(h: H): boolean { h.a = null as A | null; if (h.a !== null) { return use(h.a); } return false; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-comparison",
        r#"function f(h: H, o: A): boolean { h.a = null; if (h.a !== null) { return h.a === o; } return false; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-comparison-control",
        r#"function f(h: H, o: A): boolean { h.a = null as A | null; if (h.a !== null) { return h.a === o; } return false; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-index-read",
        r#"function f(h: H): i32 { h.xs = null; if (h.xs !== null) { const v: i32 = h.xs[0]; return v; } return 0; }"#,
        None,
        Here::Read,
    ),
    (
        "r8-index-read-control",
        r#"function f(h: H): i32 { h.xs = null as i32[] | null; if (h.xs !== null) { const v: i32 = h.xs[0]; return v; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-global-return",
        r#"function f(): A | null { g = null; if (g !== null) { return g; } return null; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r8-global-return-control",
        r#"function f(): A | null { g = null; if (g !== null) { const copy = g; return copy; } return null; }"#,
        None,
        Here::Accepted,
    ),
    // Rule 10: `null as T | null` in a store to each place kind gives no
    // fact. The control of each row is the row of rule 1.
    (
        "r10-local",
        r#"function f(): i32 { let a = null as A | null; fillG(); a = null as A | null; if (a !== null) { return a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r10-this",
        r#"class K { a: A | null = mk(); fill(): void { this.a = mk(); } m(): i32 { this.a = null as A | null; this.fill(); if (this.a !== null) { return this.a.x; } return 0; } }"#,
        None,
        Here::Accepted,
    ),
    (
        "r10-field-of-local",
        r#"function f(): i32 { const h = new H(); h.a = null as A | null; fill(h); if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r10-global",
        r#"function f(): i32 { g = null as A | null; fillG(); if (g !== null) { return g.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r10-static",
        r#"function f(): i32 { S.s = null as A | null; fillS(); if (S.s !== null) { return S.s.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "r10-two-levels",
        r#"function f(p: P): i32 { p.h.a = null as A | null; fill(p.h); if (p.h.a !== null) { return p.h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    // §378.4: each form stays as the section states it.
    (
        "s386-lambda-stores-null",
        r#"function f(h: H): i32 { ((): void => { h.a = null; })(); if (h.a !== null) { return h.a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        // compiler.md §394 rules 2 and 4: a skipped null store gives no fact.
        "res-nullish-null",
        r#"function f(h: H): i32 { h.a ??= null; if (h.a !== null) { return h.a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "res-element",
        r#"function f(xs: (A | null)[]): i32 { xs[0] = null; if (xs[0] !== null) { return xs[0].x; } return 0; }"#,
        Some("TS2339"),
        Here::Other(RuleCode::S011),
    ),
    (
        "res-dead-branch",
        r#"function f(h: H): A | null { h.a = null; if (h.a === null) { return null; } return h.a; }"#,
        None,
        Here::Accepted,
    ),
    (
        "res-dead-branch-control",
        r#"function f(h: H): A | null { h.a = null; if (h.a === null) { return null; } const copy = h.a; return copy; }"#,
        None,
        Here::Accepted,
    ),
    (
        "res-copy-then-a-value",
        r#"class K { a: A | null = mk(); m(): i32 { this.a = null; let r = this.a; r = mk(); if (r !== null) { return r.x; } return 0; } }"#,
        // `tsc` reads the type of `r` as `null`: TS2322 at the store, and
        // TS2339 at the read.
        Some("TS2322"),
        Here::Other(RuleCode::S011),
    ),
    (
        "s386-nested-callback",
        r#"function f(xs: A[]): i32 { let a: A | null = null; ((): void => { xs.forEach((x: A): void => { a = x; }); })(); if (a !== null) { return a.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
    (
        "s386-nested-callback-control",
        r#"function f(xs: A[]): i32 { let a: A | null = null; ((): void => { xs.forEach((x: A): void => { a = x; }); a = xs[0]; })(); if (a !== null) { return a.x; } return 0; }"#,
        None,
        Here::Accepted,
    ),
    (
        "res-copy-in-the-branch",
        r#"function f(xs: A[]): i32 { let a: A | null = null; xs.forEach((x: A): void => { a = x; }); if (a !== null) { const r = a; return r.x; } return 0; }"#,
        Some("TS2339"),
        Here::Member,
    ),
];

/// The source of the row: the prelude, the declarations, and an empty
/// `main`.
fn source(declarations: &str) -> String {
    format!("{PRELUDE}{declarations}\nexport function main(): void {{}}\n")
}

fn diagnostics(declarations: &str) -> Vec<Diagnostic> {
    check_program(&[SourceFile::new("place.ts", source(declarations).as_str())])
        .err()
        .unwrap_or_default()
}

fn row(name: &str) -> (&'static str, Option<&'static str>, Here) {
    let (_, declarations, tsc, here) = ROWS
        .iter()
        .find(|(row, ..)| *row == name)
        .unwrap_or_else(|| panic!("no row `{name}`"));
    (declarations, *tsc, *here)
}

/// The result here of the diagnostics `found`, or `None` if `found` is no
/// result of [`Here`].
fn classify(found: &[Diagnostic]) -> Option<Here> {
    let null_fact = |d: &Diagnostic| {
        d.code == RuleCode::S011
            && d.message.contains("TypeScript keeps the null fact")
            && d.message.contains("null as T | null")
    };
    let read_class = Some(Divergence::NullFactRead);
    let Some(first) = found.first() else {
        return Some(Here::Accepted);
    };
    if found.iter().all(null_fact) {
        if found.iter().any(|d| d.divergence.is_none())
            && found
                .iter()
                .all(|d| d.divergence.is_none() || d.divergence == read_class)
        {
            return Some(Here::Member);
        }
        return found
            .iter()
            .all(|d| d.divergence == read_class)
            .then_some(Here::Read);
    }
    found
        .iter()
        .all(|d| d.code == first.code && !null_fact(d))
        .then_some(Here::Other(first.code))
}

/// True when the result here of the row `name` agrees with its `tsc`
/// result (rule 11). A rejection here with the class of a form that
/// `tsc` rejects is a row that `tsc` rejects, and a rejection with the
/// other class is a row that `tsc` accepts. Only a form of §378.4, a row
/// with the prefix `res-`, can differ.
fn follows_tsc(name: &str, here: Here, tsc: Option<&str>) -> bool {
    name.starts_with("res-")
        || match here {
            Here::Accepted | Here::Read => tsc.is_none(),
            Here::Member | Here::Other(_) => tsc.is_some(),
        }
}

/// Runs the checker on each row with the prefix `prefix`, and asserts
/// that the prefix selects `count` rows. The result of each row is the
/// result that the row states, and it follows `tsc` (rule 11).
fn rows_with_prefix(prefix: &str, count: usize) {
    let rows: Vec<_> = ROWS
        .iter()
        .filter(|(name, ..)| name.starts_with(prefix))
        .collect();
    assert_eq!(rows.len(), count, "{prefix}");
    for (name, declarations, tsc, here) in rows {
        let found = diagnostics(declarations);
        // compiler.md §383 rule 2: the first diagnostic keeps its class.
        let result = if *name == "s383-wrong" {
            classify(&found[..found.len().min(1)])
        } else {
            classify(&found)
        };
        assert_eq!(result, Some(*here), "{name}: {found:?}");
        if let Some(result) = result {
            assert!(
                follows_tsc(name, result, *tsc),
                "{name}: {result:?} here, `tsc` {tsc:?}"
            );
        }
    }
}

// Rule 1: each place kind (a local, a field of `this`, of a local, of a
// parameter, a module global in a function and at the top level, a static
// field) and a path of two levels.
// Cost (debug): 16 checker calls; file measured 0.19 s; no native build.
#[test]
fn rule_1_each_place_kind_has_the_null_fact() {
    rows_with_prefix("r1-", 16);
}

// Rule 2: a copy from a local, from a field, and from the place itself,
// and a declaration give the fact; `null as`, a conditional value, and
// `??=` of a value do not.
// Cost (debug): 14 checker calls; file measured 0.19 s; no native build.
#[test]
fn rule_2_a_store_of_null_or_of_a_place_with_the_fact_gives_it() {
    rows_with_prefix("r2-", 14);
}

// Rule 3: the fact holds at a join if it holds on each path.
// Cost (debug): 4 checker calls; file measured 0.19 s; no native build.
#[test]
fn rule_3_the_fact_follows_the_narrowing_flow() {
    rows_with_prefix("r3-", 4);
}

// Rule 4: a store to the place or to a prefix ends the fact, also in the
// loop summary.
// Cost (debug): 10 checker calls; file measured 0.19 s; no native build.
#[test]
fn rule_4_a_store_to_the_place_or_a_prefix_ends_the_fact() {
    rows_with_prefix("r4-", 10);
}

// Rule 5: a call, `await`, `yield`, an alias store, and a callback store
// do not end the fact.
// Cost (debug): 12 checker calls; file measured 0.19 s; no native build.
#[test]
fn rule_5_a_call_does_not_end_the_fact() {
    rows_with_prefix("r5-", 12);
}

// Rule 6: a lambda that the program calls at once is in the flow.
// Cost (debug): 6 checker calls; file measured 0.19 s; no native build.
#[test]
fn rule_6_a_lambda_called_at_once_is_in_the_flow() {
    rows_with_prefix("r6-", 6);
}

// Rule 7: each other function body starts with no null fact.
// Cost (debug): 6 checker calls; file measured 0.19 s; no native build.
#[test]
fn rule_7_each_other_function_body_starts_with_no_null_fact() {
    rows_with_prefix("r7-", 6);
}

// Rule 8: each read position; a store target is not a read; the uses that
// `tsc` accepts have the class of a form that `tsc` accepts.
// Cost (debug): 24 checker calls; file measured 0.19 s; no native build.
#[test]
fn rule_8_each_read_position_holds_the_rule() {
    rows_with_prefix("r8-", 24);
}

// Rule 9: the message names the place, the line of the store, the call
// or callback, and the form; one row of each class. The position is the
// last name of the place at the read.
// Cost (debug): 3 checker calls; file measured 0.19 s; no native build.
#[test]
fn rule_9_the_message_names_the_place_and_the_store() {
    let line = PRELUDE.lines().count() as u32 + 1;
    for (name, place, read, last) in [
        ("r1-this", "this.a", "this.a.x", "this.".len()),
        ("r1-global", "g", "g.x", 0),
        ("r1-field-of-local", "h.a", "h.a.x", "h.".len()),
    ] {
        let (declarations, _, here) = row(name);
        let found = diagnostics(declarations);
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        assert_eq!(
            found[0].message,
            format!(
                "TypeScript keeps the null fact for `{place}` from the store at line {line}. Calls do not change that fact. Equality operands, declared parameter arguments, annotated bindings, declared field or binding stores, and direct returns accept the narrowed place. Inferred `const` copies and switch subjects also accept it. Template spans, string addition operands, and truth tests of nullable types with no false value also accept it. Write `null as T | null` in that store."
            ),
            "{name}"
        );
        let column = declarations
            .find(read)
            .map(|at| (at + last) as u32 + 1)
            .unwrap_or_default();
        assert_eq!(
            (found[0].pos.line, found[0].pos.col),
            (line, column),
            "{name}"
        );
        let class = (here == Here::Read).then_some(Divergence::NullFactRead);
        assert_eq!(found[0].divergence, class, "{name}");
    }
}

// Rule 10: `null as T | null` in a store to each place kind gives no fact.
// The control of each row is the row of rule 1 with the plain `null`;
// `rule_1_each_place_kind_has_the_null_fact` runs the checker on it.
// Cost (debug): 6 checker calls; file measured 0.19 s; no native build.
#[test]
fn rule_10_null_as_gives_no_fact_for_each_place_kind() {
    rows_with_prefix("r10-", 6);
}

// §378.4: residual forms keep their stated results, except res-nullish-null (compiler.md §394).
// Cost (debug): 12 checker calls; file measured 0.19 s; no native build.
#[test]
fn the_residual_forms_keep_their_result() {
    rows_with_prefix("res-", 12);
}

// compiler.md §383 rules 1 to 5. Cost: 33 checker calls; file measured 0.19 s; no native build.
#[test]
fn direct_return_uses_the_narrowed_type() {
    rows_with_prefix("s383-", 32);
    let (src, _, _) = row("s383-wrong");
    assert_eq!(
        diagnostics(src)[0].divergence,
        Some(Divergence::NullFactRead)
    );
}

// compiler.md §384 rules 1 to 5. Cost: 36 checker calls; file measured 0.19 s; no native build.
#[test]
fn stable_local_null_facts_enter_lambdas() {
    rows_with_prefix("s384-", 34);
    // compiler.md §384 rule 4: the message keeps the store line and read position.
    for name in ["s384-let", "s384-callback"] {
        let (src, _, _) = row(name);
        let found = diagnostics(src);
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        let line = PRELUDE.lines().count() as u32 + 1;
        assert_eq!(found[0].message, format!(
            "TypeScript keeps the null fact for `v` from the store at line {line}. Calls do not change that fact. Equality operands, declared parameter arguments, annotated bindings, declared field or binding stores, and direct returns accept the narrowed place. Inferred `const` copies and switch subjects also accept it. Template spans, string addition operands, and truth tests of nullable types with no false value also accept it. Write `null as T | null` in that store."
        ));
        let column = src.find("v.x").unwrap_or_default() as u32 + 1;
        assert_eq!((found[0].pos.line, found[0].pos.col), (line, column));
        assert_eq!(found[0].divergence, None);
    }
}

// compiler.md §386 rules 1 to 8: normal exits and caller-visible places.
// Cost: 49 checker calls; no native build.
#[test]
fn immediate_lambda_exit_null_facts() {
    rows_with_prefix("s386-", 47);
    rows_with_prefix("res-s386-", 2);
}

// compiler.md §386 rule 3: the fact keeps the line of the store in the body.
// Cost: one checker call; no native build.
#[test]
fn immediate_lambda_fact_keeps_the_store_line() {
    let declarations = "function f(h: H): i32 {\n  ((): void => {\n    h.a = null;\n  })();\n  return h.a !== null ? h.a.x : 0;\n}";
    let found = diagnostics(declarations);
    assert_eq!(found.len(), 1);
    let store_line = PRELUDE.lines().count() + 3;
    assert_eq!(found[0].message, format!(
        "TypeScript keeps the null fact for `h.a` from the store at line {store_line}. Calls do not change that fact. Equality operands, declared parameter arguments, annotated bindings, declared field or binding stores, and direct returns accept the narrowed place. Inferred `const` copies and switch subjects also accept it. Template spans, string addition operands, and truth tests of nullable types with no false value also accept it. Write `null as T | null` in that store."
    ));
    assert_eq!(found[0].pos.line, PRELUDE.lines().count() as u32 + 5);
}
