// corpus: reject/r707-nullable-alias-nonmember
// purpose: Reject a non-member comparison (§437).
// exercises: string-alias, nullable
// questions: compiler.md §437
// tsc: rejects TS2367
// expected-error: S100 at line 9
type A="x"|"y";
function n():A|null{return "x";}
export function main():void{print(`${n()==="typo"}`);}
