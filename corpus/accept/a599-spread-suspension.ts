// corpus: accept/a599-spread-suspension
// purpose: Keep the partial spread result across suspension (§434).
// exercises: array-spread, evaluation-order
// questions: compiler.md §434
// tsc: accepts; js-comparable: no C8: The Context memory API has no JavaScript shim.
async function change(xs: i32[]): Promise<i32> { xs.push(9); return 2; }
async function test(): Promise<void> {
 const xs: i32[] = [1];
 const result = [...xs, await change(xs), ...xs];
 print(result.join(","));
}
function write(xs: i32[]): i32 { xs.push(9); return 2; }
function* testGen(xs: i32[]): Generator<i32> {
 const result = [...xs, write(xs), ...xs];
 yield result.length;
 print(result.join(","));
}
class Item {
 value: string;
 constructor(value: string) { this.value = value; }
}
async function changeStrings(xs: string[]): Promise<string> {
 await Context.suspend();
 Context.collect();
 xs[0] = "changed";
 xs.push("last");
 return "middle";
}
async function changeItems(xs: Item[]): Promise<Item> {
 await Context.suspend();
 Context.collect();
 xs[0] = new Item("changed");
 xs.push(new Item("last"));
 return new Item("middle");
}
async function testOwners(): Promise<void> {
 const strings: string[] = ["first".concat("-string")];
 const sr = [...strings, await changeStrings(strings), ...strings];
 print(sr.join(","));
 const items: Item[] = [new Item("first-item")];
 const cr = [...items, await changeItems(items), ...items];
 for (const item of cr) print(item.value);
}
export async function main(): Promise<void> {
 await test();
 await testOwners();
 const xs: i32[] = [1];
 const g = testGen(xs);
 print(`${g.next().value}`);
 xs.push(9);
 g.next();
}
