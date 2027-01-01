// corpus: reject/r430-undefined-lambda-parameter-annotation
// purpose: Rejects an undefined lambda parameter annotation.
// exercises: undefined, annotation
// questions: compiler.md §455.1 rule 8
// tsc: accepts
// expected-error: S012
class A {} export function main(): void { const f = (a: A | undefined): void => {}; }
