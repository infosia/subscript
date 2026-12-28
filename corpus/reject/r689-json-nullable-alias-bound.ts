// corpus: reject/r689-json-nullable-alias-bound
// purpose: Reject a bound array of nullable aliases in JSON (§432 rule 1).
// exercises: JSON, nullable, string-alias
// questions: compiler.md §432 rule 1
// tsc: accepts
// pin: S014; rejected by §432 rule 1.
// expected-error: S014 at line 11
type A = "x" | "y";
function f(p: A | null, nn: A | null): void {
  const q = [p, nn];
  print(JSON.stringify(q));
}
export function main(): void { f("x", null); }
