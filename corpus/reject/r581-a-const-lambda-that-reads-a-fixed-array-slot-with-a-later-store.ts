// corpus: reject/r581-a-const-lambda-that-reads-a-fixed-array-slot-with-a-later-store
// purpose: A lambda in a `const` cannot capture a FixedArray of a reference class that the function stores a slot of after the lambda, because the capture is a copy.
// exercises: capture, lambda, fixed-array, reference-class
// questions: compiler.md §375 rules 1, 2, 5, and 7, collisions.md C2 and C5
// tsc: accepts
// expected-error: S009 at line 17, lambda captures `a`, a value type with a store to its storage at line 18; the capture is a copy; write the lambda directly as the callback of a built-in such as `forEach`, copy `a` into a `const` before the lambda if the lambda only reads it, or use a reference class

class Box {
  n: i32;
  constructor(n: i32) {
    this.n = n;
  }
}

export function main(): void {
  const a: FixedArray<Box, 2> = [new Box(1), new Box(2)];
  const g = (): i32 => a[0].n;
  a[0] = new Box(7);
  print(`${g()}`);
}
