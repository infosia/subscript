// corpus: reject/r694-s436-interface-unused
// purpose: Reject a default on an unused interface method (§436).
// exercises: parameter
// questions: compiler.md §436
// tsc: rejects TS2371
// pin: accepts
// expected-error: S100 at line 8
interface I { m(x:i32=3):i32; } export function main():void{}
