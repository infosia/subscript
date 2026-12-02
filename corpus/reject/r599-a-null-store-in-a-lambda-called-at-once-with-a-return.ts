// corpus: reject/r599-a-null-store-in-a-lambda-called-at-once-with-a-return
// purpose: A null store at each normal exit of an immediate lambda gives the caller the null fact.
// exercises: nullable-reference, narrowing-flow, lambda
// questions: compiler.md §386 rules 1 and 3, collisions.md C7
// tsc: rejects TS2339
// expected-error: S011 at line 13, TypeScript reads `h.a` as `null` here, after the store of `null` at line 12, and a call or a callback does not change that; write `null as T | null` in that store

class A { x: i32 = 1; }
class H { a: A | null = new A(); }
export function main(): void {
  const h = new H();
  const r: i32 = ((): i32 => { h.a = null; return 1; })();
  print(`${h.a !== null ? h.a.x : 0}`);
}
