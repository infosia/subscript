// corpus: reject/r698-s436-optional-function
// purpose: Reject null for an optional alias function parameter (§436).
// exercises: parameter, string-alias
// questions: compiler.md §436
// tsc: rejects TS2345
// pin: accepts
// expected-error: S100 at line 8
type A="x"|"y"; function o(v?:A):void{} o(null); export function main():void{}
