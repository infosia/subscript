// corpus: accept/a586-json-nullable-alias-bound
// purpose: Accept a bound array of nullable aliases in JSON (§432 rule 1).
// exercises: JSON, nullable, string-alias
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
function f(p: A | null, nn: A | null): void {
  const q = [p, nn];
  print(JSON.stringify(q));
}
export function main(): void { f("x", null); }
