// corpus: reject/r644-optional-parameter-test-in-lambda
// purpose: compiler.md §406 rule 8: a lambda in the body does not test an optional parameter.
// exercises: optional-parameter, presence-test, lambda
// questions: compiler.md §406 rule 8, §372
// tsc: accepts
// expected-error: S012 at line 8
function absent(size?: u64): boolean {
  const test = (): boolean => size === undefined;
  return test();
}

export function main(): void {
  print(`${absent()}`);
}
