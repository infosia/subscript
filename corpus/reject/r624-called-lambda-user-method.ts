// corpus: reject/r624-called-lambda-user-method
// purpose: A writer cannot leave through this argument.
// exercises: lambda, capture
// questions: compiler.md §399 rule 3
// tsc: accepts
// expected-error: S009 at line 10
class Bag { forEach(cb: (x: i32) => void): void { cb(1); } }
function run(): void {
  let n: i32 = 0;
  const bump = (x: i32): void => { n += x; };
  new Bag().forEach(bump);
}
