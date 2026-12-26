// corpus: reject/r662-a-reader-meets-a-field-in-progress
// purpose: A field type reader names the required annotation.
// exercises: field-initializer, json
// questions: compiler.md §419
// tsc: accepts
// expected-error: S100 at line 8, the type of field `s` is read before its initializer has a type; add a type annotation to the field

class C { v = 3; s = JSON.stringify(new C()); }
export function main(): void {}
