// corpus: accept/a617-nested-module-lambda-default
// purpose: Check nested default calls (compiler.md §440 rules 1 and 5).
// observable: Default calls in functions, methods, generic functions, and lambdas.
// exercises: initializer
// questions: compiler.md §440 rules 1 and 5
// tsc: accepts; js-comparable: yes
function wrap(s: string): string { return "<" + s + ">"; }
const K = (p: string, q = L(p)) => p + q;
const L = (a: string, b = wrap(a)) => a + b;
function f(): string {
  const h = (s: string = L("f")): string => s;
  return h();
}
class C {
  f(): string { const h = (s: string = L("m")): string => s; return h(); }
}
function g<T>(x: T): string {
  const h = (y: T, s: string = L("g")): string => s;
  return h(x);
}
export function main(): void {
  print(f()); print(new C().f()); print(g(1)); print(g("a")); print(K("k"));
  const h = (s: string = L("h")): string => s;
  const k = (t: string = h()): string => t;
  print(k()); print(L("x"));
}
