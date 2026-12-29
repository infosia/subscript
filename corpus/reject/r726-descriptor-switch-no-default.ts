// corpus: reject/r726-descriptor-switch-no-default
// purpose: Rejects a switch without a default (§441.1).
// exercises: descriptor, switch, operand-permit
// questions: compiler.md §441
// expected-error: S100, tsc reads
// tsc: rejects TS2366
type A = "x" | "y";
@Descriptor class D { x?: A = "x"; }
function value(d: D): i32 {
 switch (d.x) { case "x": return 1; case "y": return 2; }
}
export function main(): void { print(`${value({})}`); }
