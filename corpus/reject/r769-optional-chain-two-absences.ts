// corpus: reject/r769-optional-chain-two-absences
// purpose: Rejects a chain whose last step already has the null spelling.
// exercises: optional-chain, undefined
// questions: compiler.md §456
// tsc: accepts
// expected-error: S012
class A { g: A | null = null; }
function test(a: A | undefined): void { const v = a?.g; }
export function main(): void {}
