// corpus: reject/r700-s436-wire-function
// purpose: Reject null for an optional wire alias function parameter (§436).
// exercises: parameter, string-alias
// questions: compiler.md §436
// tsc: rejects TS2345
// pin: accepts
// expected-error: S100 at line 8
type A=CEnum<{x:0;y:1}>;function o(v?:A):void{} o(null); export function main():void{}
