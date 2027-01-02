// corpus: reject/r774-json-parse-undefined-element
// purpose: Reject JSON.parse with an undefined array element target.
// exercises: undefined, JSON.parse, array
// questions: compiler.md §458
// tsc: accepts
// expected-error: S012
class A { n: i32 = 1; }
function g(): A | undefined { return undefined; }
export function main(): void { const xs = JSON.parse<(A | undefined)[]>("[null]"); print(`${xs[0] === undefined}`); }
