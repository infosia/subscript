// corpus: reject/r733-nullable-string-truth
// purpose: Reject a nullable string truth test and show both explicit tests.
// exercises: truth-test
// questions: compiler.md §447
// expected-error: S100
// tsc: accepts
function f(s: string | null): void { if (s) {} }
export function main(): void {}
