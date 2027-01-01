// corpus: accept/a640-never-truth-test
// purpose: Truth tests permit the tested never operand and retain its branch facts.
// exercises: null, undefined, narrowing, callback, truth
// questions: compiler.md §454 rules 1 to 8
// js-comparable: yes
// tsc: accepts
class A { x: i32 = 1; }
function use(a: A): void { print("A"); }
function k(): boolean { return true; }
function guarded(): void {
  let o: A | null = null;
  [new A()].forEach((v: A): void => { o = v; });
  if (!o) { return; }
  if (o) { use(o); }
  print(o ? "t" : "f");
  print(`${!o} ${!!o}`);
  o && use(o);
  if (o && k()) { use(o); }
  if (!o || k()) { use(o); }
  let i: i32 = 0;
  while (o && i < 1) { i++; }
  do { i++; } while (o && i < 2);
  for (; o && i < 3; i++) {}
  print(`${i}`);
}
class H {
  f: A | null = null;
  fill(): void { this.f = new A(); }
  go(): void { this.f = null; this.fill(); if (this.f !== null) { if (this.f) { use(this.f); } } }
}
let g: A | null = null;
function fill(): void { g = new A(); }
function globalTest(): void { g = null; fill(); if (g) { if (g) { use(g); } } }
export function main(): void {
  guarded(); new H().go(); globalTest();
  let a: A[] | undefined = undefined;
  [[new A()]].forEach((v: A[]): void => { a = v; });
  if (a !== undefined) { if ((a)) { print("array"); } }
  let f: (() => boolean) | null = null;
  [1].forEach((v: i32): void => { f = k; });
  if (f !== null) { if (f) { print("function"); } }
}
