// corpus: reject/r594-a-lambda-keeps-the-null-fact-of-a-stable-local
// purpose: A lambda keeps the null fact of a stable local.
// exercises: nullable-reference, narrowing-flow, lambda, capture
// questions: compiler.md §384 rules 1 and 4, collisions.md C7
// tsc: rejects TS2339
// expected-error: S011 at line 12, TypeScript keeps the null fact for `v` from the store at line 11. Calls do not change that fact. Equality operands, declared parameter arguments, annotated bindings, declared field or binding stores, and direct returns accept the narrowed place. Write `null as T | null` in that store.

class A { x: i32 = 1; }

export function main(): void {
  let v: A | null = null;
  const cb = (): i32 => v !== null ? v.x : 0;
  print(`${cb()}`);
}
