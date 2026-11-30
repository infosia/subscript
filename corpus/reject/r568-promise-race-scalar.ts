// corpus: reject/r568-promise-race-scalar
// purpose: Rejects a scalar argument of Promise.race, which tsc also rejects.
// exercises: promise-race, scalar-input, await
// questions: compiler.md §362 rules 13 and 14, §350
// tsc: rejects TS2769
// expected-error: S013, Promise.race requires Promise<T>[]; `i32` is not an array

export async function main(): Promise<void> {
  const x: i32 = 3;
  const y = await Promise.race(x);
  print(`${y}`);
}
