// corpus: reject/r764-undefined-unsafe-member
// purpose: Requires narrowing before reading an undefined field (rule 3).
// exercises: undefined, storage
// questions: compiler.md §455
// tsc: rejects TS18048
// expected-error: S011
class A { x: i32 = 1; }
class H { f: A | undefined; } export function main(): void { const h = new H(); print(`${h.f.x}`); }
