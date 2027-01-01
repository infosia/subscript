// corpus: reject/r765-undefined-function-value
// purpose: Rejects reading a function with an undefined parameter as a value (rule 6).
// exercises: undefined, storage
// questions: compiler.md §455
// tsc: accepts
// expected-error: S012
class A { x: i32 = 1; }
function g(a: A | undefined): void {} export function main(): void { const f = g; }
