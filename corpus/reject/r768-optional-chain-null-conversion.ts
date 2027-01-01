// corpus: reject/r768-optional-chain-null-conversion
// purpose: Rejects conversion from a chain value to the null spelling.
// exercises: optional-chain, undefined
// questions: compiler.md §456
// tsc: rejects TS2322
// expected-error: S012
class B { x: i32 = 1; }
class A { k: B = new B(); }
function test(a: A | undefined): void { const v: B | null = a?.k; }
export function main(): void {}
