// corpus: accept/a585-json-nullable-alias-fixed
// purpose: Accept a nested nullable alias in a JSON type (§433).
// exercises: JSON, nullable, string-alias
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
export function main(): void { const s = '["x",null]';
  const xs = JSON.parse<FixedArray<A | null, 2>>(s);
  print(JSON.stringify(xs));
}
