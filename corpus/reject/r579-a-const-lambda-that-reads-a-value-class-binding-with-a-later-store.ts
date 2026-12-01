// corpus: reject/r579-a-const-lambda-that-reads-a-value-class-binding-with-a-later-store
// purpose: A lambda in a `const` cannot capture a value class binding that the function stores to after the lambda, because the capture is a copy.
// exercises: capture, lambda, value-class
// questions: compiler.md §375 rules 5 and 7, collisions.md C2 and C5
// tsc: accepts
// expected-error: S009 at line 15, lambda captures `w`, a value type with a store to its storage at line 16; the capture is a copy; write the lambda directly as the callback of a built-in such as `forEach`, copy `w` into a `const` before the lambda if the lambda only reads it, or use a reference class

@ValueType
class V {
  x: i32 = 0;
}

export function main(): void {
  const w = new V();
  const g = (): i32 => w.x;
  w.x = 5;
  print(`${g()}`);
}
