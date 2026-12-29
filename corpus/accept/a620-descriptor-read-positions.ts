// corpus: accept/a620-descriptor-read-positions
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
function take(s: string = "x"): void { print(s); }
function generic<T>(x: T, s: string = "x"): T { print(s); return x; }
export function main(): void {
 const d: D = {};
 print(`${d.v},${d.n},${d.b},${d.al}`);
 print(`${d.v === "dv"},${d.n != 0},${d.inn === d.inn}`);
 if ((d.b)) { print("if"); }
 let i: i32 = 0;
 while (d.b && i < 1) { i++; }
 do { i++; } while (!d.b);
 for (; d.b && i < 3; i++) {}
 print(`${d.b ? i : 0},${!d.b},${d.b || false}`);
 if (true && d.b || d.b) { print("logic"); }
 print("p" + d.v); print(d.v + "p");
 switch (d.al) { case "x": print("alias"); break; default: print("bad"); }
 take(d.v);
 const g: i32 = generic(1, d.v);
 print(`${g}`);
 const other: D = { v: d.v, n: d.n, b: d.b, al: d.al, inn: d.inn, arr: d.arr };
 print(`${other.v}`);
 print(`${d.v ?? "x"}`);
}
