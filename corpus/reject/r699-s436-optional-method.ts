// corpus: reject/r699-s436-optional-method
// purpose: Reject null for an optional alias method parameter (§436).
// exercises: parameter, string-alias
// questions: compiler.md §436
// tsc: rejects TS2345
// pin: accepts
// expected-error: S100 at line 8
type A="x"|"y"; class C { o(v?:A):void{} } new C().o(null); export function main():void{}
