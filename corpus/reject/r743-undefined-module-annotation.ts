// corpus: reject/r743-undefined-module-annotation
// purpose: Rule 7 rejects a written undefined annotation of a module variable.
// exercises: undefined, annotation
// questions: compiler.md §451
// tsc: accepts
// expected-error: S012, `T | undefined` is legal only as the result type of a function declaration or a class method, and as the type of a local
class A {} let g: A | undefined = undefined; export function main(): void {}
