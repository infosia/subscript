// corpus: accept/a592-nullable-alias-element-copy
// purpose: Convert copied null elements to the result representation (§433 rule 7).
// exercises: spread, Array.from, nullable, string-alias
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A = CEnum<{x:3;y:7}>;
function nulls(): null[] { return [null, null]; }
function show(xs: (A | null)[]): void {
  for (const x of xs) {
    switch (x) { case null: print("null"); break; case "x": print("x"); break; case "y": print("y"); break; }
  }
}
function result(): (A | null)[] { return [...nulls()]; }
class Holder { row: (A | null)[] = [...nulls(), "y"]; }
export function main(): void {
  const n: null[] = [null, null];
  const fixed: FixedArray<null, 2> = [null, null];
  const set = new Set<string>(); set.add("x");
  show([...fixed]); show(Array.from<A | null>(fixed));
  const strings: (string | null)[] = [...set];
  for (const item of strings) { if (item !== null) print(item); }
  const m: A = "y";
  const a: A[] = ["x"];
  const nullable: (A | null)[] = [null, "x"];
  const rows: (A | null)[][] = [
    [m, ...n], [...n, m], [...n], [...Array.of(null)], [...nulls()],
    [...nullable], [...a], [...n, ...nulls()], Array.from<A | null>(n)
  ];
  for (const row of rows) show(row);
  show([...n]); show(result()); show(new Holder().row);
  const nested: (A | null)[][] = [[...n]]; show(nested[0]);
  const fs: (((v: i32) => i32) | null)[] = [...n, (v) => v];
  print(`${fs.length} ${fs[0] === null} ${fs[2] !== null}`);
}
