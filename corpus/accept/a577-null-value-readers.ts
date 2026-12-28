// corpus: accept/a577-null-value-readers
// purpose: Check null values at each reader.
// exercises: assignment, nullable-alias, conditional, lambda
// questions: compiler.md §431
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
type B = "x" | "y";
type W = CEnum<{ x: 3; y: 0; }>;
class C { value: string = "live"; }
function show(v: C | null): void { print(v === null ? "N" : v.value); }
function getNull(): null { print("effect"); return null; }

function test0_0(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; let out: A | null = "x"; out = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test0_1(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: A | null = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }
class H0_2 { f: A | null = "x"; }
function test0_2(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const h = new H0_2(); h.f = p = getNull(); const out: A | null = h.f; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test0_3(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (v: A | null): A | null => v; const out: A | null = take(p = getNull()); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test0_4(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (): A | null => { return p = getNull(); }; const out: A | null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test0_5(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = () => p = getNull(); const out: A | null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test0_9(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: A | null = flag ? (p = getNull()) : null; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test0_10(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: A | null = null; const out: A | null = null; print((p = getNull()) === other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test0_11(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: A | null = null; const out: A | null = null; print((p = getNull()) !== other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test1_0(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; let out: B | null = "x"; out = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test1_1(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: B | null = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }
class H1_2 { f: B | null = "x"; }
function test1_2(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const h = new H1_2(); h.f = p = getNull(); const out: B | null = h.f; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test1_3(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (v: B | null): B | null => v; const out: B | null = take(p = getNull()); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test1_4(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (): B | null => { return p = getNull(); }; const out: B | null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test1_5(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = () => p = getNull(); const out: B | null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test1_9(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: B | null = flag ? (p = getNull()) : null; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test1_10(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: B | null = null; const out: B | null = null; print((p = getNull()) === other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test1_11(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: B | null = null; const out: B | null = null; print((p = getNull()) !== other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test2_0(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; let out: W | null = "x"; out = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test2_1(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: W | null = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }
class H2_2 { f: W | null = "x"; }
function test2_2(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const h = new H2_2(); h.f = p = getNull(); const out: W | null = h.f; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test2_3(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (v: W | null): W | null => v; const out: W | null = take(p = getNull()); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test2_4(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (): W | null => { return p = getNull(); }; const out: W | null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test2_5(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = () => p = getNull(); const out: W | null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test2_9(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: W | null = flag ? (p = getNull()) : null; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test2_10(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: W | null = null; const out: W | null = null; print((p = getNull()) === other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test2_11(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: W | null = null; const out: W | null = null; print((p = getNull()) !== other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test3_0(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; let out: C | null = new C(); out = p = getNull(); show(out); print(p === null ? "N" : "live"); }

function test3_1(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: C | null = p = getNull(); show(out); print(p === null ? "N" : "live"); }
class H3_2 { f: C | null = new C(); }
function test3_2(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const h = new H3_2(); h.f = p = getNull(); const out: C | null = h.f; show(out); print(p === null ? "N" : "live"); }

function test3_3(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (v: C | null): C | null => v; const out: C | null = take(p = getNull()); show(out); print(p === null ? "N" : "live"); }

function test3_4(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (): C | null => { return p = getNull(); }; const out: C | null = take(); show(out); print(p === null ? "N" : "live"); }

function test3_5(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = () => p = getNull(); const out: C | null = take(); show(out); print(p === null ? "N" : "live"); }

function test3_6(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (C | null)[] = [p = getNull()]; const out: C | null = a[0]; show(out); print(p === null ? "N" : "live"); }

function test3_7(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (C | null)[] = [new C()]; a[0] = p = getNull(); const out: C | null = a[0]; show(out); print(p === null ? "N" : "live"); }

function test3_8(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (C | null)[] = [new C()]; a.push(p = getNull()); const out: C | null = a[1]; show(out); print(p === null ? "N" : "live"); }

function test3_9(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: C | null = flag ? (p = getNull()) : null; show(out); print(p === null ? "N" : "live"); }

function test3_10(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: C | null = new C(); const out: C | null = new C(); print((p = getNull()) === other ? "yes" : "no"); show(out); print(p === null ? "N" : "live"); }

function test3_11(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: C | null = new C(); const out: C | null = new C(); print((p = getNull()) !== other ? "yes" : "no"); show(out); print(p === null ? "N" : "live"); }

function test4_0(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; let out: string | null = "live"; out = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test4_1(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: string | null = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }
class H4_2 { f: string | null = "live"; }
function test4_2(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const h = new H4_2(); h.f = p = getNull(); const out: string | null = h.f; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test4_3(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (v: string | null): string | null => v; const out: string | null = take(p = getNull()); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test4_4(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (): string | null => { return p = getNull(); }; const out: string | null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test4_5(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = () => p = getNull(); const out: string | null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test4_6(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (string | null)[] = [p = getNull()]; const out: string | null = a[0]; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test4_7(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (string | null)[] = ["live"]; a[0] = p = getNull(); const out: string | null = a[0]; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test4_8(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (string | null)[] = ["live"]; a.push(p = getNull()); const out: string | null = a[1]; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test4_9(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: string | null = flag ? (p = getNull()) : null; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test4_10(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: string | null = "live"; const out: string | null = "live"; print((p = getNull()) === other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test4_11(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: string | null = "live"; const out: string | null = "live"; print((p = getNull()) !== other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test5_0(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; let out: i32[] | null = [1]; out = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test5_1(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: i32[] | null = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }
class H5_2 { f: i32[] | null = [1]; }
function test5_2(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const h = new H5_2(); h.f = p = getNull(); const out: i32[] | null = h.f; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test5_3(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (v: i32[] | null): i32[] | null => v; const out: i32[] | null = take(p = getNull()); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test5_4(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (): i32[] | null => { return p = getNull(); }; const out: i32[] | null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test5_5(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = () => p = getNull(); const out: i32[] | null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test5_6(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (i32[] | null)[] = [p = getNull()]; const out: i32[] | null = a[0]; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test5_7(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (i32[] | null)[] = [[1]]; a[0] = p = getNull(); const out: i32[] | null = a[0]; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test5_8(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (i32[] | null)[] = [[1]]; a.push(p = getNull()); const out: i32[] | null = a[1]; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test5_9(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: i32[] | null = flag ? (p = getNull()) : null; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test5_10(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: i32[] | null = [1]; const out: i32[] | null = [1]; print((p = getNull()) === other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test5_11(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: i32[] | null = [1]; const out: i32[] | null = [1]; print((p = getNull()) !== other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test6_0(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; let out: null = null; out = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test6_1(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: null = p = getNull(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }
class H6_2 { f: null = null; }
function test6_2(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const h = new H6_2(); h.f = p = getNull(); const out: null = h.f; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test6_3(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (v: null): null => v; const out: null = take(p = getNull()); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test6_4(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = (): null => { return p = getNull(); }; const out: null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test6_5(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const take = () => p = getNull(); const out: null = take(); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test6_6(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (null)[] = [p = getNull()]; const out: null = a[0]; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test6_7(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (null)[] = [null]; a[0] = p = getNull(); const out: null = a[0]; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test6_8(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const a: (null)[] = [null]; a.push(p = getNull()); const out: null = a[1]; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test6_9(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const out: null = flag ? (p = getNull()) : null; print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test6_10(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: null = null; const out: null = null; print((p = getNull()) === other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }

function test6_11(flag: boolean): void { let p: A | null = flag ? "x" : null; const n: null = null; const other: null = null; const out: null = null; print((p = getNull()) !== other ? "yes" : "no"); print(out === null ? "N" : "live"); print(p === null ? "N" : "live"); }
function neighbours(flag: boolean): void {
 let p: A | null = flag ? "x" : null;
 let w: W | null = flag ? "y" : null;
 let b: B | null = flag ? "x" : null;
 b = p = w = getNull();
 print(b === null ? "N" : "live"); print(p === null ? "N" : "live"); print(w === null ? "N" : "live");
 w = p = b = getNull();
 print(w === null ? "N" : "live"); print(p === null ? "N" : "live"); print(b === null ? "N" : "live");
 let c: C | null = flag ? new C() : null;
 let n: null = null;
 c = n = p = getNull(); show(c); print(n === null ? "N" : "live"); print(p === null ? "N" : "live");
 let f: (() => void) | null = (): void => {}; f = p = getNull(); print(f === null ? "N" : "live"); print(p === null ? "N" : "live");
 let m: Map<string, i32> | null = new Map<string, i32>(); m = p = getNull(); print(m === null ? "N" : "live"); print(p === null ? "N" : "live");
 let set: Set<string> | null = new Set<string>(); set = p = getNull(); print(set === null ? "N" : "live"); print(p === null ? "N" : "live");
}
export function main(): void { neighbours(true); test0_0(true);test0_1(true);test0_2(true);test0_3(true);test0_4(true);test0_5(true);test0_9(true);test0_10(true);test0_11(true);test1_0(true);test1_1(true);test1_2(true);test1_3(true);test1_4(true);test1_5(true);test1_9(true);test1_10(true);test1_11(true);test2_0(true);test2_1(true);test2_2(true);test2_3(true);test2_4(true);test2_5(true);test2_9(true);test2_10(true);test2_11(true);test3_0(true);test3_1(true);test3_2(true);test3_3(true);test3_4(true);test3_5(true);test3_6(true);test3_7(true);test3_8(true);test3_9(true);test3_10(true);test3_11(true);test4_0(true);test4_1(true);test4_2(true);test4_3(true);test4_4(true);test4_5(true);test4_6(true);test4_7(true);test4_8(true);test4_9(true);test4_10(true);test4_11(true);test5_0(true);test5_1(true);test5_2(true);test5_3(true);test5_4(true);test5_5(true);test5_6(true);test5_7(true);test5_8(true);test5_9(true);test5_10(true);test5_11(true);test6_0(true);test6_1(true);test6_2(true);test6_3(true);test6_4(true);test6_5(true);test6_6(true);test6_7(true);test6_8(true);test6_9(true);test6_10(true);test6_11(true); }
