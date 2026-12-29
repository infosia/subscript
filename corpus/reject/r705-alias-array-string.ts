// corpus: reject/r705-alias-array-string
// purpose: Reject implicit representation changes (§437.2).
// exercises: string-alias
// questions: compiler.md §437
// tsc: accepts
// expected-error: S100 at line 8
type A="x"|"y";
function f(xs:A[]):void {const ys:string[]=xs;}
export function main():void {}
