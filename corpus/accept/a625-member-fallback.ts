// corpus: accept/a625-member-fallback
// purpose: Tests lazy fallbacks for absent descriptor aliases in value contexts.
// exercises: fallback effects, arguments, returns, templates
// questions: Q33
// tsc: accepts; js-comparable: no Q33: The Descriptor decorator has no JavaScript shim.
type A = "x" | "y";
@Descriptor class C { rs?: A; n!: i32; }
let count: i32 = 0;
function fallback(): A { count += 1; return "y"; }
function take(a: A): void { print(a); }
function get(c: C): A { return c.rs ?? fallback(); }
export function main(): void {
 const a: C = { n: 1 }; const b: C = { n: 2, rs: "x" };
 const k: A = a.rs ?? fallback(); print(k);
 take(b.rs ?? fallback()); print(get(a));
 print(`${b.rs ?? fallback()}`); print(`${count}`);
}
