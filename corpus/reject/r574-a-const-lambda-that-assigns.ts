// corpus: reject/r574-a-const-lambda-that-assigns
// purpose: A lambda in a `const` that the function calls later cannot assign a binding of the function.
// exercises: capture, lambda
// questions: compiler.md §374 rules 1 and 11, collisions.md C5
// tsc: accepts
// expected-error: S009 at line 11, lambda captures `count`, which the function assigns at line 11; write the lambda directly as the callback of a built-in such as `forEach`, use a `const` lambda that the function only calls, copy `count` into a `const`, or keep the value in a class field

export function main(): void {
  let count: i32 = 0;
  const step = (): void => {
    count += 1;
  };
  keep(step); step();
  step();
  print(`${count}`);
}

function keep<T>(cb: T): T { return cb; }
