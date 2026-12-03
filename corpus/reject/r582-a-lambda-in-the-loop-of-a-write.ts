// corpus: reject/r582-a-lambda-in-the-loop-of-a-write
// purpose: A lambda in a `const` cannot capture a binding that a write in the same loop assigns, because the write runs again after the lambda.
// exercises: capture, lambda, for-of
// questions: compiler.md §376 rules 4 and 8, collisions.md C5
// tsc: accepts
// expected-error: S009 at line 13, lambda captures `k`, which the function assigns at line 12; the write and the lambda are in one loop; write the lambda directly as the callback of a built-in such as `forEach`, use a `const` lambda that the function only calls, copy `k` into a `const`, or keep the value in a class field

export function main(): void {
  let k: i32 = 0;
  const fs: (() => i32)[] = [];
  for (const v of [1, 2, 3]) {
    k += v;
    fs.push((): i32 => k);
  }
  print(`${fs[0]()} ${fs[1]()} ${fs[2]()}`);
}
