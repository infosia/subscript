// corpus: reject/r569-promise-resolve-handle
// purpose: Rejects an async handle as the argument of Promise.resolve, which tsc flattens.
// exercises: Promise.resolve, async-function, await
// questions: compiler.md §366 rule 5, C8
// tsc: accepts
// expected-error: S013, Promise.resolve takes a value, not an async handle; use the handle itself
async function one(): Promise<i32> {
  return 1;
}

export async function main(): Promise<void> {
  const x: i32 = await Promise.resolve(one());
  print(`${x}`);
}
