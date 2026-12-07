// corpus: reject/r654-nullable-value-host-entry
// purpose: compiler.md §409: a nullable value host entry parameter stays rejected.
// exercises: nullable, value-class
// questions: compiler.md §409 rule 1
// tsc: accepts
// expected-error: S100 at line 9
@ValueType
class Item { constructor(public n: i32) {} }
export function entry(value: Item | null): void {}
export function main(): void {}
