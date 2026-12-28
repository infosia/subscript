// corpus: reject/r675-switch-nullable-string-label
// purpose: Reject an unsupported switch operand.
// exercises: nullable, switch
// questions: compiler.md §428
// tsc: accepts
// node: exits without output.
// expected-error: S100 at line 8
function f(a: string | null, m: Map<string, string>): void { switch(a) { case m.get("k"): break; default: break; } }
export function main(): void {}
