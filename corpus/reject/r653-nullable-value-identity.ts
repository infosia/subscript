// corpus: reject/r653-nullable-value-identity
// purpose: compiler.md §409: identity between nullable value boxes stays rejected.
// exercises: nullable, value-class
// questions: compiler.md §409 rule 4
// tsc: accepts
// expected-error: S100 at line 9
@ValueType
class Item { constructor(public n: i32) {} }
function same(a: Item | null, b: Item | null): boolean { return a === b; }
