// corpus: reject/r632-a-never-value-in-an-expression
// purpose: compiler.md §402 rule 3 rejects a member read of never.
// exercises: narrowing, never-value
// questions: compiler.md §402 rules 1 to 4, collisions.md C7
// tsc: rejects TS2339
// expected-error: S011 at line 13
class A { x: i32 = 7; }
class H { a: A | null = null; }
function fill(h: H): void { h.a = new A(); }
function id<T>(v: T): T { return v; }
function f(h: H, c: boolean, o: A): i32 {
  h.a = null; fill(h);
  if (h.a !== null) { let v: A | null = o; v = h.a; if (v !== null) { return v.x; } }
  return 0;
}
export function main(): void { print(`${f(new H(), true, new A())}`); }
