// corpus: reject/r652-nullable-value-field
// purpose: compiler.md §409: a nullable field in a value class stays rejected.
// exercises: nullable, value-class
// questions: compiler.md §409 rule 1
// tsc: accepts
// expected-error: S100 at line 10
@ValueType
class Item { constructor(public n: i32) {} }
@ValueType
class Outer { constructor(public item: Item | null) {} }
