// corpus: accept/a603-s436-parameter-controls
// purpose: Check valid parameter forms (§436).
// observable: The calls print their selected values.
// exercises: interface, parameter, string-alias
// questions: compiler.md §436
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
interface I { m(v: i32): i32; }
class C implements I { m(v: i32 = 3): i32 { return v; } }
function o(v?: A): string { return v === undefined ? "abs" : v; }
function n(v: A | null): string { return v === null ? "null" : v; }
export function main(): void { print(`${new C().m()}`); print(o()); print(o("x")); print(o(undefined)); print(n(null)); }
