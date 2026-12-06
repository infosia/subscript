// corpus: reject/r649-nullable-alias-type-argument
// purpose: compiler.md §407 rule 7: a type argument inferred as `A | null` is rejected.
// exercises: string-alias, nullable, generic-function, inference
// questions: compiler.md §407 rule 7
// tsc: accepts
// expected-error: S011 at line 14
type Depth = "depth24plus" | "depth32float";

function keep<T>(value: T): T {
  return value;
}

function pick(depth: Depth | null): boolean {
  return keep(depth) === null;
}

export function main(): void {
  print(`${pick(null)}`);
}
