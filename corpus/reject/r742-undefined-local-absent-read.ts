// corpus: reject/r742-undefined-local-absent-read
// purpose: Rule 5 requires narrowing before a member read of a written undefined local without an initializer.
// exercises: undefined, annotation
// questions: compiler.md §451
// tsc: rejects TS18048
// expected-error: S011, may be undefined here
class A { x: i32 = 7; } export function main(): void { let a: A | undefined; print(`${a.x}`); }
