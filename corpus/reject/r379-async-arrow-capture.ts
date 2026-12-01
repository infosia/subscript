// corpus: reject/r379-async-arrow-capture
// purpose: An async arrow cannot capture a local that the function assigns.
// exercises: async-arrow, capture
// questions: compiler.md §181 rule 1, §371 rule 7, collisions.md C24 row 36
// tsc: accepts
// expected-error: S009, the async arrow captures the local n, which the function assigns at line 11

export async function main(): Promise<void> {
  let n: i32 = 7;
  const job = async (): Promise<i32> => n;
  n = 8;
  print(`${await job()}`);
}
