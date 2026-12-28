// corpus: accept/a593-nullable-alias-member-stores
// purpose: Read members after nested stores (§433 acceptance 1).
// exercises: nullable, array, Map, generics, async
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
type W = CEnum<{x:3;y:7}>;
class Box<T> { constructor(public value: T) {} }
function id<T>(value: T): T { return value; }
function text(value: A | null): void {
  switch (value) { case null: print("null"); break; case "x": print("x"); break; case "y": print("y"); break; }
}
function wire(value: W | null): void {
  switch (value) { case null: print("null"); break; case "x": print("x"); break; case "y": print("y"); break; }
}
class AsyncBox {
  async get(): Promise<A | null> { return "y"; }
}
export async function main(): Promise<void> {
  const xs: (A | null)[] = [null];
  xs[0] = "y"; text(xs[0]); xs.push("x"); text(xs[1]);
  xs.unshift("y"); text(xs[0]); xs.fill("x"); text(xs[0]);
  const m = new Map<string, A | null>(); m.set("k", "y"); text(m.getOr("k", null));
  xs.sort((a, b) => 0); text(xs.at(0));
  for (const x of xs.splice(0, 1)) text(x);
  print(`${xs.findIndex(x => x === "x")}`);
  xs.forEach(x => text(x));
  print(`${xs.reduceRight((acc, x) => acc + (x === null ? 0 : 1), 0)}`);
  for (const x of xs.flatMap(x => [x])) text(x);
  const wxs: (W | null)[] = [null];
  wxs[0] = "y"; wire(wxs[0]); wxs.push("x"); wire(wxs[1]);
  wxs.unshift("y"); wire(wxs[0]); wxs.fill("x"); wire(wxs[0]);
  const wm = new Map<string, W | null>(); wm.set("k", "y"); wire(wm.getOr("k", null));
  wxs.sort((a, b) => 0); wire(wxs.at(0));
  for (const w of wxs.splice(0, 1)) wire(w);
  print(`${wxs.findIndex(w => w === "x")}`); wxs.forEach(w => wire(w));
  print(`${wxs.reduceRight((acc, w) => acc + (w === null ? 0 : 1), 0)}`);
  for (const w of wxs.flatMap(w => [w])) wire(w);
  const p: W | null = "y"; wire(id(p)); wire(new Box(p).value);
  const ws = JSON.parse<(W | null)[]>('["y",null]');
  for (const w of ws) wire(w);
  text(await new AsyncBox().get());
  const promises: Promise<A | null>[] = [Promise.resolve<A | null>("y"), Promise.resolve<A | null>(null)];
  for (const a of await Promise.all(promises)) text(a);
}
