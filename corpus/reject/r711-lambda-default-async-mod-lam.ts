// corpus: reject/r711-lambda-default-async-mod-lam
// purpose: Reject a stored operand in a lambda default (§438).
// exercises: lambda, parameter-default
// questions: compiler.md §438
// tsc: accepts
// pin: build stops with an internal lowering error
// expected-error: S100 at line 9
function gns(): string | null { return null; }
const F = async (v: string = gns() ?? "d"): Promise<string> => v; export async function main(): Promise<void> { print(await F()); }
