// corpus: accept/a554-a-nullable-boundary-value-flows
// purpose: compiler.md §409: nullable boundary values flow through yields, spreads and defaults.
// exercises: nullable, boundary-value, generator, spread, map
// questions: compiler.md §409 rules 8 and 9
// tsc: accepts; js-comparable: no C2: Value classes copy.
@ValueType({ align: 16 })
class Item { constructor(public n: i32) {} }
function* sourceValues(): Generator<Item | null> {
  yield new Item(41); yield null; yield new Item(43);
}
function* values(): Generator<SubBoundaryBoolPadded | null> {
  yield new SubBoundaryBoolPadded(true, 41, false);
  yield null;
  yield new SubBoundaryBoolPadded(false, 43, true);
}
export function main(): void {
  for (const item of sourceValues()) print(item === null ? "null" : `${item.n}`);
  for (const item of values()) print(item === null ? "null" : `${item.b}`);
  const sources: SubBoundaryBoolPadded[] = [new SubBoundaryBoolPadded(true, 51, false), new SubBoundaryBoolPadded(false, 52, true)];
  const spread: (SubBoundaryBoolPadded | null)[] = [...sources];
  for (const item of spread) if (item !== null) print(`${item.b}`);
  const map = new Map<i32, SubBoundaryBoolPadded | null>();
  const item = map.getOr(2, new SubBoundaryBoolPadded(true, 61, true));
  if (item !== null) print(`${item.b}`);
}
