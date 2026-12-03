// corpus: accept/a540-a-skipped-right-operand
// purpose: A skipped operand gives no null fact.
// exercises: null, assignment, optional-call
// questions: compiler.md §394 rules 1 to 4
// tsc: accepts; js-comparable: yes
class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
class R { m(a: A | null): void {} }
function f0(run: boolean): i32 {
 const h = new H();
 const other: A | null = run ? null : new A();
 const r: R | null = run ? new R() : null;
 h.b = run;
 h.n = run ? null : new A();
 h.a = new A();
 other ?? (h.a = null);
 return h.a !== null ? h.a.x : 0;
}
function f1(run: boolean): i32 {
 const h = new H();
 const other: A | null = run ? null : new A();
 const r: R | null = run ? new R() : null;
 h.b = run;
 h.n = run ? null : new A();
 h.a = new A();
 const z = other ?? (h.a = null);
 return h.a !== null ? h.a.x : 0;
}
function f2(run: boolean): i32 {
 const h = new H();
 const other: A | null = run ? null : new A();
 const r: R | null = run ? new R() : null;
 h.b = run;
 h.n = run ? null : new A();
 h.a = new A();
 h.b &&= ((h.a = null) === null);
 return h.a !== null ? h.a.x : 0;
}
function f3(run: boolean): i32 {
 const h = new H();
 const other: A | null = run ? null : new A();
 const r: R | null = run ? new R() : null;
 h.b = !run;
 h.n = run ? null : new A();
 h.a = new A();
 h.b ||= ((h.a = null) === null);
 return h.a !== null ? h.a.x : 0;
}
function f4(run: boolean): i32 {
 const h = new H();
 const other: A | null = run ? null : new A();
 const r: R | null = run ? new R() : null;
 h.b = run;
 h.n = run ? null : new A();
 h.a = new A();
 h.n ??= (h.a = null);
 return h.a !== null ? h.a.x : 0;
}
function f5(run: boolean): i32 {
 const h = new H();
 const other: A | null = run ? null : new A();
 const r: R | null = run ? new R() : null;
 h.b = run;
 h.n = run ? null : new A();
 h.a = new A();
 r?.m(h.a = null);
 return h.a !== null ? h.a.x : 0;
}
export function main(): void {
 print(`0 ${f0(true)} ${f0(false)}`);
 print(`1 ${f1(true)} ${f1(false)}`);
 print(`2 ${f2(true)} ${f2(false)}`);
 print(`3 ${f3(true)} ${f3(false)}`);
 print(`4 ${f4(true)} ${f4(false)}`);
 print(`5 ${f5(true)} ${f5(false)}`);
}
