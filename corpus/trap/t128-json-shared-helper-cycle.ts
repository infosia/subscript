// corpus: trap/t128-json-shared-helper-cycle
// purpose: Reports a cycle at the later JSON.stringify caller.
// exercises: JSON.stringify, shared helpers, caller positions
// questions: none
// expected-trap: JsonCycle at 12:9
// tier-policy: all three tiers must report the same trap tuple and pre-fault stdout
class Root { next: Root | null = null; }
function first(v: Root): void {
  print(JSON.stringify(v));
}
function later(v: Root): void {
  print(JSON.stringify(v));
}
export function main(): void {
  const v = new Root();
  first(v);
  v.next = v;
  later(v);
}
