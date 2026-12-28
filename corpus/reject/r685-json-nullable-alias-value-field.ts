// corpus: reject/r685-json-nullable-alias-value-field
// purpose: Keep the nested nullable alias diagnostic (§432).
// exercises: JSON, nullable, string-alias
// questions: compiler.md §432
// tsc: accepts
// node: accepts the document.
// pin: S011; control for the existing rejection (§407).
// expected-error: S011 at line 10
type A = "x" | "y";
@ValueType class D { a: A | null = null; }
export function main(): void { print(JSON.stringify(new D())); }
