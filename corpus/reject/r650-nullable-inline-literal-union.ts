// corpus: reject/r650-nullable-inline-literal-union
// purpose: compiler.md §407 rule 1: an inline union of literals with `null` stays rejected; a named alias has the nullable form.
// exercises: string-literal-union, nullable
// questions: compiler.md §407 rule 1, §24.1
// tsc: accepts
// expected-error: S011 at line 7
let current: "depth24plus" | "depth32float" | null = null;

export function main(): void {
  print(`${current === null}`);
}
