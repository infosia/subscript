// corpus: accept/a602-string-pattern-alias
// purpose: Convert alias patterns to strings (§435).
// exercises: replace, replaceAll, split, string-alias
// questions: compiler.md §435
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
type W = CEnum<{ x: -3; y: 7; }>;
function pick(): A { return "x"; }
function wire(): W { return "x"; }
function nullable(): A | null { return "x"; }
export function main(): void {
 const a: A = pick(); const w: W = wire();
 print("xay".replace(a, a));
 print("xaxy".replaceAll(a, "-"));
 print("xay".split(a).join("|"));
 print("xay".split(a, 1).join("|"));
 print("xay".replace(w, w));
 print("xaxy".replaceAll(w, "-"));
 print("xay".split(w).join("|"));
 print("xay".split(w, 1).join("|"));
 const n: A | null = nullable();
 if (n !== null) print("xay".replace(n, "-"));
 print(a.replace(a, "y"));
 print(w.replace(w, "y"));
}
