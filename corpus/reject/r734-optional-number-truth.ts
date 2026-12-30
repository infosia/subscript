// corpus: reject/r734-optional-number-truth
// purpose: Reject an optional number truth test and show both explicit tests.
// exercises: truth-test
// questions: compiler.md §447
// expected-error: S100
// tsc: accepts
function f(n?: i32): void { if (n) {} }
export function main(): void {}
