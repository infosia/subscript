// corpus: accept/a582-nullable-alias-type-argument
// purpose: Accept a type argument inferred as a nullable alias (§433).
// exercises: string-alias, nullable, generic-function, inference
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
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
