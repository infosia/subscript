// corpus: reject/r398-async-arrow-captures-let
// purpose: An async capture of an assigned `let` requires a `const` copy or a class field.
// exercises: async-arrow, mutable-capture
// questions: compiler.md §181 rule 1, §371 rule 7, collisions.md C24
// tsc: accepts
// expected-error: S009, which the function assigns at line 10; copy it into a `const` first, or use a class with a field
export async function main(): Promise<void> {
  let n: i32 = 7;
  const job = async (): Promise<i32> => n;
  n = 8;
  print(`${await job()}`);
}
