// corpus: reject/r619-cursor-null-other-source-loop
// purpose: A copied cursor keeps the TypeScript null type.
// exercises: lambda, narrowing, nullable-reference
// questions: compiler.md §398 rules 1 to 3
// tsc: rejects TS2322, TS2339; js-comparable: no
// expected-error: S011 at line 12
class N { v: i32 = 1; next: N | null = null; }
export function main(): void {
  let head: N | null = null;
  const push = (): void => { head = new N(); };
  push();
  let cur = head; const o = new N(); while (cur !== null) { print(`${cur.v}`); cur = o.next; }
}
