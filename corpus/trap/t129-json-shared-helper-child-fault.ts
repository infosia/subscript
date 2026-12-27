// corpus: trap/t129-json-shared-helper-child-fault
// purpose: Reports a child helper fault shared by two root types.
// exercises: JSON.stringify, shared helpers, caller positions
// questions: none
// expected-trap: JsonNumber at 17:9
// tier-policy: all three tiers must report the same trap tuple and pre-fault stdout
class Child { n: f64 = 1; }
class Root { child: Child = new Child(); }
class Other { child: Child = new Child(); }
function first(v: Root): void {
  print(JSON.stringify(v));
}
function middle(v: Other): void {
  print(JSON.stringify(v));
}
function later(v: Root): void {
  print(JSON.stringify(v));
}
export function main(): void {
  const v = new Root();
  first(v);
  middle(new Other());
  v.child.n = Infinity;
  later(v);
}
