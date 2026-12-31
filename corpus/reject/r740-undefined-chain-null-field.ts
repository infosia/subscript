// corpus: reject/r740-undefined-chain-null-field
// purpose: Reject an undefined assignment result at a null field.
// exercises: undefined, assignment
// questions: compiler.md §450 rule 5
// tsc: rejects TS2322
// expected-error: S012
class A { x: i32 = 1; }
class Pool { cur: A | null = null; reset(a?: A): void { this.cur = a = undefined; } }
export function main(): void { new Pool().reset(); }
