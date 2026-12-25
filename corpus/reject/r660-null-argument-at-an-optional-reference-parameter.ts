// corpus: reject/r660-null-argument-at-an-optional-reference-parameter
// purpose: compiler.md §416 rule 3: null does not convert to undefined.
// exercises: optional-parameter, null, undefined
// questions: compiler.md §416 rule 3
// tsc: rejects TS2345
// expected-error: S012 at line 9
class A { x: i32 = 7; }
function f(a?: A): i32 { return a !== undefined ? a.x : 0; }
function nul(n: A | null): i32 { return f(n); }
export function main(): void {}
