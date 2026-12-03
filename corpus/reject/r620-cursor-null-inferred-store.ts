// corpus: reject/r620-cursor-null-inferred-store
// purpose: A copied cursor keeps the TypeScript null type.
// exercises: lambda, narrowing, nullable-reference
// questions: compiler.md §398 rules 1 to 3
// tsc: rejects TS2322, TS18047; js-comparable: no
// expected-error: S011 at line 12
class N { v: i32 = 1; next: N | null = null; }
export function main(): void {
  let head: N | null = null;
  const push = (): void => { head = new N(); };
  push();
  let cur = head; cur = new N(); print(`${cur.v}`);
}
