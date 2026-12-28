// corpus: trap/t132-json-alias-field
// purpose: Check the alias JSON mismatch path (§432).
// exercises: JSON.parse, string-alias
// questions: compiler.md §432
// tsc: accepts
// pin: S014 (Red). Node accepts the document without a membership check.
// expected-trap: UncaughtException at 11:3
// tier-policy: all three tiers must report the same trap tuple and pre-fault stdout
type A = "x" | "y"; class D { a: A = "x"; }
export function main(): void {
  JSON.parse<D>('{"a":"z"}');
}
