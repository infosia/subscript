// corpus: reject/r583-a-capture-of-a-binding-that-one-path-assigns
// purpose: A capture by value is a read at the lambda, so a `let` with no initializer that one path assigns has no value there.
// exercises: capture, lambda, definite-assignment
// questions: compiler.md §376 rule 11
// tsc: accepts
// expected-error: S100 at line 13, local `x` is read before assignment

function f(c: boolean): i32 {
  let x: i32;
  if (c) {
    x = 1;
  }
  const g = (): i32 => x;
  return g();
}

export function main(): void {
  print(`${f(true)}`);
}
