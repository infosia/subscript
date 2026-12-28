// corpus: accept/a601-spread-nullable-sources
// purpose: Read nullable spread sources at their position (§434).
// exercises: array-spread, set, nullable
// questions: compiler.md §434
// tsc: accepts; js-comparable: yes
class Box { constructor(public n:i32) {} }
function pick():string|null { return null; }
export function main():void {
  const names = new Set<string>(); names.add("a");
  const all:(string|null)[]=[...names,pick()];
  for(const x of all) print(x === null ? "null" : x);
  const text:(string|null)[]=[..."a",pick()];
  for(const x of text) print(x === null ? "null" : x);
  const boxes=new Set<Box>(); boxes.add(new Box(1));
  const box=():Box|null=>null;
  const bs:(Box|null)[]=[...boxes,box()];
  for(const x of bs) print(x === null ? "null" : `${x.n}`);
  const xs:string[]=["b"];
  const fx:FixedArray<string,1>=["c"];
  const arrays:(string|null)[]=[...xs,pick(),...fx,pick()];
  for(const x of arrays) print(x === null ? "null" : x);
  const add=():string=>{names.add("z");return "b";};
  print([...names,add(),...names].join(","));
  const del=():string=>{names.delete("a");return "c";};
  print([...names,del(),...names].join(","));
}
