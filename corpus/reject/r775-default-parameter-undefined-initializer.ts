// corpus: reject/r775-default-parameter-undefined-initializer
// purpose: Reject an inferred default parameter with the undefined spelling.
// exercises: undefined, default-parameter, inference
// questions: compiler.md §458
// tsc: accepts
// expected-error: S012
class A { n: i32 = 1; }
function g(): A | undefined { return undefined; }
export function main(): void { function f(a = g()): void {} f(g()); }
