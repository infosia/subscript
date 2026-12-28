// corpus: accept/a576-alias-null-assignment-value
// purpose: Check null assignment values at alias places.
// exercises: assignment, nullable-alias, conditional, lambda
// questions: compiler.md §431
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
class H { f: A | null = "x"; g: A | null = "y"; }
function s(v: A | null): string { return v === null ? "N" : v; }
function f1(c: boolean): string { let p: A | null = c ? "x" : null; let q: A | null = c ? "y" : null; q = p = null; return s(p) + s(q); }
function f2(c: boolean): string { let p: A | null = c ? "x" : null; const q: A | null = (p = null); return s(p) + s(q); }
function f3(d: H): string { d.f = d.g = null; return s(d.f) + s(d.g); }
function f4(c: boolean): string { let p: A | null = null; let q: A | null = null; q = p = c ? "y" : null; return s(p) + s(q); }
function f5(c: boolean): string { let p: A | null = c ? "x" : null; return s(p = null); }
function f6(c: boolean): A | null { let p: A | null = c ? "x" : null; return p = null; }
function f7(c: boolean): string { let p: A | null = c ? "x" : null; const a: (string)[] = [s(p = null)]; return a[0]; }
function f8(c: boolean): string { let p: A | null = c ? "x" : null; let q: A | null = c ? "x" : null; q = (p ??= null); return s(q); }
let moduleValue: A | null = null;
class Static { static value: A | null = null; }
function extra(c: boolean): void {
 let p: A | null = c ? "x" : null;
 let q: A | null = c ? "y" : null;
 moduleValue = Static.value = q = p = null;
 print(s(moduleValue) + s(Static.value) + s(q) + s(p));
 q = c ? null : null; print(s(q));
 const f = (): A | null => p = null;
 print(s(f()));
}
export function main(): void { wireMain(); extra(true); print(f1(true)); print(f2(true)); print(f3(new H())); print(f4(true)); print(f5(true)); print(s(f6(true))); print(f7(true)); print(f8(true)); }

type W = CEnum<{ x: 3; y: 0; }>;
class WH { f: W | null = "x"; g: W | null = "y"; }
function ws(v: W | null): string { return v === null ? "N" : v; }
function wf1(c: boolean): string { let p: W | null = c ? "x" : null; let q: W | null = c ? "y" : null; q = p = null; return ws(p) + ws(q); }
function wf2(c: boolean): string { let p: W | null = c ? "x" : null; const q: W | null = (p = null); return ws(p) + ws(q); }
function wf3(d: WH): string { d.f = d.g = null; return ws(d.f) + ws(d.g); }
function wf4(c: boolean): string { let p: W | null = null; let q: W | null = null; q = p = c ? "y" : null; return ws(p) + ws(q); }
function wf5(c: boolean): string { let p: W | null = c ? "x" : null; return ws(p = null); }
function wf6(c: boolean): W | null { let p: W | null = c ? "x" : null; return p = null; }
function wf7(c: boolean): string { let p: W | null = c ? "x" : null; const a: (string)[] = [ws(p = null)]; return a[0]; }
function wf8(c: boolean): string { let p: W | null = c ? "x" : null; let q: W | null = c ? "x" : null; q = (p ??= null); return ws(q); }
let wmoduleValue: W | null = null;
class wStatic { static value: W | null = null; }
function wextra(c: boolean): void {
 let p: W | null = c ? "x" : null;
 let q: W | null = c ? "y" : null;
 wmoduleValue = wStatic.value = q = p = null;
 print(ws(wmoduleValue) + ws(wStatic.value) + ws(q) + ws(p));
 q = c ? null : null; print(ws(q));
 const f = (): W | null => p = null;
 print(ws(f()));
}
function wireMain(): void { wextra(true); print(wf1(true)); print(wf2(true)); print(wf3(new WH())); print(wf4(true)); print(wf5(true)); print(ws(wf6(true))); print(wf7(true)); print(wf8(true)); }
