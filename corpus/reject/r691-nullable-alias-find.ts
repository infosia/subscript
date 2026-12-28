// corpus: reject/r691-nullable-alias-find
// purpose: Check nullable operation parity (§433 rule 3).
// exercises: nullable, string-alias
// questions: compiler.md §433
// tsc: accepts
// expected-error: S014 at line 7
type A="x"|"y"; function f(p:A|null):void{const xs:(A|null)[]=["x",null];xs.find(x=>x===null);}
export function main():void{}
