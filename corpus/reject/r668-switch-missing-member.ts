// corpus: reject/r668-switch-missing-member
// purpose: Reject an invalid nullable switch clause.
// exercises: nullable, switch
// questions: compiler.md §428
// tsc: accepts
// node: exits without output; main does not call the rejected function.
// expected-error: S100 at line 9
type A = "x" | "y";
function f(a: A | null): void { switch(a) { case null: break; case "x": break; } }
export function main(): void {}
