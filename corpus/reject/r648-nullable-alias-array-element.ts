// corpus: reject/r648-nullable-alias-array-element
// purpose: compiler.md §407 rule 7: `A | null` is not an array element.
// exercises: string-alias, nullable, array
// questions: compiler.md §407 rule 7
// tsc: accepts
// expected-error: S011 at line 10
type Depth = "depth24plus" | "depth32float";

export function main(): void {
  const depths: (Depth | null)[] = [null, "depth24plus"];
  print(`${depths.length}`);
}
