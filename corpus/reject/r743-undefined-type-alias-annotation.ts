// corpus: reject/r743-undefined-type-alias-annotation
// purpose: Rejects an undefined type alias annotation.
// exercises: undefined, annotation
// questions: compiler.md §455.1 rule 8
// tsc: accepts
// expected-error: S012
class A {} type U = A | undefined; export function main(): void {}
