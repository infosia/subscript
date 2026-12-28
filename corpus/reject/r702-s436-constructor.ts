// corpus: reject/r702-s436-constructor
// purpose: Reject null for an optional alias constructor parameter (§436).
// exercises: parameter, string-alias
// questions: compiler.md §436
// tsc: rejects TS2345
// pin: accepts
// expected-error: S100 at line 8
type A="x"|"y"; class C { constructor(v?:A){} } new C(null); export function main():void{}
