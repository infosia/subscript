// corpus: reject/r692-nullable-alias-get
// purpose: Check nullable operation parity (§433 rule 3).
// exercises: nullable, string-alias
// questions: compiler.md §433
// tsc: accepts
// expected-error: S014 at line 7
type A="x"|"y"; function f(p:A|null):void{const m=new Map<string,A|null>();m.get("k");}
export function main():void{}
