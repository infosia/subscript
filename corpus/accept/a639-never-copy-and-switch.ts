// corpus: accept/a639-never-copy-and-switch
// purpose: Inferred const copies and switch subjects preserve never values; switches without default retain the unmatched path (§453 rule 4a).
// exercises: null, undefined, narrowing, callback, switch
// questions: compiler.md §453 rules 1 to 5
// js-comparable: yes
// tsc: accepts
function id<T>(v: T): T { return v; }
function flag(): boolean { return true; }
function use(v: string): string { return v; }
class Box { value: string = ""; }
class CN { f: string | null = null; fill(): void { this.f = "f"; } go(): void { this.f = null; this.fill(); if (this.f !== null) { const s = this.f; print(use(s)); } } }
let globalN: string | null = null;
function fillN(): void { globalN = "f"; }
function goN(): void { globalN = null; fillN(); if (globalN !== null) { const s = globalN; print(s); } }
type Mode = "on" | "off";
class AliasSwitch {
  m: Mode | null = null;
  load(): void { this.m = "off"; }
  go(): void {
    this.m = null;
    this.load();
    if (this.m !== null) {
      switch (this.m) { case "on": print("1"); break; case "off": print("2"); break; }
      switch (this.m) { case "on": print("ON"); break; default: print("OFF"); }
    }
  }
}
export function main(): void {
  const c = flag();
  {
    let a: string | null = null;
    ["f"].forEach((v: string): void => { a = v; });
    if (a !== null) {
      const s = a; const t = s; const n = a ?? "d"; const g = id(a); const h = c ? a : a;
      print(use(t)); print(`${n}`); print(g + "x"); print(h);
      const b = new Box(); b.value = s; print(b.value);
      const f = (): string => { return s; }; print(f());
      switch (a) { case "f": print("match"); break; }
      switch (a) { case "absent": print("unexpected"); break; }
      print("after");
      switch (a) { case "f": print("F"); break; default: print("d"); }
    }
  }
  {
    let a: string | undefined = undefined;
    ["f"].forEach((v: string): void => { a = v; });
    if (a !== undefined) {
      const s = a; const t = s; const n = a ?? "d"; const g = id(a); const h = c ? a : a;
      print(use(t)); print(`${n}`); print(g + "x"); print(h);
      const b = new Box(); b.value = s; print(b.value);
      const f = (): string => { return s; }; print(f());
      switch (a) { case "f": print("match"); break; }
      switch (a) { case "absent": print("unexpected"); break; }
      print("after");
      switch (a) { case "f": print("F"); break; default: print("d"); }
    }
  }
  new CN().go();
  goN();
  new AliasSwitch().go();
}
