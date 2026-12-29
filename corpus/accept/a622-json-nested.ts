// corpus: accept/a622-json-nested
// purpose: Tests nested descriptor aliases and descriptor arrays in JSON text.
// exercises: JSON.stringify, nested descriptors, arrays
// questions: Q33
// tsc: accepts; js-comparable: no Q33: The Descriptor decorator has no JavaScript shim.
type A = "x" | "y";
@Descriptor class C { rs?: A; n!: i32; }
@Descriptor class D { c!: C; }
export function main(): void {
 const d: D = { c: { n: 1 } }; print(JSON.stringify(d));
 const a: C[] = [{ n: 1 }, { n: 2, rs: "y" }]; print(JSON.stringify(a));
}
