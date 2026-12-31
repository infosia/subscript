// corpus: reject/r749-logical-null-fact-test-source
// purpose: A null fact from an earlier test; a null test in && precedes a member read.
// exercises: null, narrowing, logical
// questions: compiler.md §452, §378 rule 8; C7
// tsc: rejects TS2339
// expected-error: S011
class A { x: i32 = 7; }
export function main(): void {
  const xs: A[] = [new A()];
  let a: A | null = xs.length > 0 ? new A() : null;
  if (a !== null) {
    return;
  }
  if (a !== null && a.x > 0) {}
}
