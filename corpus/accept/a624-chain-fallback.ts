// corpus: accept/a624-chain-fallback
// purpose: Tests a fallback for a null receiver and an absent descriptor alias.
// exercises: optional chain, absent alias, fallback
// questions: Q33
// tsc: accepts; js-comparable: no Q33: The Descriptor decorator has no JavaScript shim.
type A = "x" | "y";
@Descriptor class C { rs?: A; n!: i32; }
function f(q: C | null): void { const k: A = q?.rs ?? "y"; print(k); }
export function main(): void { f(null); f({ n: 1 }); f({ n: 2, rs: "x" }); }
