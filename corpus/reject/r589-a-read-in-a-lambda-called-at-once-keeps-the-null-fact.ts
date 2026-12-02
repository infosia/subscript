// corpus: reject/r589-a-read-in-a-lambda-called-at-once-keeps-the-null-fact
// purpose: A lambda that the program calls at once and that only reads a local does not end the null fact of the local.
// exercises: nullable-reference, narrowing-flow, lambda, capture
// questions: compiler.md §378 rules 6, 8, and 9, collisions.md C7
// tsc: rejects TS2339
// expected-error: S011 at line 22, TypeScript reads `a` as `null` here, after the store of `null` at line 17, and a call or a callback does not change that; write `null as T | null` in that store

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
