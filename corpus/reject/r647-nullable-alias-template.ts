// corpus: reject/r647-nullable-alias-template
// purpose: compiler.md §407 rule 6: a template operand of type `A | null` needs a null test first.
// exercises: string-alias, nullable, template
// questions: compiler.md §407 rule 6
// tsc: accepts
// expected-error: S100 at line 10
type Depth = "depth24plus" | "depth32float";

function depthKey(depth: Depth | null): string {
  return `${depth}`;
}

export function main(): void {
  print(depthKey(null));
}
