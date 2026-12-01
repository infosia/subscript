// corpus: reject/r577-null-store-in-a-callback-then-a-read
// purpose: A store of null in a callback ends the fact of the binding after the call.
// exercises: capture, nullable-reference, narrowing-flow, array-callback
// questions: compiler.md §374 rule 8, collisions.md C5
// tsc: accepts
// expected-error: S011 at line 18, may be null here

class A {
  x: i32 = 1;
}

export function main(): void {
  const xs: i32[] = [1];
  let a: A | null = new A();
  xs.forEach((): void => {
    a = null;
  });
  print(`${a.x}`);
}
