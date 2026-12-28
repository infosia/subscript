// corpus: reject/r695-s436-interface-used
// purpose: Reject a default on an implemented interface method (§436).
// exercises: parameter
// questions: compiler.md §436
// tsc: rejects TS2371
// pin: accepts
// expected-error: S100 at line 8
interface I { m(x:i32=3):i32; } class C implements I { m(x:i32=3):i32{return x;} } function use<T extends I>(v:T):i32{return v.m(1);} export function main():void{}
