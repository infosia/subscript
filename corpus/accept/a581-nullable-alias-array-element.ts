// corpus: accept/a581-nullable-alias-array-element
// purpose: Accept a nullable alias array element (§433).
// exercises: string-alias, nullable, array
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type Depth = "depth24plus" | "depth32float";

export function main(): void {
  const depths: (Depth | null)[] = [null, "depth24plus"];
  print(`${depths.length}`);
}
