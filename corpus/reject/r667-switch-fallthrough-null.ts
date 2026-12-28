// corpus: reject/r667-switch-fallthrough-null
// purpose: Reject an invalid nullable switch clause.
// exercises: nullable, switch
// questions: compiler.md §428
// tsc: rejects TS2322
// node: exits without output; main does not call the rejected function.
// expected-error: S100 at line 9
type A = "x" | "y";
function f(a: A | null): A { switch(a) { case null: case "x": return a; default: return a; } }
export function main(): void {}
