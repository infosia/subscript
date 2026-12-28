// corpus: reject/r703-s436-conditional
// purpose: Reject conditional null for an optional alias parameter (§436).
// exercises: parameter, string-alias
// questions: compiler.md §436
// tsc: rejects TS2345
// pin: accepts
// expected-error: S100 at line 8
type A="x"|"y"; function o(v?:A):void{} function c(b:boolean):void{o(b?null:"x");} export function main():void{}
