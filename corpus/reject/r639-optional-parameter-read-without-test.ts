// corpus: reject/r639-optional-parameter-read-without-test
// purpose: compiler.md §406 rule 4: a read of an optional parameter needs the presence fact.
// exercises: optional-parameter, presence-test, template
// questions: compiler.md §406 rule 4
// tsc: accepts
// expected-error: S100 at line 8
function label(size?: u64): string {
  return `size ${size}`;
}

export function main(): void {
  print(label(4));
}
