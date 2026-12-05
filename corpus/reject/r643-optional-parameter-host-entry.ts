// corpus: reject/r643-optional-parameter-host-entry
// purpose: compiler.md §406 rule 8: a function that the host calls has no optional parameter.
// exercises: optional-parameter, host-entry
// questions: compiler.md §406 rule 8, §129
// tsc: accepts
// expected-error: S012 at line 7
export function tick(step?: u64): void {
  if (step !== undefined) {
    print(`step ${step}`);
  }
}

export function main(): void {
  print("main");
}
