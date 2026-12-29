// corpus: accept/a627-lambda-fallback
// purpose: Tests one fallback owner through nullable links and absent members.
// exercises: optional chain, absent alias, lambda fallback
// questions: Q33
// tsc: accepts; js-comparable: no Q33: The Descriptor decorator has no JavaScript shim.
type A = "x" | "y";
@Descriptor class C { rs?: A; }
class D { s: A | null = null; }
class E { k: D | null = null; }
function d(s: A | null): D { const v = new D(); v.s = s; return v; }
function e(k: D | null): E { const v = new E(); v.k = k; return v; }
function ap(f: () => string): string { return f(); }
function absent(q: C | null): void {
 const names: string[] = ["a", "b"];
 print(q?.rs ?? names.map((s) => s.toUpperCase()).join("-"));
 print(q?.rs ?? ap(() => "call"));
 print(q?.rs ?? ap(() => { return "block"; }));
}
function nullable(q: D | null): void {
 const names: string[] = ["a", "b"];
 print(q?.s ?? names.map((s) => s.toUpperCase()).join("-"));
 print(q?.s ?? ap(() => "call"));
 print(q?.s ?? ap(() => { return "block"; }));
}
function chain(q: E | null): void {
 const names: string[] = ["a", "b"];
 print(q?.k?.s ?? names.map((s) => s.toUpperCase()).join("-"));
 print(q?.k?.s ?? ap(() => "call"));
 print(q?.k?.s ?? ap(() => { return "block"; }));
}
export function main(): void {
 absent(null); absent({}); absent({ rs: "x" });
 nullable(null); nullable(d(null)); nullable(d("x"));
 chain(null); chain(e(null)); chain(e(d(null))); chain(e(d("x")));
}
