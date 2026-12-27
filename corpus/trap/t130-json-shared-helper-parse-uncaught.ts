// corpus: trap/t130-json-shared-helper-parse-uncaught
// purpose: Reports an uncaught JSON.parse type mismatch at its caller.
// exercises: JSON.parse, shared helpers, caller positions
// questions: none
// expected-trap: UncaughtException at 13:13
// tier-policy: all three tiers must report the same trap tuple and pre-fault stdout
class P { n: i32 = 0; }
function first(): void {
  const p = JSON.parse<P>('{"n":1}');
  print(`${p.n}`);
}
function later(): void {
  const p = JSON.parse<P>('{"n":"bad"}');
  print(`${p.n}`);
}
export function main(): void { first(); later(); }
