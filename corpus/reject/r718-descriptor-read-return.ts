// corpus: reject/r718-descriptor-read-return
// purpose: Rejects a descriptor read outside §441 rule 2.
// exercises: descriptor, optional-member, operand-permit
// questions: compiler.md §441, Q33
// expected-error: S100, tsc reads
// tsc: rejects TS2322
type A = "x" | "y";
@Descriptor class Inner { k!: i32; }
@Descriptor class D {
 v?: string = "dv"; n?: i32 = 3; b?: boolean = true;
 al?: A = "x"; inn?: Inner = { k: 7 }; arr?: i32[] = [1];
 nu?: string | null = null;
}
function read(d: D): string { return d.v; }
export function main(): void { const d: D = {}; print(read(d)); }
