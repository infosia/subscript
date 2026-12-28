// corpus: reject/r664-switch-nonnull-alias
// purpose: Reject an invalid nullable switch clause.
// exercises: nullable, switch
// questions: compiler.md §428
// tsc: accepts
// node: exits without output; main does not call the rejected function.
// expected-error: S100 at line 9
type A = "x" | "y";
function f(a: A): void { switch(a) { case null: break; default: break; } }
export function main(): void {}
