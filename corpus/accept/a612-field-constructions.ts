// corpus: accept/a612-field-constructions
// purpose: Check stored operands (compiler.md §439 rule 3).
// observable: Values and operand call counts.
// exercises: initializer, stored-operand
// questions: compiler.md §439
// tsc: accepts; js-comparable: yes
let calls: i32 = 0;
function gns(): string | null { calls += 1; return calls % 3 === 0 ? "hit" : null; }
class C { v: string = gns() ?? "fd"; w: string = gns() ?? this.v; }
class G<T> { t: T; tag: string = gns() ?? "gd"; constructor(t: T) { this.t = t; } }
const TOP: C = new C();
const PAIR: C[] = [new C(), new C()];
function mk(tag: string = gns() ?? "mk"): C { return new C(); }
async function step(): Promise<string> { return "s"; }
function* gen(): Generator<string> { for (let i: i32 = 0; i < 2; i += 1) { const c = new C(); yield c.v; switch (c.w) { case gns() ?? "fd": yield "a"; break; default: yield "b"; } } }
export async function main(): Promise<void> {
  print(`${TOP.v}${TOP.w} ${PAIR[0].v}${PAIR[1].w} ${calls}`);
  for (let i: i32 = 0; i < 3; i += 1) { const c = new C(); print(`${c.v} ${c.w}`); }

  const a = new C(); const s = await step(); const b = new C(); print(`${a.v}${s}${b.w}`);
  const g1 = new G<i32>(1); const g2 = new G<string>("z"); print(`${g1.tag} ${g2.tag} ${mk().v}`);
  for (const v of gen()) { print(v); }
  const f = (): C => new C(); print(`${f().v} ${f().w} ${calls}`);
}
