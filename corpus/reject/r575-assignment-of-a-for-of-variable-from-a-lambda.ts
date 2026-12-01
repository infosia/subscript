// corpus: reject/r575-assignment-of-a-for-of-variable-from-a-lambda
// purpose: A staying lambda cannot assign the variable of a `for…of`.
// exercises: capture, for-of, array-callback
// questions: compiler.md §374 rule 10, collisions.md C5
// tsc: rejects TS2454
// expected-error: S009 at line 12, lambda captures `k`, the variable of a `for…of`, which the function assigns at line 12; a lambda captures a `for…of` variable only by value

export function main(): void {
  const xs: i32[] = [10, 20];
  for (let k of [1, 2]) {
    xs.forEach((x: i32): void => {
      k += x;
    });
    print(`${k}`);
  }
}
