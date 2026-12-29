// corpus: accept/a609-alias-joined-values
// purpose: Check converted assignment values and string joins (§437).
// observable: Members retain text and null retains absence.
// exercises: string-alias, nullable, assignment, optional-chain
// questions: compiler.md §437
// tsc: accepts; js-comparable: yes
type A_plain="x"|"y";
function a_plain():A_plain{return "x";}
function n1_plain():A_plain|null{return "y";}
function n0_plain():A_plain|null{return null;}
function sn_plain(b:boolean):string|null{return b?"t":null;}
function s_plain():string{return "q";}
let g_plain:string|null=null;
class D_plain { o:A_plain|null="y"; k:A_plain="x"; v:string|null=null; w:string|null=null; method():A_plain{return "x";} }
function gd_plain():D_plain|null{return new D_plain();}
function sh_plain(x:string|null):void{print(x??"none");}
export function run_plain():void{
let p:string|null=null; let q:string|null=null;
sh_plain(p=n0_plain()); sh_plain(p=q=n1_plain()); sh_plain(g_plain=n1_plain());
const h=new D_plain(); sh_plain(h.v=h.w=n1_plain());
const xs:Array<string|null>=[null]; sh_plain(xs[0]=n1_plain());
const f=()=>p=n1_plain(); sh_plain(f());
if((p=n1_plain())===s_plain()) print("equal");
switch(p=n1_plain()){case "y":print("switch");break;default:print("other");}
sh_plain(gd_plain()?.o??"none"); sh_plain(gd_plain()?.k??"none"); sh_plain(gd_plain()?.method()??"none");
sh_plain(true?a_plain():sn_plain(true)); sh_plain(false?sn_plain(false):a_plain());
sh_plain(n1_plain()??sn_plain(false)); sh_plain(sn_plain(false)??n1_plain()); sh_plain(n0_plain()??sn_plain(false)??a_plain());
sh_plain([sn_plain(false),a_plain()][0]);
print(`${a_plain()==s_plain()}`); print(`${n1_plain()!=sn_plain(false)}`);
}
type A_wire=CEnum<{x:3;y:7}>;
function a_wire():A_wire{return "x";}
function n1_wire():A_wire|null{return "y";}
function n0_wire():A_wire|null{return null;}
function sn_wire(b:boolean):string|null{return b?"t":null;}
function s_wire():string{return "q";}
let g_wire:string|null=null;
class D_wire { o:A_wire|null="y"; k:A_wire="x"; v:string|null=null; w:string|null=null; method():A_wire{return "x";} }
function gd_wire():D_wire|null{return new D_wire();}
function sh_wire(x:string|null):void{print(x??"none");}
export function run_wire():void{
let p:string|null=null; let q:string|null=null;
sh_wire(p=n0_wire()); sh_wire(p=q=n1_wire()); sh_wire(g_wire=n1_wire());
const h=new D_wire(); sh_wire(h.v=h.w=n1_wire());
const xs:Array<string|null>=[null]; sh_wire(xs[0]=n1_wire());
const f=()=>p=n1_wire(); sh_wire(f());
if((p=n1_wire())===s_wire()) print("equal");
switch(p=n1_wire()){case "y":print("switch");break;default:print("other");}
sh_wire(gd_wire()?.o??"none"); sh_wire(gd_wire()?.k??"none"); sh_wire(gd_wire()?.method()??"none");
sh_wire(true?a_wire():sn_wire(true)); sh_wire(false?sn_wire(false):a_wire());
sh_wire(n1_wire()??sn_wire(false)); sh_wire(sn_wire(false)??n1_wire()); sh_wire(n0_wire()??sn_wire(false)??a_wire());
sh_wire([sn_wire(false),a_wire()][0]);
print(`${a_wire()==s_wire()}`); print(`${n1_wire()!=sn_wire(false)}`);
}
export function main():void{run_plain();run_wire();}
