// corpus: accept/a605-alias-string-values
// purpose: Check alias string positions and joins (§437 rules 1 and 2).
// observable: Member text reaches iteration, errors, and joined values.
// exercises: string-alias, for-of, spread, conditional, nullish
// questions: compiler.md §437
// tsc: accepts; js-comparable: yes
type A = CEnum<{ab:3; "héllo":7}>;
function pick(): A { return "héllo"; }
function pn(b: boolean): A | null { return b ? null : pick(); }
function rs(): string { return "tail"; }
function choose(b: boolean): void {
 const a = pick();
 for (const c of a) print(c);
 print([...a].join("|"));
 print(["head", ...a, "end"].join("|"));
 print(Array.from(a).join("|"));
 for (const c of new Set<string>(a)) print(c);
 try { throw new Error(pick()); } catch(e) { if(e instanceof Error) print(e.message); }
 const s = b ? pick() : rs(); print(s);
 const t = b ? rs() : pick(); print(t);
 const u = pn(true) ?? "zz"; print(u);
 const v: A = pn(true) ?? "ab"; print(v);
 print([pick(), rs()].join("|"));
}
export function main(): void { choose(true); }
