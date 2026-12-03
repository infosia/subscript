// corpus: reject/r610-a-generic-call-of-a-never-read
// purpose: An inferred generic argument keeps the never type.
// exercises: nullable-reference, narrowing-flow, generic-function
// questions: compiler.md §395 rule 2, collisions.md C7
// tsc: accepts
// expected-error: S011 at line 13
class A { x: i32 = 7; }
class H { a: A | null = null; }
function fill(h: H): void { h.a = new A(); }
function id<T>(v: T): T { return v; }
function f(h: H): i32 {
  h.a = null; fill(h);
  if (h.a !== null) { id(h.a); }
  return 0;
}
export function main(): void { print(`${f(new H())}`); }
