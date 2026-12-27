// corpus: trap/t127-json-shared-helper-non-finite
// purpose: Reports a non-finite number at the later JSON.stringify caller.
// exercises: JSON.stringify, shared helpers, caller positions
// questions: none
// expected-trap: JsonNumber at 13:9
// tier-policy: all three tiers must report the same trap tuple and pre-fault stdout
class Child { n: f64 = 1; }
class Root { child: Child = new Child(); }
function first(v: Root): void {
  print(JSON.stringify(v));
}
function later(v: Root): void {
  print(JSON.stringify(v));
}
export function main(): void {
  const v = new Root();
  first(v);
  v.child.n = Infinity;
  later(v);
}
