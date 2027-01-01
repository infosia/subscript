// corpus: reject/r766-undefined-json-field
// purpose: Rejects JSON serialization of a class with an undefined field (rule 7).
// exercises: undefined, storage
// questions: compiler.md §455
// tsc: accepts
// expected-error: S014
class A { x: i32 = 1; }
class H { f: A | undefined; } export function main(): void { print(JSON.stringify(new H())); }
