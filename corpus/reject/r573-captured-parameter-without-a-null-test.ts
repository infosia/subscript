// corpus: reject/r573-captured-parameter-without-a-null-test
// purpose: A lambda cannot read a field of a captured nullable parameter that no null test narrows.
// exercises: nullable-reference, narrowing-flow, parameter-capture
// questions: compiler.md §372 rule 1, collisions.md C7
// tsc: rejects TS18047
// expected-error: S011 at line 11, may be null here

class A { x: i32 = 1; }

function f(a: A | null): i32 {
  const g = (): i32 => a.x;
  return g();
}

export function main(): void {
  print(`${f(new A())}`);
}
