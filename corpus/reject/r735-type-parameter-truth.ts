// corpus: reject/r735-type-parameter-truth
// purpose: Reject the string instance of a generic truth test.
// exercises: truth-test
// questions: compiler.md §447
// expected-error: S100
// tsc: accepts
function f<T>(t: T | null): void { if (t) {} }
export function main(): void { f<string>("x"); }
