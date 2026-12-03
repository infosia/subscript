// corpus: reject/r578-member-read-after-a-store-in-a-callback
// purpose: TypeScript reads a local that holds `null` as `null` after a callback that stores to it.
// exercises: capture, nullable-reference, narrowing-flow, array-callback
// questions: compiler.md §374 rules 16 and 17, collisions.md C7
// tsc: rejects TS2339
// expected-error: S011 at line 18, TypeScript keeps the null fact for `a`

class A {
  x: i32 = 1;
}

function first(xs: i32[]): i32 {
  let a: A | null = null;
  xs.forEach((v: i32): void => {
    a = new A();
  });
  if (a !== null) {
    return a.x;
  }
  return 0;
}

export function main(): void {
  print(`${first([1])}`);
}
