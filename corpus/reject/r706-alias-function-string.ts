// corpus: reject/r706-alias-function-string
// purpose: Reject implicit representation changes (§437.2).
// exercises: string-alias
// questions: compiler.md §437
// tsc: accepts
// expected-error: S100 at line 8
type A="x"|"y";
function f():A {return "x";} const g:()=>string=f;
export function main():void {}
