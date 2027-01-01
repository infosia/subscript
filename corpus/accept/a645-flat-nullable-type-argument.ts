// corpus: accept/a645-flat-nullable-type-argument
// purpose: Flattens nullable bindings of generic type parameters.
// exercises: generics, nullable, contextual-inference
// questions: compiler.md §457
// js-comparable: yes
// tsc: accepts
class A { x: i32 = 7; }
class H { g: A | null = null; f: A | undefined = undefined; }
class Box<T> {
  f: T | null = null;
  constructor(public v: T | null) {}
  get(): T | null { return this.v; }
}
class Methods { echo<U>(u: U | null): U | null { return u; } }
function gu(): A | undefined { return new A(); }
function must<T>(a: T | undefined): T { if (a === undefined) throw new Error("absent"); return a; }
function takeu(a: A | undefined): void { print(`${a === undefined}`); if (a !== undefined) print(`${a.x}`); }
function gn(): A | null { return new A(); }
function mustn<T>(a: T | null): T { if (a === null) throw new Error("absent"); return a; }
function orn<T>(a: T | null, d: T): T { return a === null ? d : a; }
function first<T>(xs: T[]): T | null { return xs[0]; }
function take(a: A | null): void { print(`${a === null}`); if (a !== null) print(`${a.x}`); }
export function main(): void {
  const bu: A | undefined = must(gu()); takeu(bu);
  takeu(must(gu()));
  const hu = new H(); hu.f = must(gu()); takeu(hu.f);
  let cu: A | undefined = undefined; cu = must(gu()); takeu(cu);
  const b: A | null = mustn(gn()); take(b);
  const h = new H(); h.g = mustn(gn()); take(h.g);
  take(mustn(gn()));
  let c: A | null = null; c = mustn(gn()); take(c);
  const d: A | null = orn(gn(), new A()); take(d);
  take(mustn<A | null>(gn()));
  const box = new Box<A | null>(null); take(box.v); take(box.f); take(box.get());
  const present = new Box<A | null>(gn()); take(present.get());
  take(new Methods().echo<A | null>(gn())); take(new Methods().echo<A | null>(null));
  const xs: (A | null)[] = [gn(), null]; const e: A | null = first(xs); take(e);
  const ys: (A | null)[] = [null]; const f: A | null = first(ys); take(f);
}
