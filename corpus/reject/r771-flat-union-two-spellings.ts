// corpus: reject/r771-flat-union-two-spellings
// purpose: A nullable binding cannot combine two absence spellings.
// exercises: generics, nullable, undefined
// questions: compiler.md §457
// tsc: accepts
// expected-error: S011
class A { x: i32 = 1; }
function gu(): A | undefined { return new A(); }
function must<T>(a: T | undefined): T { if (a === undefined) throw new Error("absent"); return a; }
export function main(): void { const b: A | null = must(gu()); }
