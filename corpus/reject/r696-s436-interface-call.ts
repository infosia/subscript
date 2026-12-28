// corpus: reject/r696-s436-interface-call
// purpose: Reject a call as an interface method parameter default (§436).
// exercises: parameter
// questions: compiler.md §436
// tsc: rejects TS2371
// pin: accepts
// expected-error: S100 at line 8
function side():i32{return 3;} interface I { m(x:i32=side()):i32; } export function main():void{}
