// corpus: accept/a615-module-lambda-call-default
// purpose: Check lambda defaults (compiler.md §440 rules 1 and 2).
// observable: Omitted and explicit arguments.
// exercises: initializer
// questions: compiler.md §440
// tsc: accepts; js-comparable: yes
function wrap(s: string): string { return "<" + s + ">"; }
const L = (a: string, b = wrap(a)) => a + b;
export function main(): void { print(L("q")); print(L("x", "given")); }
