// corpus: accept/a610-lambda-default-initializer
// purpose: Check place and helper defaults (§438).
// observable: Each default returns d.
// exercises: lambda, parameter-default
// questions: compiler.md §438
// tsc: accepts; js-comparable: yes
const N: string | null = null;
function gns(): string | null { return null; }
function dflt(): string { return gns() ?? "d"; }
const F = (v: string = N ?? "d"): string => v;
const G = (v: string = dflt()): string => v;
export function main(): void {
 const f = (v: string = N ?? "d"): string => v;
 const g = (v: string = dflt()): string => v;
 print(F()); print(G()); print(f()); print(g());
}
