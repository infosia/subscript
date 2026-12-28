// corpus: reject/r676-switch-nullable-assignment
// purpose: Reject an unassigned local after a nullable switch.
// exercises: nullable, switch
// questions: compiler.md §428
// tsc: rejects TS2454
// expected-error: S100 at line 8
type A = "x" | "y";
function f(a: A | null): string { let r: string; switch(a) { case "x": r = "X"; break; case "y": r = "Y"; break; } return r; }
export function main(): void {}
