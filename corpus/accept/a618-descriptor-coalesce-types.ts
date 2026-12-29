// corpus: accept/a618-descriptor-coalesce-types
// purpose: Checks §441 descriptor reads.
// exercises: descriptor, optional-member, operand-permit
// questions: compiler.md §441, Q33
// tsc: accepts; js-comparable: no Q33: The Descriptor decorator has no JavaScript shim.
type A = "x" | "y";
@Descriptor class Inner { k!: i32; }
@Descriptor class D {
 v?: string = "dv"; n?: i32 = 3; b?: boolean = true;
 al?: A = "x"; inn?: Inner = { k: 7 }; arr?: i32[] = [1];
 nu?: string | null = null;
}
function text(s: string): string { return s; }
function ret(d: D): string { return d.v ?? "x"; }
export function main(): void {
 const d: D = {};
 const s: string = d.v ?? "x";
 const n: i32 = (d.n ?? 0) + 1;
 const b: boolean = d.b ?? false;
 const al: A = d.al ?? "y";
 const inn: Inner = d.inn ?? { k: 0 };
 const arr: i32[] = d.arr ?? [0];
 print(`${text(d.v ?? "x")},${s},${ret(d)},${n},${b},${al},${inn.k},${arr[0]},${(d.inn ?? { k: 0 }).k}`);
 switch (d.n ?? 0) { case 3: print("three"); break; default: print("bad"); }
}
