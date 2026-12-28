// corpus: reject/r693-nullable-alias-join
// purpose: Check nullable operation parity (§433 rule 3).
// exercises: nullable, string-alias
// questions: compiler.md §433
// tsc: accepts
// expected-error: S014 at line 7
type A="x"|"y"; function f(p:A|null):void{const xs:(A|null)[]=["x",null];xs.join(",");}
export function main():void{}
