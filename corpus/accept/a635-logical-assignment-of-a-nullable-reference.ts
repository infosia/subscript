// corpus: accept/a635-logical-assignment-of-a-nullable-reference
// purpose: Nullable reference logical assignments test and evaluate their place once.
// exercises: logical-assignment, narrowing, evaluation-order
// questions: compiler.md §449
// tsc: accepts; js-comparable: yes
class A {
  x: i32;
  constructor(x: i32) { this.x = x; }
}
class Link449 { nx: Link449 | null = null; }
class H {
  a: A | null = null;
  xs: i32[] | null = null;
  static a: A | null = null;
}
let made: i32 = 0;
let receivers: i32 = 0;
function mk(x: i32): A { made += 1; return new A(x); }
function pick(h: H): H { receivers += 1; return h; }
function param(a: A | null): void {
  a &&= mk(a.x + 1);
  a ||= mk(7);
  print(`${a.x}`);
  const present: A = (a ||= new A(70));
  const changed: A | null = (a &&= new A(71));
  print(`${present.x} ${changed?.x ?? -1}`);
}
function inc(x: i32): i32 { return x + 1; }
export function main(): void {
  let t: Link449 | null = new Link449();
  while (t !== null) { t &&= t.nx; }
  let a: A | null = null;
  a &&= mk(99);
  a ||= mk(1);
  a ||= mk(99);
  print(`${a.x} ${made}`);
  const v: A = (a ||= mk(99));
  const w: A | null = (a &&= mk(2));
  print(`${v.x} ${w?.x ?? -1}`);
  const h = new H();
  pick(h).a ||= mk(3);
  pick(h).a &&= mk(4);
  h.a &&= mk(h.a.x);
  print(`${h.a?.x ?? -1} ${receivers}`);
  H.a ||= mk(5);
  print(`${(H.a &&= mk(6))?.x ?? -1}`);
  const slots: (A | null)[] = [null];
  slots[0] ||= mk(8);
  print(`${(slots[0] &&= mk(9))?.x ?? -1}`);
  param(null);
  let xs: i32[] | null = null;
  xs ||= [1];
  print(`${(xs &&= [2, 3])?.length ?? -1}`);
  h.xs ||= [4];
  h.xs &&= [5];
  let m: Map<string, A> | null = null;
  m ||= new Map<string, A>();
  m &&= new Map<string, A>();
  m.set("a", new A(10));
  let got = m.get("a");
  got &&= mk(11);
  got ||= mk(99);
  print(`${got.x}`);
  let f: ((x: i32) => i32) | null = null;
  f ||= inc;
  f &&= inc;
  print(`${(h.a ||= new A(20)).x} ${(h.a &&= new A(21))?.x ?? -1}`);
  print(`${(xs ||= [8]).length} ${(xs &&= [9])?.length ?? -1}`);
  print(`${(m ||= new Map<string, A>()).size} ${(m &&= new Map<string, A>())?.size ?? -1}`);
  print(`${(f ||= inc)(12)}`);
  const fn: ((x: i32) => i32) | null = (f &&= inc);
  if (fn !== null) { print(`${fn(12)}`); }
  print(`${(got ||= new A(30)).x} ${(got &&= new A(31))?.x ?? -1}`);
  if (f !== null) { print(`${f(12)} ${made}`); }
}
