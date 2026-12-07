// corpus: accept/a553-a-nullable-value-class-copies
// purpose: compiler.md §409: boxing and unboxing copy values.
// exercises: nullable, value-class, alignment, array
// questions: compiler.md §409 rules 2 and 5
// tsc: accepts; js-comparable: no C2: Value classes copy.
@ValueType({ align: 16 })
class Item { constructor(public n: i32) {} }
class Holder { nullable: (Item | null)[] = [null, null]; values: FixedArray<Item, 2> = [new Item(81), new Item(82)]; }
export function main(): void {
  const source = new Item(3);
  let box: Item | null = source;
  if (box !== null) box.n = 5;
  print(`source=${source.n}`);
  if (box !== null) {
    const copy = box;
    copy.n = 7;
    print(`box=${box.n}`);
    print(`copy=${copy.n}`);
  }
  const items: (Item | null)[] = [new Item(11), new Item(22), new Item(33)];
  for (let i = 0; i < items.length; i++) {
    const item = items[i];
    if (item !== null) print(`${item.n}`);
  }
  const sources: Item[] = [new Item(51), new Item(52)];
  const spread: (Item | null)[] = [...sources];
  for (const item of spread) if (item !== null) print(`${item.n}`);
  const map = new Map<i32, Item | null>();
  const fallback = map.getOr(2, new Item(61));
  if (fallback !== null) print(`${fallback.n}`);
  const filled: (Item | null)[] = [null, null];
  filled.fill(source);
  const a0 = filled[0];
  if (a0 !== null) a0.n = 10;
  for (const item of filled) if (item !== null) print(`${item.n}`);
  print(`source=${source.n}`);
  const fx: FixedArray<Item, 2> = [new Item(71), new Item(72)];
  const copied: (Item | null)[] = [...fx];
  for (const item of copied) if (item !== null) print(`${item.n}`);
  const holder = new Holder();
  const fields: (Item | null)[] = [...holder.values];
  for (const item of fields) if (item !== null) print(`${item.n}`);
  const ranged: (Item | null)[] = [null, null, null, null];
  ranged.fill(source, 1, 3);
  const r = ranged[1];
  if (r !== null) r.n = 91;
  for (const item of ranged) if (item !== null) print(`${item.n}`);
  ranged.fill(source, -3, -1);
  const nr = ranged[1];
  if (nr !== null) nr.n = 92;
  for (const item of ranged) if (item !== null) print(`${item.n}`);
  holder.nullable.fill(source);
  const field = holder.nullable[0];
  if (field !== null) field.n = 93;
  for (const item of holder.nullable) if (item !== null) print(`${item.n}`);
  const mixed: (Item | null)[] = [new Item(94), ...fx, new Item(95), ...sources];
  for (const item of mixed) if (item !== null) print(`${item.n}`);
}
