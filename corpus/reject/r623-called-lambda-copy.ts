// corpus: reject/r623-called-lambda-copy
// purpose: A writer cannot leave through this argument.
// exercises: lambda, capture
// questions: compiler.md §399 rule 3
// tsc: accepts
// expected-error: S009 at line 10

function run(): void {
  let n: i32 = 0;
  const bump = (x: i32): void => { n += x; };
  const copy = bump; [1].forEach(copy);
}
