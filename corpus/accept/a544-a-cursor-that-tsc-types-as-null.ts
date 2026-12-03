// corpus: accept/a544-a-cursor-that-tsc-types-as-null
// purpose: An explicit type permits a cursor store.
// exercises: lambda, narrowing, nullable-reference
// questions: compiler.md §398 rules 1 and 4
// tsc: accepts; js-comparable: yes
class N { v: i32 = 1; next: N | null = null; }
function mk(): N | null { return new N(); }
export function main(): void {
  let head: N | null = null;
  const push = (): void => { head = new N(); };
  push();
  let empty = head; if (empty === null) { print("empty"); }
  let cleared = head; cleared = null; print(`${cleared === null}`);
  let typed: N | null = head; typed = new N(); print(`${typed.v}`);
  let cur = mk(); while (cur !== null) { print(`${cur.v}`); cur = cur.next; }
}
