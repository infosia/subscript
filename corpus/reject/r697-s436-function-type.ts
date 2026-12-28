// corpus: reject/r697-s436-function-type
// purpose: Reject a default on a function type parameter (§436).
// exercises: parameter
// questions: compiler.md §436
// tsc: rejects TS2371
// pin: accepts
// expected-error: S100 at line 8
type F=(x:i32=3)=>i32; export function main():void{}
