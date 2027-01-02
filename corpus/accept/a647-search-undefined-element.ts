// corpus: accept/a647-search-undefined-element
// purpose: Searches preserve an element with the undefined spelling.
// exercises: undefined, Map.get, find, findLast, generics
// questions: compiler.md §459
// js-comparable: yes
// tsc: accepts
class A { constructor(public n: i32) {} }
@ValueType class V { constructor(public n: i32) {} }
function first<T>(xs: T[]): T | undefined { return xs.find((x: T): boolean => true); }
function last<T>(xs: T[]): T | undefined { return xs.findLast((x: T): boolean => true); }
function popOf<T>(xs: T[]): T | undefined { return xs.pop(); }
function look<T>(m: Map<string, T>, k: string): T | undefined { return m.get(k); }
export function main(): void {
  {
    const xs: (A | undefined)[] = [new A(7), undefined];
    const m = new Map<string, A | undefined>();
    m.set("hit", new A(7)); m.set("stored", undefined);
    { const r = m.get("hit"); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = m.get("miss"); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = m.get("stored"); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = xs.find((x: A | undefined): boolean => x !== undefined); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = xs.find((x: A | undefined): boolean => false); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = xs.find((x: A | undefined): boolean => x === undefined); print(`${r === undefined}`); print(`${r?.n ?? -1}`); }
    { const r = xs.findLast((x: A | undefined): boolean => x !== undefined); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = xs.findLast((x: A | undefined): boolean => false); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = xs.findLast((x: A | undefined): boolean => x === undefined); print(`${r === undefined}`); print(`${r?.n ?? -1}`); }
    { const r = first(xs); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = look(m, "hit"); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const empty: (A | undefined)[] = []; print(`${first(empty) === undefined}`); print(`${last(empty) === undefined}`); }
    { const stored: (A | undefined)[] = [undefined]; print(`${first(stored) === undefined}`); print(`${last(stored) === undefined}`); }
    print(`${look(m, "miss") === undefined}`); print(`${look(m, "stored") === undefined}`);
  }
  {
    const xs: (string | undefined)[] = ["abc", undefined];
    const m = new Map<string, string | undefined>();
    m.set("hit", "abc"); m.set("stored", undefined);
    { const r = m.get("hit"); print(`${r === undefined}`); if (r !== undefined) print(`${r.length}`); print(`${r?.length ?? -1}`); }
    { const r = m.get("miss"); print(`${r === undefined}`); if (r !== undefined) print(`${r.length}`); print(`${r?.length ?? -1}`); }
    { const r = m.get("stored"); print(`${r === undefined}`); if (r !== undefined) print(`${r.length}`); print(`${r?.length ?? -1}`); }
    { const r = xs.find((x: string | undefined): boolean => x !== undefined); print(`${r === undefined}`); if (r !== undefined) print(`${r.length}`); print(`${r?.length ?? -1}`); }
    { const r = xs.find((x: string | undefined): boolean => false); print(`${r === undefined}`); if (r !== undefined) print(`${r.length}`); print(`${r?.length ?? -1}`); }
    { const r = xs.find((x: string | undefined): boolean => x === undefined); print(`${r === undefined}`); print(`${r?.length ?? -1}`); }
    { const r = xs.findLast((x: string | undefined): boolean => x !== undefined); print(`${r === undefined}`); if (r !== undefined) print(`${r.length}`); print(`${r?.length ?? -1}`); }
    { const r = xs.findLast((x: string | undefined): boolean => false); print(`${r === undefined}`); if (r !== undefined) print(`${r.length}`); print(`${r?.length ?? -1}`); }
    { const r = xs.findLast((x: string | undefined): boolean => x === undefined); print(`${r === undefined}`); print(`${r?.length ?? -1}`); }
    { const r = first(xs); print(`${r === undefined}`); if (r !== undefined) print(`${r.length}`); print(`${r?.length ?? -1}`); }
    { const r = look(m, "hit"); print(`${r === undefined}`); if (r !== undefined) print(`${r.length}`); print(`${r?.length ?? -1}`); }
    { const empty: (string | undefined)[] = []; print(`${first(empty) === undefined}`); print(`${last(empty) === undefined}`); }
    { const stored: (string | undefined)[] = [undefined]; print(`${first(stored) === undefined}`); print(`${last(stored) === undefined}`); }
    print(`${look(m, "miss") === undefined}`); print(`${look(m, "stored") === undefined}`);
  }
  {
    const xs: (V | undefined)[] = [new V(9), undefined];
    const m = new Map<string, V | undefined>();
    m.set("hit", new V(9)); m.set("stored", undefined);
    { const r = m.get("hit"); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = m.get("miss"); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = m.get("stored"); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = xs.find((x: V | undefined): boolean => x !== undefined); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = xs.find((x: V | undefined): boolean => false); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = xs.find((x: V | undefined): boolean => x === undefined); print(`${r === undefined}`); print(`${r?.n ?? -1}`); }
    { const r = xs.findLast((x: V | undefined): boolean => x !== undefined); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = xs.findLast((x: V | undefined): boolean => false); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = xs.findLast((x: V | undefined): boolean => x === undefined); print(`${r === undefined}`); print(`${r?.n ?? -1}`); }
    { const r = first(xs); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const r = look(m, "hit"); print(`${r === undefined}`); if (r !== undefined) print(`${r.n}`); print(`${r?.n ?? -1}`); }
    { const empty: (V | undefined)[] = []; print(`${first(empty) === undefined}`); print(`${last(empty) === undefined}`); }
    { const stored: (V | undefined)[] = [undefined]; print(`${first(stored) === undefined}`); print(`${last(stored) === undefined}`); }
    print(`${look(m, "miss") === undefined}`); print(`${look(m, "stored") === undefined}`);
  }
  {
    const q: (A | undefined)[] = [new A(1)];
    let x: A | undefined = undefined;
    while ((x = q.shift()) !== undefined) { print(`${x.n}`); }
    print(`${popOf(q) === undefined}`);
    const words: (string | undefined)[] = ["word"];
    let word: string | undefined = undefined;
    while ((word = words.shift()) !== undefined) { print(word); }
    print(`${words.pop() === undefined}`);
    const values: (V | undefined)[] = [new V(1), new V(2)];
    let v: V | undefined = undefined;
    while ((v = values.shift()) !== undefined) { print(`${v.n}`); }
    print(`${values.pop() === undefined}`);
  }
}
