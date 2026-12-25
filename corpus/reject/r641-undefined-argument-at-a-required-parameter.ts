// corpus: reject/r641-undefined-argument-at-a-required-parameter
// purpose: compiler.md §412.2: an `undefined` argument at a required parameter stays rejected.
// exercises: optional-parameter, absence
// questions: compiler.md §412.2
// tsc: rejects TS2345
// expected-error: S012 at line 8
function g(size: u64): string { return `${size}`; }
export function main(): void { print(g(undefined)); }
