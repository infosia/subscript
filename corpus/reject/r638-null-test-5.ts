// corpus: reject/r638-null-test-5
// purpose: compiler.md §403 rule 1 gives the null fact at a test.
// exercises: narrowing, null-test
// questions: compiler.md §403 rules 1 to 3
// tsc: rejects TS2339
// expected-error: S011 at line 12
class A { x: i32 = 7; }
class H { a: A | null = null; }
function mk(): A | null { return null; }
function fill(h: H): void { h.a = new A(); }
export function main(): void {
  const h = new H(); h.a = mk(); if (h.a !== null) { return; } fill(h); if (h.a !== null) { print(`${h.a.x}`); }
}
