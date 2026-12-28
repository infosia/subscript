// corpus: reject/r704-s436-constructor-default
// purpose: Reject a default on a constructor overload signature (§436).
// exercises: parameter
// questions: compiler.md §436
// tsc: rejects TS2371
// pin: accepts
// expected-error: S100 at line 8
class C { v: i32; constructor(a: i32 = 3); constructor(a: i32) { this.v = a; } }
export function main(): void {}
