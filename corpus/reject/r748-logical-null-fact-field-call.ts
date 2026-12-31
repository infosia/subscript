// corpus: reject/r748-logical-null-fact-field-call
// purpose: A null test in && on a field after a call; the next operand reads a member.
// exercises: null, narrowing, logical
// questions: compiler.md §452, §378 rule 8; C7
// tsc: rejects TS2339
// expected-error: S011
class H { a: A | null = null; }
function fill(h: H): void { h.a = new A(); }
class A { x: i32 = 7; }
export function main(): void {
  const xs: A[] = [new A()];
  const h = new H();
  h.a = null;
  fill(h);
  if (h.a !== null && h.a.x > 0) {}
}
