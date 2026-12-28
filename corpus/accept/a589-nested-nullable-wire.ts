// corpus: accept/a589-nested-nullable-wire
// purpose: Check each nested null store (§433 rule 5).
// exercises: nullable, string-alias, array, generics, Map
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A=CEnum<{x:3;y:0}>; type B=CEnum<{x:-2147483648;z:2}>;
function p():A|null{return "x";} function n():A|null{return null;} function flag():boolean{return true;} class Box<T>{constructor(public v:T){} set(v:T):void{this.v=v;}} function def(v:A|null=null):A|null{return v;}
function test0():void {let xs:(A|null)[]=["x"];const ys: (A|null)[] = [null]; xs=ys;for(const x of xs)print(`${x===null}`);}
function test1():void {let xs:(A|null)[]=["x"];let q:B|null=flag()?"x":null; xs.push(q=null);for(const x of xs)print(`${x===null}`);}
function test2():void {let xs:(A|null)[]=["x"];const b=new Box<A|null>(null); b.set(null); xs=[b.v];for(const x of xs)print(`${x===null}`);}
function test3():void {let xs:(A|null)[]=["x"];const us:(B|null)[]=["x"];us[0]=xs[0]=null;print(`${us[0]===null}`);for(const x of xs)print(`${x===null}`);}
function test4():void {let xs:(A|null)[]=["x"];xs=[flag()?null:"x"];for(const x of xs)print(`${x===null}`);}
function test5():void {let xs:(A|null)[]=["x"];xs=[def()];for(const x of xs)print(`${x===null}`);}
function test6():void {let xs:(A|null)[]=["x"];xs.fill(null);for(const x of xs)print(`${x===null}`);}
function test7():void {let xs:(A|null)[]=["x"];const ys=[p(),n()]; xs=ys;for(const x of xs)print(`${x===null}`);}
function test8():void {let xs:(A|null)[]=["x"];const m=new Map<string,A|null>();m.set("k",null); xs=[]; for(const v of m.values()) xs.push(v);for(const x of xs)print(`${x===null}`);}
function test9():void {let xs:(A|null)[]=["x"];xs.push(null);for(const x of xs)print(`${x===null}`);}
function test10():void {let xs:(A|null)[]=["x"];xs[0]=null;for(const x of xs)print(`${x===null}`);}
function test11():void {let xs:(A|null)[]=["x"];const ws:(B|null)[]=["x"]; ws.push(null); xs.push(null); print(`${ws[1]===null}`);for(const x of xs)print(`${x===null}`);}
function test12():void {let xs:(A|null)[]=["x"];xs.unshift(null);for(const x of xs)print(`${x===null}`);}
function operations():void {
  const xs:(A|null)[]=["x",null,"y"];
  const fixed:FixedArray<A|null,2>=[null,"x"];
  const nested:(A|null)[][]=[xs];
  print(`${fixed[0]===null} ${nested[0][1]===null}`);
  print(`${xs.includes(null)} ${xs.indexOf(null)} ${xs.lastIndexOf(null)}`);
  xs.reverse(); xs.copyWithin(0,1,2);
  for(const q of xs.slice().concat(xs).filter(q=>q===null).map(q=>q)) print(`${q===null}`);
  print(`${xs.some(q=>q===null)} ${xs.every(q=>q===null)}`);
  print(`${xs.reduce((acc,q)=>acc+(q===null?1:0),0)}`);
  print(`${xs.pop()===null} ${xs.shift()===null}`);
  for(const q of [p(),n()]) { if(q!==null)print(q); else print("null"); print(q??"y"); switch(q){case null:print("N");break;case "x":print("X");break;case "y":print("Y");break;} }
  const map=new Map<string,A|null>();map.set("k",null);print(`${map.getOr("k","x")===null} ${map.getOr("missing","x")==="x"}`);print(`${map.has("k")}`);for(const q of map.values())print(`${q===null}`);print(`${map.delete("k")}`);
  const text=JSON.stringify(fixed);print(text);print(JSON.stringify(JSON.parse<FixedArray<A|null,2>>(text)));
  const box=JSON.parse<Box<A|null>>('{"v":null}');print(`${box.v===null}`);
}
export function main():void {operations();test0();test1();test2();test3();test4();test5();test6();test7();test8();test9();test10();test11();test12();}
