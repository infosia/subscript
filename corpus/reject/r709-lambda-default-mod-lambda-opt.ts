// corpus: reject/r709-lambda-default-mod-lambda-opt
// purpose: Reject a stored operand in a lambda default (§438).
// exercises: lambda, parameter-default
// questions: compiler.md §438
// tsc: accepts
// pin: build stops with an internal lowering error
// expected-error: S100 at line 9
class K { s: string | null = null; } function gk(): K | null { return null; }
const F = (v: i32 = gk()?.s?.length ?? 3): i32 => v; export function main(): void { print(`${F()}`); }
