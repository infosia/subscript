// corpus: accept/a611-initializer-owners
// purpose: Check stored operands (compiler.md §439 rule 3).
// observable: Values and operand call counts.
// exercises: initializer, stored-operand
// questions: compiler.md §439
// tsc: accepts; js-comparable: yes
let calls: i32 = 0;
function gns(): string | null { calls += 1; return calls % 2 === 0 ? "even" : null; }
class K { s: string | null = null; q(): string | null { return this.s; } }
function gk(): K | null { calls += 1; return null; }
const arr: string[] = ["a"];
const m: Map<string, string> = new Map<string, string>();
class B { b: boolean = false; n: string | null = null; }
const bx: B = new B();
function gb(): B { calls += 1; return bx; }
const xs: i32[] = [];
function gx(): i32[] { calls += 1; return xs; }

const G1: string = gns() ?? "d";
const om: Map<string, string[]> = new Map<string, string[]>();
let G2: string = (om.get("k") ?? arr)[0];
const G3: string = gk()?.s ?? "none";
const G4: i32 = gx().push(1, 2);
const G5: boolean = (gb().b ||= true);
const G6: string = m.get("a") ?? "nokey";

let L1: string = gns() ?? "let";
let L2: string = gk()?.s ?? "let optional";
let L3: string = m.get("a") ?? "let map";
let L4: i32 = gx().push(3, 4);
let L5: boolean = (gb().b ||= true);
class Static {
 static A: string = gns() ?? "static";
 static B: string = gk()?.s ?? "static optional";
 static C: string = m.get("a") ?? "static map";
 static D: i32 = gx().push(5, 6);
 static E: boolean = (gb().b ||= true);
}

class C {
  static S: string = gns() ?? "sd";
  v: string = gns() ?? "fd";
  w: string = (gb().n ??= "set");
  p: string;
  constructor(p: string = gns() ?? "cd") { this.p = p; }
  m(v: string = gk()?.s ?? "md"): string { return v; }
  static sm(v: string = gns() ?? "smd"): string { return v; }
}
function f(v: string = gns() ?? "pd", w: string = v + (gk()?.s ?? "!")): string { return v + w; }
function* gen(v: string = gns() ?? "gd"): Generator<string> { yield v; }
async function af(v: string = gns() ?? "ad"): Promise<string> { return v; }
function id<T>(x: T, tag: string = gns() ?? "td"): string { return tag; }
const L = (v: string = gns() ?? "ld"): string => v;
const LM = (v: string = m.get("a") ?? "lmd"): string => v;

export async function main(): Promise<void> {
  print(`${L1} ${L2} ${L3} ${L4} ${L5} ${Static.A} ${Static.B} ${Static.C} ${Static.D} ${Static.E} ${calls}`);
  print(`${G1} ${G2} ${G3} ${G4} ${G5} ${G6} ${calls}`);
  const c = new C();
  print(`${C.S} ${c.v} ${c.w} ${c.p} ${c.m()} ${c.m("x")} ${C.sm()} ${calls}`);
  print(`${f()} ${f("a")} ${f("a", "b")} ${calls}`);
  for (const v of gen()) { print(v); }
  print(`${await af()} ${id<i32>(1)} ${L()} ${L("z")} ${LM()} ${calls}`);
  const s: string = "even";
  switch (s) {
    case gns() ?? "x": print("first"); break;
    case gns() ?? "y": print("second"); break;
    default: print("none");
  }
  print(`${calls}`);
}
