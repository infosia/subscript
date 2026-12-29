// corpus: reject/r712-lambda-default-loc-lam-capture
// purpose: Reject a stored operand in a lambda default (§438).
// exercises: lambda, parameter-default
// questions: compiler.md §438
// tsc: accepts
// pin: build stops with an internal lowering error
// expected-error: S100 at line 8
export function main(): void { let n: i32 = 0; const g = (): string | null => { n += 1; return null; }; const F = (v: string = g() ?? "d"): string => v; print(F() + F("z") + `${n}`); }
