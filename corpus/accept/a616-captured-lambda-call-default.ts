// corpus: accept/a616-captured-lambda-call-default
// purpose: Check lambda defaults (compiler.md §440 rules 1 and 2).
// observable: Omitted and explicit arguments.
// exercises: initializer
// questions: compiler.md §440
// tsc: accepts; js-comparable: yes
export function main(): void { const z = "z";
const a = (n: i32, s: string = z + "1"): string => s;
const g = (k: string = a(0)): string => k; print(g()); print(g("given")); }
