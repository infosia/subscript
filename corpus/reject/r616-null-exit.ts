// corpus: reject/r616-null-exit
// purpose: The normal exit gives the caller its null fact.
// exercises: lambda, narrowing, finally
// questions: compiler.md §397
// tsc: rejects TS2339; js-comparable: no
// expected-error: S011 at line 11
class A { x: i32 = 7; }
class H { a: A | null = new A(); }
function f(h: H): i32 {
  ((): i32 => { try { return 1; } finally { h.a = null; } })();
  if (h.a !== null) { return h.a.x; }
  return 0;
}
export function main(): void { print(`${f(new H())}`); }
