// corpus: accept/a600-spread-fixed-owners
// purpose: Acquire fixed spread owners before later calls (§434).
// exercises: array-spread, async, generator
// questions: compiler.md §434
// tsc: accepts; js-comparable: no C8: Context.suspend has no JavaScript shim.
async function j(i: i32): Promise<i32> { await Context.suspend(); return i; }
function* g(i: i32): Generator<i32> { yield i; yield i + 1; }
function pair(): FixedArray<Generator<i32>, 2> { return [g(1), g(2)]; }
class Holder {
  xs: FixedArray<Promise<i32>, 2>;
  constructor() { this.xs = [j(4), j(5)]; }
}
async function aw(value: Promise<i32>): Promise<i32> { return await value; }
export async function main(): Promise<void> {
  const r2 = [...pair(), g(3)];
  for (const z of r2) for (const v of z) print(`${v}`);
  const fx: FixedArray<Promise<i32>, 2> = [j(1), j(2)];
  const r = await Promise.all([...fx, j(3), ...fx]);
  print(r.join(","));
  const simple = await Promise.all([...fx, j(3)]);
  print(simple.join(","));
  const o = new Holder();
  const vv = o.xs[0];
  const field = await Promise.all([...o.xs, j(await aw(vv))]);
  print(field.join(","));
  const fresh = new Holder();
  const write = ():Promise<i32> => { fresh.xs = [j(9), j(10)]; return j(6); };
  const changed = await Promise.all([...fresh.xs, write()]);
  print(changed.join(","));
}
