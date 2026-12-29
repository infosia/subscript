// corpus: accept/a623-json-parse
// purpose: Tests absent descriptor aliases in parsed JSON and a round trip.
// exercises: JSON.parse, JSON.stringify, absent keys
// questions: Q33
// tsc: accepts; js-comparable: no Q33: The Descriptor decorator has no JavaScript shim.
type A = "x" | "y";
@Descriptor class C { rs?: A; n!: i32; }
export function main(): void {
 const a = JSON.parse<C>('{"n":1}'); const b = JSON.parse<C>('{"n":2,"rs":"x"}');
 print(JSON.stringify(a)); print(JSON.stringify(b));
 const c = JSON.parse<C>(JSON.stringify(a)); print(JSON.stringify(c));
}
