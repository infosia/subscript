// corpus: trap/t137-lambda-default-index-owner
// purpose: Check default indices in the owner scope (compiler.md §440 rule 5).
// exercises: FixedArray, lambda-default, loop-range, index-out-of-bounds
// questions: compiler.md §440 rule 5
// expected-trap: index-out-of-bounds in the local lambda default
// This entry runs at the contract pin. The two native tiers can share a missing check.
// The golden is the witness for the values before the trap.

const values: FixedArray<i32, 4> = [10, 20, 30, 40];
const modulePick = (i: i32, v: i32 = values[i]): i32 => v;
export function main(): void {
  for (let i: i32 = 0; i < 4; i++) { print(`${modulePick(i)}`); }
  const arr: FixedArray<i32, 4> = [10, 20, 30, 40];
  const pick = (i: i32, v: i32 = arr[i]): i32 => v;
  for (let i: i32 = 0; i < 4; i++) { print(`${pick(i + 1)}`); }
}
