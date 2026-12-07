// corpus: reject/r655-nullable-value-includes
// purpose: compiler.md §409 rule 4: reject box identity searches.
// exercises: nullable, value-class, array
// questions: compiler.md §409 rule 4
// tsc: accepts
// expected-error: S100 at line 9
@ValueType
class Item { constructor(public n: i32) {} }
function search(xs: (Item | null)[], value: Item | null): boolean { return xs.includes(value); }
