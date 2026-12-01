// corpus: reject/r572-capture-of-an-assigned-parameter
// purpose: A lambda cannot capture a parameter that the function assigns after the lambda.
// exercises: capture, parameter-capture
// questions: compiler.md §371 rules 7 and 8, collisions.md C5
// tsc: accepts
// expected-error: S009, lambda captures `k`, which the function assigns at line 10

function counter(k: i32): () => i32 {
  const read = (): i32 => k;
  k += 1;
  return read;
}

export function main(): void {
  print(`${counter(1)()}`);
}
