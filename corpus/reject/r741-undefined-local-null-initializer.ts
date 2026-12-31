// corpus: reject/r741-undefined-local-null-initializer
// purpose: Rule 4 rejects a nullable function result as the initializer of a written undefined local.
// exercises: undefined, annotation
// questions: compiler.md §451
// tsc: rejects TS2322
// expected-error: S012, `T | undefined` and `T | null` do not convert to each other
class A {} function gn(): A | null { return null; } export function main(): void { let a: A | undefined = gn(); }
