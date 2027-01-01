// corpus: accept/a643-undefined-inferred-call
// purpose: Pins undefined annotations and token arguments across inferred call contexts (§455.1 rules 5a and 10).
// exercises: undefined, generic inference, contextual calls
// questions: compiler.md §455
// tsc: accepts
// js-comparable: yes
class A { x: i32 = 1; }
function gu(b: boolean): A | undefined { return b ? new A() : undefined; }
function gs(b: boolean): string | undefined { return b ? "a" : undefined; }
function must<T>(a: T | undefined): T {
  if (a === undefined) { throw new Error("none"); }
  return a;
}
function pick<T>(a: T | undefined, b: T): T { return a ?? b; }
function ret(): string { return pick(gs(true), "b"); }
function take(a: string): void { print(a); }
class H { q<T>(a: T, b: T | undefined): T { return a; } }
class Box<T> { constructor(public v: T | undefined) {} }
class Nd<T> { constructor(public v: T, public next: Nd<T> | undefined) {} }
function or2<T>(a: T[], b: T | undefined): T[] { return a; }
class Pair<T> { constructor(public a: T | undefined, public b: T) {} }
export function main(): void {
  const t: A = must(gu(true)); print(`${t.x}`);
  const u = must(gu(true)); print(`${u.x}`);
  print(`${must<A>(gu(true)).x}`);
  print(pick(gs(true), "b"));
  const s: string = pick(gs(true), "b"); print(s);
  print(ret()); take(pick(gs(true), "b"));
  print(true ? pick(gs(true), "b") : "c");
  const b: Box<string> = new Box(gs(true)); print(b.v ?? "none");
  const a: A = pick(new A(), new A()); print(`${a.x}`);
  const n = new Nd("a", undefined); print(n.v);
  print(`${pick(undefined, new A()).x}`);
  print(`${or2([new A()], undefined).length}`);
  print(new H().q("a", undefined));
  const p = new Pair(undefined, new A()); print(`${p.b.x}`);
}
