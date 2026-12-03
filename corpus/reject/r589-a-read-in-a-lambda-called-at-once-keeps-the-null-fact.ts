// corpus: reject/r589-a-read-in-a-lambda-called-at-once-keeps-the-null-fact
// purpose: A lambda that the program calls at once and that only reads a local does not end the null fact of the local.
// exercises: nullable-reference, narrowing-flow, lambda, capture
// questions: compiler.md §378 rules 6, 8, and 9, collisions.md C7
// tsc: rejects TS2339
// expected-error: S011 at line 22, TypeScript keeps the null fact for `a` from the store at line 17. Calls do not change that fact. Equality operands, declared parameter arguments, annotated bindings, declared field or binding stores, and direct returns accept the narrowed place. Write `null as T | null` in that store.

class A {
  x: i32 = 1;
}

function mk(): A | null {
  return new A();
}

export function main(): void {
  let a: A | null = null;
  ((): void => {
    print(`${a === null}`);
  })();
  if (a !== null) {
    print(`${a.x}`);
  }
  a = mk();
  print(`${a === null}`);
}
