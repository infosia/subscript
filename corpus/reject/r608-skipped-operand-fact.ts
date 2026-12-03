// corpus: reject/r608-skipped-operand-fact
// purpose: A skipped store gives a fact at the pin; its later read can trap.
// exercises: null, assignment, flow
// questions: compiler.md §394 rules 1 to 4
// tsc: rejects TS2322
// expected-error: S005 at line 11
class A { x: i32 = 7; }
class H { a: A | null = null; b: boolean = false; n: A | null = null; }
function f(h: H, other: A | null): A {
  h.b ||= ((h.a = new A()) !== null);
  return h.a;
}
export function main(): void {}
