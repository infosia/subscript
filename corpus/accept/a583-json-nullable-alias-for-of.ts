// corpus: accept/a583-json-nullable-alias-for-of
// purpose: Accept a nested nullable alias in a JSON type (§433).
// exercises: JSON, nullable, string-alias
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
export function main(): void { const s = '["x",null]';
  for (const a of JSON.parse<(A | null)[]>(s)) { print(`${a === null}`); }
}
