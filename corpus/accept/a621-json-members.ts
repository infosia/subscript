// corpus: accept/a621-json-members
// purpose: Tests JSON text for absent and present descriptor aliases.
// exercises: JSON.stringify, omitted keys, member order
// questions: Q33
// tsc: accepts; js-comparable: no Q33: The Descriptor decorator has no JavaScript shim.
type A = "x" | "y";
@Descriptor class C { rs?: A; n!: i32; }
@Descriptor class Tail { n!: i32; rs?: A; }
@Descriptor class Empty { rs?: A; }
export function main(): void {
 const a: C = { n: 1 }; const b: C = { n: 2, rs: "x" };
 print(JSON.stringify(a)); print(JSON.stringify(b));
 const tail: Tail = { n: 3 }; const empty: Empty = {};
 print(JSON.stringify(tail)); print(JSON.stringify(empty));
}
