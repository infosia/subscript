// corpus: reject/r687-json-nullable-alias-indexed
// purpose: Reject a nested nullable alias in an JSON type (§432 rule 1).
// exercises: JSON, nullable, string-alias
// questions: compiler.md §432 rule 1
// tsc: accepts
// pin: S014; rejected by §432 rule 1.
// expected-error: S014 at line 10
type A = "x" | "y";
export function main(): void { const s = '["x",null]';
  print(`${JSON.parse<(A | null)[]>(s)[1] === null}`);
}
