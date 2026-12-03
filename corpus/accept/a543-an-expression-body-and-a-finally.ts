// corpus: accept/a543-an-expression-body-and-a-finally
// purpose: Expression bodies and finalizers preserve the caller's usable value.
// exercises: lambda, narrowing, finally
// questions: compiler.md §397 rules 1 to 3
// tsc: accepts; js-comparable: yes
class A { x: i32 = 7; }
class H { a: A | null = new A(); }
function parameter(h: H): i32 {
  ((h: H): A | null => (h.a = null))(h);
  return h.a !== null ? h.a.x : 0;
}
function expression(h: H): i32 {
  ((): A | null => (h.a = new A()))();
  return h.a !== null ? h.a.x : 0;
}
function finalizer(h: H): i32 {
  ((): i32 => { try { return 1; } finally { h.a = new A(); } })();
  return h.a !== null ? h.a.x : 0;
}
export function main(): void {
  const h = new H();
  print(`parameter=${parameter(h)}`);
  print(`expression=${expression(h)}`);
  print(`finally=${finalizer(h)}`);
}
