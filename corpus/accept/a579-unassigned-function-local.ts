// corpus: accept/a579-unassigned-function-local
// purpose: Check unassigned function locals at escape positions.
// exercises: lambda, assignment, capture
// questions: compiler.md §431
// tsc: accepts; js-comparable: yes
// pin: S009 (Red).
function zero(): i32 { return 0; }
class H { g: () => i32 = zero; }
let global: () => i32 = (): i32 => 0;
function test00ret(b: boolean): () => i32 { let f: () => i32; if (b) f = (): i32 => 1; else f = (): i32 => 2; return f; }
function test00field(b: boolean): void { let f: () => i32; if (b) f = (): i32 => 1; else f = (): i32 => 2; const h = new H(); h.g = f; print(`${h.g()}`); }
function test00push1(b: boolean): void { let f: () => i32; if (b) f = (): i32 => 1; else f = (): i32 => 2; const a: (() => i32)[] = []; a.push(f); print(`${a[0]()}`); }
function test00push2(b: boolean): void { let f: () => i32; if (b) f = (): i32 => 1; else f = (): i32 => 2; const a: (() => i32)[] = []; a.push(f, f); print(`${a[0]()}`); print(`${a[1]()}`); }
function test00global(b: boolean): void { let f: () => i32; if (b) f = (): i32 => 1; else f = (): i32 => 2; global = f; print(`${global()}`); }
function test01ret(b: boolean): () => i32 { let f: () => i32 = (): i32 => 1; if (b) f = (): i32 => 1; else f = (): i32 => 2; return f; }
function test01field(b: boolean): void { let f: () => i32 = (): i32 => 1; if (b) f = (): i32 => 1; else f = (): i32 => 2; const h = new H(); h.g = f; print(`${h.g()}`); }
function test01push1(b: boolean): void { let f: () => i32 = (): i32 => 1; if (b) f = (): i32 => 1; else f = (): i32 => 2; const a: (() => i32)[] = []; a.push(f); print(`${a[0]()}`); }
function test01push2(b: boolean): void { let f: () => i32 = (): i32 => 1; if (b) f = (): i32 => 1; else f = (): i32 => 2; const a: (() => i32)[] = []; a.push(f, f); print(`${a[0]()}`); print(`${a[1]()}`); }
function test01global(b: boolean): void { let f: () => i32 = (): i32 => 1; if (b) f = (): i32 => 1; else f = (): i32 => 2; global = f; print(`${global()}`); }
function test10ret(b: boolean): void { const n: i32 = 7; const inner = (): () => i32 => { let f: () => i32; if (b) f = (): i32 => n; else f = (): i32 => n + 1; return f; }; print(`${inner()()}`); }
function test10field(b: boolean): void { const n: i32 = 7; const inner = (): void => { let f: () => i32; if (b) f = (): i32 => n; else f = (): i32 => n + 1; const h = new H(); h.g = f; print(`${h.g()}`); }; inner(); }
function test10push1(b: boolean): void { const n: i32 = 7; const inner = (): void => { let f: () => i32; if (b) f = (): i32 => n; else f = (): i32 => n + 1; const a: (() => i32)[] = []; a.push(f); print(`${a[0]()}`); }; inner(); }
function test10push2(b: boolean): void { const n: i32 = 7; const inner = (): void => { let f: () => i32; if (b) f = (): i32 => n; else f = (): i32 => n + 1; const a: (() => i32)[] = []; a.push(f, f); print(`${a[0]()}`); print(`${a[1]()}`); }; inner(); }
function test10global(b: boolean): void { const n: i32 = 7; const inner = (): void => { let f: () => i32; if (b) f = (): i32 => n; else f = (): i32 => n + 1; global = f; print(`${global()}`); }; inner(); }
function test11ret(b: boolean): void { const n: i32 = 7; const inner = (): () => i32 => { let f: () => i32 = (): i32 => n; if (b) f = (): i32 => n; else f = (): i32 => n + 1; return f; }; print(`${inner()()}`); }
function test11field(b: boolean): void { const n: i32 = 7; const inner = (): void => { let f: () => i32 = (): i32 => n; if (b) f = (): i32 => n; else f = (): i32 => n + 1; const h = new H(); h.g = f; print(`${h.g()}`); }; inner(); }
function test11push1(b: boolean): void { const n: i32 = 7; const inner = (): void => { let f: () => i32 = (): i32 => n; if (b) f = (): i32 => n; else f = (): i32 => n + 1; const a: (() => i32)[] = []; a.push(f); print(`${a[0]()}`); }; inner(); }
function test11push2(b: boolean): void { const n: i32 = 7; const inner = (): void => { let f: () => i32 = (): i32 => n; if (b) f = (): i32 => n; else f = (): i32 => n + 1; const a: (() => i32)[] = []; a.push(f, f); print(`${a[0]()}`); print(`${a[1]()}`); }; inner(); }
function test11global(b: boolean): void { const n: i32 = 7; const inner = (): void => { let f: () => i32 = (): i32 => n; if (b) f = (): i32 => n; else f = (): i32 => n + 1; global = f; print(`${global()}`); }; inner(); }
export function main(): void { print(`${test00ret(true)()}`);test00field(true);test00push1(true);test00push2(true);test00global(true);print(`${test01ret(true)()}`);test01field(true);test01push1(true);test01push2(true);test01global(true);test10ret(true);test10field(true);test10push1(true);test10push2(true);test10global(true);test11ret(true);test11field(true);test11push1(true);test11push2(true);test11global(true);print(`${test00ret(false)()}`);test00field(false);test00push1(false);test00push2(false);test00global(false);print(`${test01ret(false)()}`);test01field(false);test01push1(false);test01push2(false);test01global(false);test10ret(false);test10field(false);test10push1(false);test10push2(false);test10global(false);test11ret(false);test11field(false);test11push1(false);test11push2(false);test11global(false); }
