// corpus: reject/r584-a-member-read-in-a-lambda-in-the-block-of-the-write
// purpose: A lambda in the block that assigns a nullable binding starts without the fact of the binding, as in `tsc`.
// exercises: capture, lambda, narrowing, nullable-reference
// questions: compiler.md §376 rule 9, collisions.md C24
// tsc: rejects TS18047
// expected-error: S011 at line 19, may be null here

class A {
  x: i32;
  constructor(x: i32) {
    this.x = x;
  }
}

function f(c: boolean): i32 {
  let a: A | null = null;
  if (c) {
    a = new A(7);
    const g = (): i32 => a.x;
    return g();
  }
  return -1;
}

export function main(): void {
  print(`${f(true)}`);
}
