// corpus: reject/r708-lambda-default-mod-lambda-qq
// purpose: Reject a stored operand in a lambda default (§438).
// exercises: lambda, parameter-default
// questions: compiler.md §438
// tsc: accepts
// pin: build stops with an internal lowering error
// expected-error: S100 at line 9
function gns(): string | null { return null; }
const F = (v: string = gns() ?? "d"): string => v; export function main(): void { print(F()); }
