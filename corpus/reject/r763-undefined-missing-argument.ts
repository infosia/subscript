// corpus: reject/r763-undefined-missing-argument
// purpose: Requires an argument for a required undefined parameter (rule 5).
// exercises: undefined, storage
// questions: compiler.md §455
// tsc: rejects TS2554
// expected-error: S100
class A { x: i32 = 1; }
function g(a: A | undefined): void {} export function main(): void { g(); }
