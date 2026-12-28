// corpus: reject/r701-s436-wire-method
// purpose: Reject null for an optional wire alias method parameter (§436).
// exercises: parameter, string-alias
// questions: compiler.md §436
// tsc: rejects TS2345
// pin: accepts
// expected-error: S100 at line 8
type A=CEnum<{x:0;y:1}>;class C { o(v?:A):void{} } new C().o(null); export function main():void{}
