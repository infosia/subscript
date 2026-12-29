// corpus: accept/a613-nested-initializers
// purpose: Check stored operands (compiler.md §439 rule 3).
// observable: Values and operand call counts.
// exercises: initializer, stored-operand
// questions: compiler.md §439
// tsc: accepts; js-comparable: yes
let calls: i32 = 0;
function gns(): string | null { calls += 1; return calls % 4 === 0 ? "hit" : null; }
class K { s: string | null = null; k: K | null = null; }
function gk(): K | null { calls += 1; return new K(); }
const m: Map<string, i32[]> = new Map<string, i32[]>();
const N1: string = gk()?.k?.s ?? gns() ?? "deep";
const N2: string[] = [gns() ?? "e0", gns() ?? "e1"];
const N3: () => string = (): string => gns() ?? "lam";
const N5: i32 = (m.get("k") ?? [1, 2, 3]).length;
class G<T> {
  items: T[] = [];
  label: string = gns() ?? "gl";
  add(x: T, tag: string = gns() ?? this.label): string { this.items.push(x); return tag; }
}
async function later(): Promise<string> { return "L"; }
async function flow(s: string, v: string = gns() ?? "fv"): Promise<string> {
  const x = await later();
  switch (s) { case gns() ?? "q": return x + v + "1"; case gk()?.s ?? "z": return x + v + "2"; default: return x + v + "3"; }
}
export async function main(): Promise<void> {
  print(`${N1} ${N2[0]}${N2[1]} ${N3()} ${N5} ${calls}`);
  const g = new G<i32>(); print(`${g.label} ${g.add(1)} ${g.add(2, "t")} ${g.items.length}`);
  const h = new G<string>(); print(`${h.add("a")} ${calls}`);
  print(`${await flow("z")} ${await flow("q", "w")} ${await flow("n")} ${calls}`);
  for (let i: i32 = 0; i < 3; i += 1) { const L = (v: string = gns() ?? `l${i}`): string => v; print(L()); }
}
