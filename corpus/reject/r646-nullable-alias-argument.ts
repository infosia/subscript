// corpus: reject/r646-nullable-alias-argument
// purpose: compiler.md §407 rule 2: a value of `A | null` does not convert to `A`; a null test first gives an `A`.
// exercises: string-alias, nullable, argument
// questions: compiler.md §407 rule 2
// tsc: rejects TS2345
// expected-error: S100 at line 14
type Depth = "depth24plus" | "depth32float";

function describe(depth: Depth): string {
  return `depth=${depth}`;
}

function show(depth: Depth | null): string {
  return describe(depth);
}

export function main(): void {
  print(show(null));
}
