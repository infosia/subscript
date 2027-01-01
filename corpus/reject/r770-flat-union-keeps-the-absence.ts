// corpus: reject/r770-flat-union-keeps-the-absence
// purpose: A flattened nullable binding keeps its absence.
// exercises: generics, nullable
// questions: compiler.md §457
// tsc: rejects TS2322
// expected-error: S005
class A { x: i32 = 1; }
function gn(): A | null { return new A(); }
function mustn<T>(a: T | null): T { if (a === null) throw new Error("absent"); return a; }
export function main(): void { const b: A = mustn<A | null>(gn()); }
