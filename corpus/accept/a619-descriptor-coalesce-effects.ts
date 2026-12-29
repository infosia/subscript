// corpus: accept/a619-descriptor-coalesce-effects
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
function effect(): string { print("effect"); return "fallback"; }
export function main(): void {
 const d: D = {};
 print(`${d.v ?? effect()}`);
 print(`${d.nu ?? effect()}`);
}
