// corpus: reject/r710-lambda-default-mod-lambda-lor
// purpose: Reject a stored operand in a lambda default (§438).
// exercises: lambda, parameter-default
// questions: compiler.md §438
// tsc: accepts
// pin: build stops with an internal lowering error
// expected-error: S100 at line 8
class B { n: boolean = false; } const b = new B(); function gb(): B { return b; } const F = (v: boolean = (gb().n ||= true)): boolean => v; export function main(): void { print(`${F()}`); }
