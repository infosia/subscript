// corpus: reject/r729-descriptor-read-addition
// purpose: Rejects addition of two defaulted member reads (§441.1).
// exercises: descriptor, operand-permit
// questions: compiler.md §441
// expected-error: S100
// tsc: rejects TS18048
@Descriptor class C { v?: string = "dv"; }
export function main(): void { const a: C = {}; const a2: C = {}; print(a.v + a2.v); }
