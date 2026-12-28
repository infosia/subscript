// corpus: reject/r672-switch-optional-string
// purpose: Reject an unsupported switch operand.
// exercises: nullable, switch
// questions: compiler.md §428
// tsc: accepts
// node: exits without output.
// pin: rejects with the same S100 diagnostic.
// expected-error: S100 at line 9
function f(a?: string): void { switch(a) { case "x": break; default: break; } }
export function main(): void {}
