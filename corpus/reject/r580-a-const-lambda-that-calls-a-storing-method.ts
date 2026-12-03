// corpus: reject/r580-a-const-lambda-that-calls-a-storing-method
// purpose: A lambda in a `const` cannot capture a value class binding to call a method that stores through `this`, because the capture is a copy.
// exercises: capture, lambda, value-class, this
// questions: compiler.md §375 rules 3, 4, 5, and 7, collisions.md C2 and C5
// tsc: accepts
// expected-error: S009 at line 20, lambda captures `w`, a value type with a store to its storage at line 20; the capture is a copy; write the lambda directly as the callback of a built-in such as `forEach`, use a `const` lambda that the function only calls, copy `w` into a `const` before the lambda if the lambda only reads it, or use a reference class

@ValueType
class V {
  x: i32 = 0;

  bump(): void {
    this.x += 10;
  }
}

export function main(): void {
  const w = new V();
  const step = (): void => {
    w.bump();
  };
  keep(step); step();
  step();
  print(`${w.x}`);
}

function keep<T>(cb: T): T { return cb; }
