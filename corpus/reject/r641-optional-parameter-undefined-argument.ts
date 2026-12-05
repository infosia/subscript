// corpus: reject/r641-optional-parameter-undefined-argument
// purpose: compiler.md §406 rule 2: an `undefined` argument is not an omitted argument.
// exercises: optional-parameter, undefined
// questions: compiler.md §406 rule 2
// tsc: accepts
// expected-error: S012 at line 15
function count(limit?: u64): u64 {
  if (limit === undefined) {
    return 0;
  }
  return limit;
}

export function main(): void {
  print(`${count(undefined)}`);
}
