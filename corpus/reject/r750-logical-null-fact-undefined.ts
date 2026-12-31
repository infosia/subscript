// corpus: reject/r750-logical-null-fact-undefined
// purpose: An undefined test in && after a callback write; the next operand reads a member.
// exercises: null, narrowing, logical
// questions: compiler.md §452, §378 rule 8; C7
// tsc: rejects TS2339
// expected-error: S011
class A { x: i32 = 7; }
export function main(): void {
  const xs: A[] = [new A()];
  let a: A | undefined = undefined;
  xs.forEach((v: A): void => {
    a = v;
  });
  if (a !== undefined && a.x > 0) {}
}
