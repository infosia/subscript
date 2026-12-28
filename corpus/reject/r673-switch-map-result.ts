// corpus: reject/r673-switch-map-result
// purpose: Reject an unsupported switch operand.
// exercises: nullable, switch
// questions: compiler.md §428
// tsc: accepts
// node: exits without output.
// pin: rejects with the same S100 diagnostic.
// expected-error: S100 at line 9
function f(m: Map<string, string>): void { switch(m.get("mode")) { case "fast": break; default: break; } }
export function main(): void {}
