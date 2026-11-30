// corpus: reject/r570-numeric-literal-const-range
// purpose: Rejects a numeric literal const whose value is out of range for the type of its place, as the literal is.
// exercises: numeric-literal-const, contextual-literal, sized-numerics
// questions: compiler.md §367 rule 3, C4
// tsc: accepts
// expected-error: S008, integer literal 300 out of range for `u8`
const K = 300;

export function main(): void {
  const a: u8 = K;
  print(`${a}`);
}
