// corpus: reject/r571-const-of-a-literal-operation-range
// purpose: Rejects a const of an operation on literals whose value is out of range for the type of its place, as the literal is.
// exercises: numeric-literal-const, contextual-literal, sized-numerics, literal-operation
// questions: compiler.md §370 rule 4, §367 rule 3, C4
// tsc: accepts
// expected-error: S008, integer literal 400 out of range for `u8`
const K = 4;
const M = K * 100;

export function main(): void {
  const a: u8 = M;
  print(`${a}`);
}
