// corpus: accept/a594-nullable-alias-inferred-box
// purpose: Infer nullable alias arguments from parameters without narrowing (§433 acceptance 1).
// exercises: nullable, string-alias, generics, inference
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A = "x" | "y";
type W = CEnum<{x:3;y:7}>;
class Box<T> { constructor(public value: T) {} }
function id<T>(value: T): T { return value; }
function plain(p: A | null): void {
  const values: (A | null)[] = [id(p), new Box(p).value];
  for (const value of values) {
    switch (value) { case null: print("null"); break; case "x": print("x"); break; case "y": print("y"); break; }
  }
}
function wire(p: W | null): void {
  const values: (W | null)[] = [id(p), new Box(p).value];
  for (const value of values) {
    switch (value) { case null: print("null"); break; case "x": print("x"); break; case "y": print("y"); break; }
  }
}
export function main(): void {
  plain("y"); plain(null); wire("y"); wire(null);
}
