// corpus: accept/a541-a-read-that-tsc-types-as-never
// purpose: A never read meets a declared type.
// exercises: nullable-reference, narrowing-flow, class-field
// questions: compiler.md §395 rules 1 to 3
// tsc: accepts; js-comparable: yes
class A { x: i32 = 7; }
class H { a: A | null = null; }
function fill(h: H): void { h.a = new A(); }
function take(a: A): i32 { return a.x; }
function test(h: H, k: H, o: A): void {
  h.a = null; fill(h);
  if (h.a !== null) { print(`${h.a === o}`); }
  if (h.a !== null) { print(`${o === h.a}`); }
  if (h.a !== null) { print(`${h.a !== o}`); }
  if (h.a !== null) { print(`${h.a == o}`); }
  if (h.a !== null) { print(`${h.a != o}`); }
  if (h.a !== null) { if (h.a === o) { print("same"); } else { print("different"); } }
  if (h.a !== null) { print(`${take(h.a)}`); }
  if (h.a !== null) { const v: A = h.a; print(`${v.x}`); }
  if (h.a !== null) { const xs: A[] = []; xs.push(h.a); print(`${xs[0].x}`); }
  if (h.a !== null) { k.a = h.a; print(`${takeStored(k)}`); }
}
function takeStored(k: H): i32 { if (k.a !== null) { return k.a.x; } return 0; }
export function main(): void { test(new H(), new H(), new A()); }
