// corpus: reject/r686-json-nullable-alias-for-of
// purpose: Reject a nested nullable alias in an JSON type (§432 rule 1).
// exercises: JSON, nullable, string-alias
// questions: compiler.md §432 rule 1
// tsc: accepts
// pin: S014; rejected by §432 rule 1.
// expected-error: S014 at line 10
type A = "x" | "y";
export function main(): void { const s = '["x",null]';
  for (const a of JSON.parse<(A | null)[]>(s)) { print(`${a === null}`); }
}
