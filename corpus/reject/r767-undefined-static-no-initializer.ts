// corpus: reject/r767-undefined-static-no-initializer
// purpose: Requires an initializer for a static undefined field (rule 4).
// exercises: undefined, storage
// questions: compiler.md §455
// tsc: accepts
// expected-error: S100
class A { x: i32 = 1; }
class H { static f: A | undefined; } export function main(): void {}
