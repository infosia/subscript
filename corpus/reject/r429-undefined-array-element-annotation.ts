// corpus: reject/r429-undefined-array-element-annotation
// purpose: Rejects an undefined array element annotation.
// exercises: undefined, annotation
// questions: compiler.md §455.1 rule 8
// tsc: accepts
// expected-error: S012
class A {} class H { f: (A | undefined)[] = []; }
