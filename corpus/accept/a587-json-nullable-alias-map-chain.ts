// corpus: accept/a587-json-nullable-alias-map-chain
// purpose: Accept a nullable alias array from a call chain (§433).
// exercises: JSON, nullable, string-alias
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
class User { role: A | null = null; }
export function main(): void {
  const users = [new User()];
  print(JSON.stringify(users.map((u) => u.role)));
}
