// corpus: reject/r576-read-after-a-store-in-a-callback
// purpose: A store in a callback does not assign a `let` with no initializer for the code after the call.
// exercises: capture, definite-assignment, array-callback
// questions: compiler.md §374 rule 9, collisions.md C5
// tsc: rejects TS2454
// expected-error: S100 at line 14, local `x` is read before assignment

export function main(): void {
  const xs: i32[] = [1, 2];
  let x: i32;
  xs.forEach((v: i32): void => {
    x = v;
  });
  print(`${x}`);
}
