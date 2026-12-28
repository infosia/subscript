// corpus: accept/a597-nullable-alias-copy-contexts
// purpose: Check absence copies in initializer contexts (§433).
// exercises: array, nullable, generic
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
type W = CEnum<{x:3;y:7}>;
const ns: null[] = [null];
const moduleRow: (A | null)[] = ["x", ...ns];
class Rows { static row: (W | null)[] = ["y", ...ns]; }
function copy<T>(xs:T[]):T[] { return [...xs]; }
function source():null[] { print("source"); return ns; }
function defaults(xs:(A | null)[] = ["y", ...ns]):void { for(const x of xs) show(x); }
function show(x:A | null):void { switch(x) { case null: print("null"); break; case "x": print("x"); break; case "y": print("y"); break; } }
function wire(x:W | null):void { switch(x) { case null: print("null"); break; case "x": print("x"); break; case "y": print("y"); break; } }
export function main():void {
 defaults(); for(const x of moduleRow) show(x); for(const x of Rows.row) wire(x);
 const closure = ():void => { const xs:(W | null)[] = ["x", ...ns]; for(const x of xs) wire(x); }; closure();
 const generic:(A | null)[] = ["y", ...copy<null>(ns)]; for(const x of generic) show(x);
 const once:(W | null)[] = ["x", ...source()]; for(const x of once) wire(x);
}
