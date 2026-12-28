// corpus: reject/r690-json-nullable-alias-map-chain
// purpose: Reject a nullable alias array from a call chain (§432 rule 1).
// exercises: JSON, nullable, string-alias
// questions: compiler.md §432 rule 1
// tsc: accepts
// pin: S014; rejected by §432 rule 1.
// expected-error: S014 at line 12
type A = "x" | "y";
class User { role: A | null = null; }
export function main(): void {
  const users = [new User()];
  JSON.stringify(users.map((u) => u.role));
}
