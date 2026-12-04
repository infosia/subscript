// corpus: accept/a548-a-null-test-gives-the-null-fact
// purpose: compiler.md §403 rule 2 ends the fact at a store.
// exercises: narrowing, null-test, store
// questions: compiler.md §403 rules 1 to 3
// tsc: accepts; js-comparable: yes
class A { x: i32 = 7; }
class H { a: A | null = null; }
function mk(): A | null { return null; }
function fill(h: H): void { h.a = new A(); }
function reset(): void {
  let v = mk();
  if (v !== null) { return; }
  v = new A();
  print(`${v.x}`);
}
function branches(v: A | null): void {
  if (v === null) { print("n"); } else { print(`${v.x}`); }
}
function field(): void {
  const h = new H(); h.a = mk();
  if (h.a !== null) { return; }
  h.a = new A(); print(`${h.a.x}`);
}
export function main(): void { reset(); branches(null); branches(new A()); field(); }
