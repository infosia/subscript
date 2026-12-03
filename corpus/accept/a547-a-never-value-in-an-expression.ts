// corpus: accept/a547-a-never-value-in-an-expression
// purpose: compiler.md §402 rules 1 to 4 accept a never value at a declared type.
// exercises: narrowing, conditional, coalesce, generic-function, element-store
// questions: compiler.md §402 rules 1 to 4
// tsc: accepts; js-comparable: yes
class A { x: i32 = 7; }
class H { a: A | null = null; }
function fill(h: H): void { h.a = new A(); }
function id<T>(v: T): T { return v; }
function other(h: H, c: boolean, o: A): A {
  h.a = null; fill(h);
  if (h.a !== null) { return c ? h.a : o; }
  return o;
}
function copy(h: H, c: boolean, o: A): i32 {
  h.a = null; fill(h);
  if (h.a !== null) { const v = c ? h.a : o; return v.x; }
  return 0;
}
function member(h: H, c: boolean, o: A): i32 {
  h.a = null; fill(h);
  if (h.a !== null) { return (c ? h.a : o).x; }
  return 0;
}
function coalesce(h: H, c: boolean, o: A): A {
  h.a = null; fill(h);
  if (h.a !== null) { return h.a ?? o; }
  return o;
}
function element(h: H, c: boolean, o: A): i32 {
  h.a = null; fill(h);
  if (h.a !== null) { const xs: A[] = [o]; xs[0] = h.a; return xs[0].x; }
  return 0;
}
function generic(h: H, c: boolean, o: A): i32 {
  h.a = null; fill(h);
  if (h.a !== null) { const v: A = id(h.a); return v.x; }
  return 0;
}
export function main(): void {
  print(`other-false=${other(new H(), false, new A()).x}`);
  print(`other-true=${other(new H(), true, new A()).x}`);
  print(`copy-false=${copy(new H(), false, new A())}`);
  print(`copy-true=${copy(new H(), true, new A())}`);
  print(`member-false=${member(new H(), false, new A())}`);
  print(`member-true=${member(new H(), true, new A())}`);
  print(`coalesce-false=${coalesce(new H(), false, new A()).x}`);
  print(`coalesce-true=${coalesce(new H(), true, new A()).x}`);
  print(`element-false=${element(new H(), false, new A())}`);
  print(`element-true=${element(new H(), true, new A())}`);
  print(`generic-false=${generic(new H(), false, new A())}`);
  print(`generic-true=${generic(new H(), true, new A())}`);
}
