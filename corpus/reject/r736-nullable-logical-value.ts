// corpus: reject/r736-nullable-logical-value
// purpose: Reject a nullable operand in a logical OR value.
// exercises: truth-test
// questions: compiler.md §447
// expected-error: S100
// tsc: accepts
class A { x: i32 = 1; } function f(a: A | null, b: A): void { const v = a || b; }
export function main(): void {}
