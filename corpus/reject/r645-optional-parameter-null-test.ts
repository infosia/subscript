// corpus: reject/r645-optional-parameter-null-test
// purpose: compiler.md §406 rule 5: an optional parameter is compared with `undefined`, not with `null`.
// exercises: optional-parameter, presence-test, null
// questions: compiler.md §406 rule 5
// tsc: accepts
// expected-error: S012 at line 8
function absent(size?: u64): boolean {
  return size === null;
}

export function main(): void {
  print(`${absent()}`);
}
