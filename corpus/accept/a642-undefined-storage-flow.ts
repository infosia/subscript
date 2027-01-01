// corpus: accept/a642-undefined-storage-flow
// purpose: Generic storage and undefined flow each print their result.
// exercises: undefined, fields, parameters, globals, narrowing
// questions: compiler.md §455
// js-comparable: yes
// tsc: accepts
class A { x: i32 = 7; }
function gu(): A | undefined { return undefined; }
let inferred = gu();
let global: A | undefined = undefined;
class Box<T> {
  f: T | undefined;
  constructor(public p: T | undefined, a: T | undefined, v: T) { a = v; this.f = a; }
  method(a: T | undefined, v: T): T | undefined { a = v; return a; }
}
function use<T>(a: T | undefined, v: T): T | undefined { a = v; return a; }
class H {
  f: A | undefined;
  inferred = gu();
  readonly r: A | undefined = new A();
  private p: A | undefined = undefined;
  m: Map<string, A> | undefined;
  lazy(): i32 {
    if (this.m === undefined) { this.m = new Map<string, A>(); }
    this.m.set("a", new A()); return this.m.size;
  }
  privateRead(): i32 { this.p = new A(); return read(this.p); }
}
function read(a: A | undefined): i32 { return a?.x ?? -1; }
function pass(a: A | undefined): A | undefined { return a; }
async function later(a: A | undefined): Promise<i32> { return read(a); }
export async function main(): Promise<void> {
  const bs = new Box<string>(undefined, undefined, "s");
  print(`${bs.f ?? "absent"}`);
  bs.f = "f"; print(`${bs.f}`); bs.p = "p"; print(`${bs.p}`);
  print(`${bs.method(undefined, "m") ?? "absent"}`);
  const ba = new Box<A>(undefined, undefined, new A());
  print(`${read(ba.f)}`);
  ba.f = new A(); print(`${read(ba.f)}`); ba.p = new A(); print(`${read(ba.p)}`);
  print(`${read(ba.method(undefined, new A()))}`);
  print(`${use<string>(undefined, "arg") ?? "absent"}`);
  print(`${read(use<A>(undefined, new A()))}`);
  const h = new H();
  print(`${read(h.f)}`); print(`${read(h.inferred)} ${read(inferred)}`);
  print(`${h.lazy()} ${h.lazy()}`);
  if (h.f) { print("present"); } else { print("absent"); }
  h.f ??= new A(); print(`${h.f?.x ?? -1}`);
  if (h.f) { print("present"); } else { print("absent"); }
  print(`${read(pass(h.f))}`);
  h.f = undefined; print(`${read(h.f)}`);
  const fill = (): void => { h.f = new A(); global = new A(); };
  fill(); print(`${read(h.f)} ${read(global)}`);
  print(`${read(h.r)} ${h.privateRead()}`);
  inferred = new A(); h.inferred = new A();
  print(`${read(inferred)} ${read(h.inferred)}`);
  print(`${await later(h.f)}`);
}
