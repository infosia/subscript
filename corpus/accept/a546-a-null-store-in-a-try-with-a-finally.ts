// corpus: accept/a546-a-null-store-in-a-try-with-a-finally
// purpose: compiler.md §401 rule 1 joins normal completions.
// exercises: narrowing, catch, finally
// questions: compiler.md §401 rules 1 to 3
// tsc: accepts; js-comparable: yes
class A { x: i32 = 7; }
class H { a: A | null = new A(); }
function caught(h: H, c: boolean): i32 {
  try { if (c) { throw new Error("e"); } h.a = null; }
  catch (e) { print("e"); } finally { print("f"); }
  return h.a !== null ? h.a.x : 0;
}
function restored(h: H, c: boolean): i32 {
  try { if (c) { h.a = null; } } finally { h.a = new A(); }
  return h.a !== null ? h.a.x : 0;
}
function conditional(h: H, c: boolean): i32 {
  try { if (c) { h.a = null; } } finally { print("f"); }
  return h.a !== null ? h.a.x : 0;
}
export function main(): void {
  print(`caught-false=${caught(new H(), false)}`);
  print(`caught-true=${caught(new H(), true)}`);
  print(`restored-false=${restored(new H(), false)}`);
  print(`restored-true=${restored(new H(), true)}`);
  print(`conditional-false=${conditional(new H(), false)}`);
  print(`conditional-true=${conditional(new H(), true)}`);
}
