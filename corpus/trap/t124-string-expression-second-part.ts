// corpus: trap/t124-string-expression-second-part
// purpose: The second string part traps before the third part runs.
// exercises: template, index-trap, evaluation-order
// questions: compiler.md §421 rule 4
// tier-policy: both tiers trap with kind 1
// expected-trap: array index out of bounds

function part(s: string): string { print(s); return s; }
export function main(): void {
  const values:i32[]=[7];
  print(`${part("first")}:${values[2]}:${part("third")}`);
}
