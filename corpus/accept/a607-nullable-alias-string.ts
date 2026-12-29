// corpus: accept/a607-nullable-alias-string
// purpose: Check nullable alias places and string comparisons (§437 rules 3 and 4).
// observable: Absence and member text reach each string place.
// exercises: string-alias, nullable, conditional
// questions: compiler.md §437
// tsc: accepts; js-comparable: yes
type A = CEnum<{x:3;y:7}>;
function pick():A {return "y";}
function pn(b:boolean):A|null {return b?null:"y";}
function sn(b:boolean):string|null {return b?null:"y";}
function rs():string {return "y";}
function show(s:string|null):string {return s ?? "N";}
class H {v:string|null=pn(false);}
function result(b:boolean):string|null {return pn(b);}
function def(v:string|null=pn(false)):string {return show(v);}
async function ar():Promise<string|null> {return pn(false);}
async function test(b:boolean):Promise<void> {
 print(show(pn(b)));
 let v:string|null=pn(b); print(show(v)); v=pn(!b); print(show(v));
 const h=new H(); h.v=pn(b); print(show(h.v));
 const xs:(string|null)[]=[pn(b)]; xs[0]=pn(!b); print(show(xs[0]));
 xs.push(pn(b)); print(show(xs[1])); xs.fill(pn(b)); print(show(xs[0]));
 const m=new Map<string,string|null>(); m.set("k",pn(b)); for(const v of m.values()) print(show(v));
 print(show(result(b))); const f=():string|null=>pn(b); print(show(f()));
 print(show(await ar())); print(def()); print(show(new H().v));
 const c:string|null=b?pn(false):sn(true); print(show(c));
 const d=b?pn(false):rs(); print(show(d)); const e=b?pn(false):sn(true); print(show(e));
 print(pick()===rs()?"T":"F");
 print(pick()!==rs()?"T":"F");
 print(rs()===pick()?"T":"F");
 print(rs()!==pick()?"T":"F");
 print(pick()===sn(b)?"T":"F");
 print(pick()!==sn(b)?"T":"F");
 print(sn(b)===pick()?"T":"F");
 print(sn(b)!==pick()?"T":"F");
 print(pn(b)===rs()?"T":"F");
 print(pn(b)!==rs()?"T":"F");
 print(rs()===pn(b)?"T":"F");
 print(rs()!==pn(b)?"T":"F");
 print(pn(b)===sn(b)?"T":"F");
 print(pn(b)!==sn(b)?"T":"F");
 print(sn(b)===pn(b)?"T":"F");
 print(sn(b)!==pn(b)?"T":"F");
}
export async function main():Promise<void> {await test(true); await test(false);}
