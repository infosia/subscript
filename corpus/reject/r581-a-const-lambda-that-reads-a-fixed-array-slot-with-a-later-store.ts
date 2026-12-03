// corpus: reject/r581-a-const-lambda-that-reads-a-fixed-array-slot-with-a-later-store
// purpose: The keep(...) argument captures fixed-array storage with a later store.
// exercises: capture, lambda, fixed-array, reference-class
// questions: compiler.md §375 rules 1, 2, 5, and 7, collisions.md C2 and C5
// tsc: accepts
// expected-error: S009 at line 17, lambda captures `a`, a value type with a store to its storage at line 18; the capture is a copy; write the lambda directly as the callback of a built-in such as `forEach`, use a `const` lambda that the function only calls, copy `a` into a `const` before the lambda if the lambda only reads it, or use a reference class

class Box {
  n: i32;
  constructor(n: i32) {
    this.n = n;
  }
}

export function main(): void {
  const a: FixedArray<Box, 2> = [new Box(1), new Box(2)];
  const g = (): i32 => a[0].n; keep(g);
  a[0] = new Box(7);
  print(`${g()}`);
}

function keep<T>(cb: T): T { return cb; }
