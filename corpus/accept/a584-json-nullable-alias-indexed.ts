// corpus: accept/a584-json-nullable-alias-indexed
// purpose: Accept a nested nullable alias in a JSON type (§433).
// exercises: JSON, nullable, string-alias
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
export function main(): void { const s = '["x",null]';
  print(`${JSON.parse<(A | null)[]>(s)[1] === null}`);
}
