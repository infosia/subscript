// corpus: reject/r713-lambda-default-local-lambda-qq
// purpose: Reject a stored operand in a lambda default (§438).
// exercises: lambda, parameter-default
// questions: compiler.md §438
// tsc: accepts
// pin: runs
// expected-error: S100 at line 9
function gns(): string | null { return null; }
export function main(): void { const F = (v: string = gns() ?? "d"): string => v; print(F()); }
