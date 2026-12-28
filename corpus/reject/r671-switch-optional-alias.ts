// corpus: reject/r671-switch-optional-alias
// purpose: Reject an unsupported switch operand.
// exercises: nullable, switch
// questions: compiler.md §428
// tsc: accepts
// node: exits without output.
// pin: rejects with the same S100 diagnostic.
// expected-error: S100 at line 10
type A = "x" | "y";
function f(a?: A): void { switch(a) { case "x": break; default: break; } }
export function main(): void {}
