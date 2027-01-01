// corpus: reject/r762-undefined-null-store
// purpose: Rejects a null store to an undefined field (rule 3).
// exercises: undefined, storage
// questions: compiler.md §455
// tsc: rejects TS2322
// expected-error: S100
class A { x: i32 = 1; }
class H { f: A | undefined; } export function main(): void { const h = new H(); h.f = null; }
