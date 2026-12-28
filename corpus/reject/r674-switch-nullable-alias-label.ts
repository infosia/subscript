// corpus: reject/r674-switch-nullable-alias-label
// purpose: Reject an unsupported switch operand.
// exercises: nullable, switch
// questions: compiler.md §428
// tsc: accepts
// node: exits without output.
// expected-error: S100 at line 9
type A = "x" | "y";
function f(a: A | null, label: A | null): void { switch(a) { case label: break; default: break; } }
export function main(): void {}
