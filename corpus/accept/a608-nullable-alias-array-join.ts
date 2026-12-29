// corpus: accept/a608-nullable-alias-array-join
// purpose: Check inferred array joins for nullable aliases (§437 rules 2 and 3).
// observable: Each member and absence retains its text in either order.
// exercises: string-alias, nullable, array-literal
// questions: compiler.md §437
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
type W = CEnum<{x:3;y:7}>;
function pn(b:boolean):A|null {return b?null:"y";}
function wn(b:boolean):W|null {return b?null:"y";}
function rs():string {return "tail";}
export function main():void {
 const xs=[pn(true),rs()]; print(xs[0] ?? "N"); print(xs[1] ?? "N");
 const ys=[rs(),pn(false)]; print(ys[0] ?? "N"); print(ys[1] ?? "N");
 const ws=[wn(true),rs()]; print(ws[0] ?? "N"); print(ws[1] ?? "N");
 const vs=[rs(),wn(false)]; print(vs[0] ?? "N"); print(vs[1] ?? "N");
}
